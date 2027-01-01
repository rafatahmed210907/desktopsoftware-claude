//! Utility: the connection to the companion app of Barcontrol on an Android phone. What is said over it, and which phone is
//! meant, is in `smooth_core::phone`.
//!
//! The phone takes one computer at a time, and one program on it. One thread here knows all there is. Each connection has
//! two more: one waits for what the phone says, the other tells it what the user wants. Everything ends with `Cmd::Off`.
use crate::image::{self, Pixels};
use crate::util::thread;
use crate::{net, Post};
pub use smooth_core::phone::Phone;
use smooth_core::phone::{head, pause, read, Frame, Phones, Say, HEAD, PING, SERVICE, SILENCE};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Devices::Bluetooth::Rfcomm::*;
use windows::Devices::Bluetooth::*;
use windows::Networking::Sockets::*;
use windows::Storage::Streams::*;
use windows::Win32::Foundation::E_ABORT;
use windows_future::{AsyncStatus, IAsyncInfo, IAsyncOperation};

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Look for phones. `every`: among all that is paired.
    On {
        every: bool,
    },
    Off,
    /// Look again now: after sleep, or because the user says so.
    Again,
    /// Stay with this phone; empty for whichever plays.
    Pin(String),
    Show(String),
    /// Another app on it.
    App(String),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    Volume(f32),
    /// Louder or quieter by steps of the wheel.
    Step(i32),
    Mute,
}

/// What is to be seen of it.
#[derive(Clone, Debug)]
pub struct Now {
    pub phone: Phone,
    /// All that are connected, with this one: as Windows calls it, its name, whether it plays.
    pub all: Vec<(String, String, bool)>,
    pub pinned: bool,
    pub cover: Option<Arc<Pixels>>,
}
impl Now {
    pub fn of(all: &Phones, pictures: &[(String, Arc<Pixels>)]) -> Option<Now> {
        let phone = all.shown()?.clone();
        let hash = phone.now().and_then(|s| s.art());
        Some(Now {
            cover: pictures.iter().find(|p| Some(p.0.as_str()) == hash).map(|p| p.1.clone()),
            all: all.all().iter().map(|p| (p.id.clone(), p.name.clone(), p.playing())).collect(),
            pinned: phone.id == all.pinned(),
            phone,
        })
    }
}

enum In {
    Cmd(Cmd),
    /// Only what belongs to the present round counts.
    Found(u64, Vec<(String, String)>),
    Up(u64, Link),
    Failed(u64, String),
    /// By the number of the connection.
    Said(u64, Frame),
    Down(u64),
}

#[derive(Clone)]
pub struct Line(Sender<In>);
impl Line {
    pub fn send(&self, c: Cmd) {
        let _ = self.0.send(In::Cmd(c));
    }
}

/// A connection ends when this is dropped.
struct Link {
    n: u64,
    id: String,
    /// As it is paired. Its own name comes with the first thing it says.
    name: String,
    to: Sender<Say>,
    since: Instant,
}

/// Pictures that are kept; the phone sends small ones.
const PICTURES: usize = 12;
/// How long after the last look newly paired phones are noticed.
const LOOK: Duration = Duration::from_secs(60);
/// A connection that did not last that long counts as an attempt.
const LASTS: Duration = Duration::from_secs(20);

struct Work {
    own: Sender<In>,
    post: Post<Option<Now>>,
    phones: Phones,
    links: Vec<Link>,
    /// `Some` while phones are wanted; whether among all devices.
    every: Option<bool>,
    round: u64,
    count: u64,
    look_at: Option<Instant>,
    /// Those that are tried one after the other, and whether that goes on right now.
    queue: VecDeque<(String, String)>,
    busy: bool,
    tries: HashMap<String, (u32, Instant)>,
    pictures: Vec<(String, Arc<Pixels>)>,
    asked: HashSet<(String, String)>,
}

pub fn start(post: Post<Option<Now>>) -> Line {
    let (tx, rx) = channel();
    let own = tx.clone();
    thread("phones", move || {
        let mut w = Work::new(own, post);
        loop {
            let due = [w.look_at.filter(|_| !w.busy), w.phones.due()].into_iter().flatten().min();
            let next = match due {
                Some(t) => rx.recv_timeout(t.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(x) => w.take(x),
                Err(RecvTimeoutError::Timeout) => w.tick(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    Line(tx)
}

impl Work {
    fn new(own: Sender<In>, post: Post<Option<Now>>) -> Work {
        Work {
            own,
            post,
            phones: Phones::default(),
            links: vec![],
            every: None,
            round: 0,
            count: 0,
            look_at: None,
            queue: VecDeque::new(),
            busy: false,
            tries: HashMap::new(),
            pictures: vec![],
            asked: HashSet::new(),
        }
    }
    fn tell(&self) {
        (self.post)(Now::of(&self.phones, &self.pictures));
    }
    fn say(&mut self, what: Option<Say>) {
        let Some(what) = what else { return };
        if let Some(l) = self.phones.shown().and_then(|p| self.links.iter().find(|l| l.id == p.id)) {
            let _ = l.to.send(what);
        }
        self.picture();
        self.tell();
    }
    fn tick(&mut self) {
        let now = Instant::now();
        if self.phones.give_up(now) {
            self.tell();
        }
        if !self.busy && self.look_at.is_some_and(|t| t <= now) {
            self.look();
        }
    }
    fn off(&mut self) {
        let any = !self.links.is_empty();
        (self.every, self.look_at, self.busy) = (None, None, false);
        self.round += 1;
        self.links.clear();
        self.queue.clear();
        self.tries.clear();
        self.pictures.clear();
        self.asked.clear();
        self.phones.clear();
        if any {
            self.tell();
        }
    }
    fn look(&mut self) {
        let Some(every) = self.every else { return };
        (self.busy, self.look_at) = (true, None);
        let (tx, round) = (self.own.clone(), self.round);
        // Windows may take its time.
        thread("phones: look", move || {
            let _ = tx.send(In::Found(round, net::phones(every).unwrap_or_default()));
        });
    }
    /// The next one in the queue, or when to look again.
    fn go_on(&mut self) {
        let Some((id, name)) = self.queue.pop_front() else {
            let now = Instant::now();
            // Those that are connected need no further attempt.
            let soonest = self.tries.iter().filter(|t| !self.links.iter().any(|l| l.id == *t.0)).map(|t| t.1 .1).min();
            self.busy = false;
            self.look_at = Some(soonest.map_or(now + LOOK, |t| t.min(now + LOOK)).max(now + Duration::from_secs(1)));
            return;
        };
        self.busy = true;
        self.count += 1;
        let (tx, round, n) = (self.own.clone(), self.round, self.count);
        thread("phone", move || {
            if let Err(e) = connect(n, &id, &name, &tx, round) {
                if cfg!(test) {
                    println!("no connection: {e}");
                }
                let _ = tx.send(In::Failed(round, id));
            }
        });
    }
    fn failed(&mut self, id: String, attempts: u32) {
        self.tries.insert(id, (attempts, Instant::now() + pause(attempts)));
    }
    /// Ask for the picture of what is on show, once.
    fn picture(&mut self) {
        let Some(p) = self.phones.shown() else { return };
        let Some((s, hash)) = p.now().and_then(|s| Some((s, s.art()?))) else { return };
        if self.pictures.iter().any(|x| x.0 == hash) || !self.asked.insert((p.id.clone(), hash.into())) {
            return;
        }
        if let Some(l) = self.links.iter().find(|l| l.id == p.id) {
            let _ = l.to.send(Say::Art(hash.into(), s.id.clone()));
        }
    }

    fn take(&mut self, x: In) {
        let now = Instant::now();
        match x {
            In::Cmd(c) => self.order(c, now),
            In::Found(round, all) if round == self.round => {
                self.tries.retain(|id, _| all.iter().any(|d| d.0 == *id));
                let due = |d: &(String, String)| !self.links.iter().any(|l| l.id == d.0) && self.tries.get(&d.0).is_none_or(|t| t.1 <= now);
                self.queue = all.into_iter().filter(due).collect();
                self.go_on();
            }
            In::Failed(round, id) if round == self.round => {
                let before = self.tries.get(&id).map_or(0, |t| t.0);
                self.failed(id, before + 1);
                self.go_on();
            }
            In::Up(round, link) if round == self.round => {
                self.phones.came(&link.id, &link.name, now);
                self.links.push(link);
                self.tell();
                self.go_on();
            }
            // From a time before; a connection in it ends here.
            In::Found(..) | In::Failed(..) | In::Up(..) => {}
            In::Said(n, frame) => {
                let Some(id) = self.links.iter().find(|l| l.n == n).map(|l| l.id.clone()) else { return };
                match frame {
                    Frame::Hello(h) => self.phones.named(&id, &h),
                    Frame::State(s) => self.phones.heard(&id, s, now),
                    Frame::Art(hash, bytes) => {
                        // Only what was asked for.
                        if !self.asked.contains(&(id, hash.clone())) {
                            return;
                        }
                        let Ok(p) = image::decode(&bytes, 320) else { return };
                        if self.pictures.len() >= PICTURES {
                            let old = self.pictures.remove(0).0;
                            self.asked.retain(|a| a.1 != old);
                        }
                        self.pictures.push((hash, Arc::new(p)));
                    }
                    Frame::Other => return,
                }
                self.picture();
                self.tell();
            }
            In::Down(n) => {
                let Some(at) = self.links.iter().position(|l| l.n == n) else { return };
                let l = self.links.remove(at);
                let before = if l.since.elapsed() < LASTS { self.tries.get(&l.id).map_or(0, |t| t.0) } else { 0 };
                self.phones.left(&l.id);
                self.asked.retain(|a| a.0 != l.id);
                self.failed(l.id, before + 1);
                self.picture();
                self.tell();
                if !self.busy {
                    self.look_at = Some(now + pause(before + 1));
                }
            }
        }
    }

    fn order(&mut self, c: Cmd, now: Instant) {
        let what = match c {
            Cmd::On { every } => {
                if self.every != Some(every) {
                    self.every = Some(every);
                    if !self.busy {
                        self.look();
                    }
                }
                return;
            }
            Cmd::Off => {
                if self.every.is_some() {
                    self.off();
                }
                return;
            }
            Cmd::Again => {
                if self.every.is_some() {
                    self.tries.clear();
                    if !self.busy {
                        self.look();
                    }
                }
                return;
            }
            Cmd::Pin(id) => {
                if id != self.phones.pinned() {
                    self.phones.pin(&id);
                    self.picture();
                    self.tell();
                }
                return;
            }
            Cmd::Show(id) => {
                self.phones.show(&id);
                self.picture();
                return self.tell();
            }
            Cmd::App(id) => self.phones.app(&id),
            Cmd::Toggle => self.phones.toggle(now),
            Cmd::Next => self.phones.next(),
            Cmd::Prev => self.phones.prev(),
            Cmd::Seek(s) => self.phones.seek(s, now),
            Cmd::Volume(v) => self.phones.volume(v, now),
            Cmd::Step(n) => self.phones.step(n, now),
            Cmd::Mute => self.phones.mute(),
        };
        self.say(what);
    }
}

/// Wait for Windows or the phone, but not for ever.
fn within(asked: &impl Interface, time: Duration) -> Result<()> {
    let (info, until) = (asked.cast::<IAsyncInfo>()?, Instant::now() + time);
    while info.Status()? == AsyncStatus::Started {
        if Instant::now() > until {
            let _ = info.Cancel();
            return Err(Error::from_hresult(E_ABORT));
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    Ok(())
}
/// Looking for a phone that is out of reach takes the radio several seconds.
const REACH: Duration = Duration::from_secs(20);
const WRITE: Duration = Duration::from_secs(10);

/// Connect, and then listen until it ends.
fn connect(n: u64, id: &str, name: &str, tx: &Sender<In>, round: u64) -> Result<()> {
    let asked = BluetoothDevice::FromIdAsync(&HSTRING::from(id))?;
    within(&asked, REACH)?;
    let device = asked.GetResults()?;
    let found = (|| {
        // Not from memory: the app on the phone may not be running.
        let asked = device.GetRfcommServicesForIdWithCacheModeAsync(&RfcommServiceId::FromUuid(GUID::from_u128(SERVICE))?, BluetoothCacheMode::Uncached)?;
        within(&asked, REACH)?;
        asked.GetResults()?.Services()?.GetAt(0)
    })();
    let result = found.and_then(|service| {
        let socket = StreamSocket::new()?;
        let (to, wishes) = channel();
        let link = Link { n, id: id.into(), name: name.into(), to, since: Instant::now() };
        let r = talk(link, wishes, tx, round, &service, &socket);
        let _ = socket.Close();
        let _ = service.Close();
        r
    });
    let _ = device.Close();
    result
}

/// An error only before there is a connection.
fn talk(link: Link, wishes: Receiver<Say>, tx: &Sender<In>, round: u64, service: &RfcommDeviceService, socket: &StreamSocket) -> Result<()> {
    let asked = socket.ConnectWithProtectionLevelAsync(&service.ConnectionHostName()?, &service.ConnectionServiceName()?, SocketProtectionLevel::BluetoothEncryptionAllowNullAuthentication)?;
    within(&asked, REACH)?;
    asked.GetResults()?;
    let reader = DataReader::CreateDataReader(&socket.InputStream()?)?;
    let writer = DataWriter::CreateDataWriter(&socket.OutputStream()?)?;
    let n = link.n;
    let _ = link.to.send(Say::Hello(std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows PC".into())));
    let heard = Arc::new(Mutex::new(Instant::now()));
    let (line, last) = (socket.clone(), heard.clone());
    thread("phone: speak", move || {
        let _ = speak(&writer, wishes, &last);
        // Whoever listens hears the end.
        let _ = line.Close();
    });
    let _ = tx.send(In::Up(round, Link { since: Instant::now(), ..link }));
    while let Some(frame) = next(&reader) {
        *heard.lock().unwrap() = Instant::now();
        if tx.send(In::Said(n, frame)).is_err() {
            break;
        }
    }
    let _ = tx.send(In::Down(n));
    Ok(())
}
fn speak(writer: &DataWriter, wishes: Receiver<Say>, heard: &Mutex<Instant>) -> Result<()> {
    let mut seq = 0;
    loop {
        let say = match wishes.recv_timeout(PING) {
            Ok(s) => s,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {
                seq += 1;
                Say::Ping(seq)
            }
        };
        if heard.lock().unwrap().elapsed() > SILENCE {
            return Ok(());
        }
        writer.WriteBytes(&say.bytes())?;
        let asked = writer.StoreAsync()?.cast::<IAsyncOperation<u32>>()?;
        within(&asked, WRITE)?;
        asked.GetResults()?;
    }
}
/// The next thing the phone says. `None`: that was all.
fn next(r: &DataReader) -> Option<Frame> {
    let take = |n: usize| -> Option<Vec<u8>> {
        let mut b = vec![0; n];
        if n > 0 {
            let got = r.LoadAsync(n as u32).and_then(|a| a.cast::<IAsyncOperation<u32>>()).and_then(|a| a.join()).ok()?;
            if (got as usize) < n {
                return None;
            }
            r.ReadBytes(&mut b).ok()?;
        }
        Some(b)
    };
    let (n, kind) = head(*take(HEAD)?.first_chunk()?).ok()?;
    read(kind, &take(n)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link(n: u64, id: &str) -> Link {
        Link { n, id: id.into(), name: id.into(), to: channel().0, since: Instant::now() }
    }
    /// How long until it looks again, after there was nobody left to try.
    fn rests(w: &mut Work) -> u64 {
        w.go_on();
        w.look_at.unwrap().saturating_duration_since(Instant::now()).as_secs_f32().round() as u64
    }
    #[test]
    fn it_rests_while_the_phone_is_connected() {
        let mut w = Work::new(channel().0, Arc::new(|_| ()));
        w.every = Some(false);
        assert_eq!(rests(&mut w), 60);
        for wait in [3, 6, 12] {
            w.take(In::Failed(0, "a".into()));
            assert_eq!(rests(&mut w), wait);
        }
        // It was found at last. What was noted of the attempts before is over by then.
        w.tries.get_mut("a").unwrap().1 = Instant::now();
        w.take(In::Up(0, link(1, "a")));
        assert_eq!(rests(&mut w), 60);
        // One that leaves at once counts as an attempt, so that it does not come and go without end.
        w.take(In::Down(1));
        assert_eq!(rests(&mut w), 20);
        // What belongs to a time before it was switched off is not taken in.
        w.off();
        w.take(In::Up(0, link(2, "a")));
        assert!(w.links.is_empty() && w.phones.all().is_empty());
    }
    /// Run with --ignored --nocapture. Says how many there are, and connects to none.
    #[test]
    #[ignore = "asks for the paired devices of this computer"]
    fn phones_are_found() {
        println!("{} phones among {} paired devices", net::phones(false).unwrap().len(), net::phones(true).unwrap().len());
    }
    /// Run with --ignored --nocapture while Barcontrol is closed. Changes nothing on the phone.
    #[test]
    #[ignore = "needs a phone with the companion app"]
    fn a_phone_tells_what_it_plays() {
        let (tx, rx) = channel();
        let line = start(Arc::new(move |n: Option<Now>| {
            let _ = tx.send(n.map(|n| (n.phone.sessions.len(), n.phone.playing(), n.phone.volume(), n.cover.is_some())));
        }));
        line.send(Cmd::On { every: false });
        let (from, mut any) = (Instant::now(), false);
        while from.elapsed() < Duration::from_secs(40) {
            if let Ok(Some((apps, playing, volume, cover))) = rx.recv_timeout(Duration::from_secs(1)) {
                println!("{:>5} ms: {apps} apps, playing {playing}, volume {volume:.2}, cover {cover}", from.elapsed().as_millis());
                any |= apps > 0;
            }
        }
        line.send(Cmd::Off);
        std::thread::sleep(Duration::from_secs(2));
        assert!(any, "no phone has said anything");
    }
}
