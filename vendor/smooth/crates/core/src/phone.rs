//! Utility: the music of an Android phone, as the companion app of Barcontrol tells it over Bluetooth.
//!
//! What goes over the line, and which phone and which of its apps is meant. The format and the rules are those of
//! Barcontrol (github.com/Andre3728/Barcontrol, MIT), protocol version 1; written anew for this program. What comes from
//! the phone is not trusted: lengths, numbers and texts are all limited here.
use serde::Deserialize;
use std::time::{Duration, Instant};

/// The service the companion app offers.
pub const SERVICE: u128 = 0x7e3b9f10_4c2a_4b8e_9a1d_6f8c2e5a1b3d;
const VERSION: u32 = 1;
/// Length of what follows, and what it is.
pub const HEAD: usize = 5;
const MOST: usize = 512 * 1024;
const JSON: u8 = 1;
const ART: u8 = 2;
/// More apps than that, and longer names, are left out.
const APPS: usize = 16;
const LONGEST: usize = 300;

/// How often the phone is asked whether it is still there, and after how long a silence it is not.
pub const PING: Duration = Duration::from_secs(15);
pub const SILENCE: Duration = Duration::from_secs(40);
/// How long the volume the user has chosen counts before the phone has confirmed it.
const CONFIRM: Duration = Duration::from_millis(1500);

/// How long to wait after so many attempts without an answer. Looking for a phone that is not there keeps the radio busy,
/// which headphones share.
pub fn pause(attempts: u32) -> Duration {
    Duration::from_secs(match attempts {
        0 | 1 => 3,
        2 => 6,
        3 => 12,
        4 => 20,
        5..=8 => 30,
        _ => 60,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    Hello(Hello),
    State(Snapshot),
    Art(String, Vec<u8>),
    /// An answer to a question of ours, or something a newer version says.
    Other,
}

/// What does not follow the format. The connection is of no use after that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken;

/// How much follows, and what it is.
pub fn head(h: [u8; HEAD]) -> Result<(usize, u8), Broken> {
    let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
    if n > MOST || !matches!(h[4], JSON | ART) {
        return Err(Broken);
    }
    Ok((n, h[4]))
}

pub fn read(kind: u8, body: &[u8]) -> Result<Frame, Broken> {
    if kind == ART {
        let n = u16::from_be_bytes(*body.first_chunk::<2>().ok_or(Broken)?) as usize;
        let (hash, picture) = body[2..].split_at_checked(n).ok_or(Broken)?;
        return Ok(Frame::Art(String::from_utf8_lossy(hash).into_owned(), picture.to_vec()));
    }
    #[derive(Deserialize)]
    struct Kind {
        #[serde(rename = "type", default)]
        kind: String,
    }
    // One message that makes no sense is skipped; the next one is complete again.
    let of = |b: &[u8]| -> Option<Frame> {
        Some(match serde_json::from_slice::<Kind>(b).ok()?.kind.as_str() {
            "hello" => Frame::Hello(serde_json::from_slice(b).ok()?),
            "state" => Frame::State(serde_json::from_slice::<Snapshot>(b).ok()?.tidy()),
            _ => return None,
        })
    };
    Ok(of(body).unwrap_or(Frame::Other))
}

/// What the user wants of the phone.
#[derive(Clone, Debug, PartialEq)]
pub enum Say {
    Hello(String),
    Ping(u32),
    /// By the app that is meant.
    Toggle(String),
    Next(String),
    Prev(String),
    Seek(String, i64),
    Volume(i32),
    Mute,
    App(String),
    Art(String, String),
}
impl Say {
    /// As it goes over the line.
    pub fn bytes(&self) -> Vec<u8> {
        use serde_json::json;
        let cmd = |action: &str, id: &String| json!({ "type": "cmd", "action": action, "sessionId": id });
        let v = match self {
            Say::Hello(pc) => json!({ "type": "hello", "protocolVersion": VERSION, "pcName": pc }),
            Say::Ping(n) => json!({ "type": "ping", "seq": n }),
            Say::Toggle(id) => cmd("toggle", id),
            Say::Next(id) => cmd("next", id),
            Say::Prev(id) => cmd("prev", id),
            Say::Seek(id, ms) => json!({ "type": "seek", "positionMs": ms, "sessionId": id }),
            Say::Volume(v) => json!({ "type": "set_volume", "value": v }),
            Say::Mute => json!({ "type": "toggle_mute" }),
            Say::App(id) => json!({ "type": "select_session", "sessionId": id }),
            Say::Art(hash, id) => json!({ "type": "get_art", "artHash": hash, "sessionId": id }),
        };
        let body = v.to_string().into_bytes();
        let mut out = (body.len() as u32).to_be_bytes().to_vec();
        out.push(JSON);
        out.extend(body);
        out
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hello {
    pub device_name: String,
}

/// Something on the phone that plays, or could.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    pub id: String,
    pub app_name: String,
    pub title: String,
    pub artist: String,
    playback_state: String,
    position_ms: i64,
    duration_ms: i64,
    playback_speed: f64,
    pub can_seek: bool,
    pub can_skip_next: bool,
    pub can_skip_prev: bool,
    art_hash: Option<String>,
}
impl Session {
    pub fn playing(&self) -> bool {
        self.playback_state.eq_ignore_ascii_case("playing")
    }
    /// It could go on at a click.
    pub fn ready(&self) -> bool {
        self.playing() || ["paused", "buffering"].iter().any(|s| self.playback_state.eq_ignore_ascii_case(s))
    }
    pub fn art(&self) -> Option<&str> {
        self.art_hash.as_deref().filter(|h| !h.is_empty())
    }
    /// In seconds; 0 if nobody knows.
    pub fn duration(&self) -> f64 {
        self.duration_ms.max(0) as f64 / 1000.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Loud {
    current: i32,
    max: i32,
    is_muted: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Snapshot {
    active_session_id: Option<String>,
    sessions: Vec<Session>,
    volume: Option<Loud>,
}
impl Snapshot {
    fn tidy(mut self) -> Snapshot {
        self.sessions.retain(|s| !s.id.is_empty());
        self.sessions.truncate(APPS);
        for s in &mut self.sessions {
            for t in [&mut s.app_name, &mut s.title, &mut s.artist] {
                *t = short(t);
            }
        }
        self
    }
}
/// One line, and not endless.
fn short(t: &str) -> String {
    t.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).take(LONGEST).collect()
}

/// A phone that is connected.
#[derive(Clone, Debug, PartialEq)]
pub struct Phone {
    /// As Windows calls it.
    pub id: String,
    pub name: String,
    pub sessions: Vec<Session>,
    session: Option<String>,
    loud: Loud,
    /// What the user has chosen, until the phone says the same.
    wanted: Option<(i32, Instant)>,
    /// When it said all this.
    at: Instant,
    /// Counts up whenever it has something new, for which one was last.
    turn: u64,
}
impl Phone {
    /// What its buttons are for.
    pub fn now(&self) -> Option<&Session> {
        let all = &self.sessions;
        let named = self.session.as_ref().and_then(|id| all.iter().find(|s| s.id == *id));
        named.or_else(|| all.iter().find(|s| s.playing())).or_else(|| all.iter().find(|s| s.ready())).or(all.first())
    }
    pub fn playing(&self) -> bool {
        self.now().is_some_and(Session::playing)
    }
    /// Where the song is, in seconds.
    pub fn position(&self, now: Instant) -> f64 {
        let Some(s) = self.now() else { return 0.0 };
        let speed = if s.playback_speed > 0.0 && s.playback_speed < 10.0 { s.playback_speed } else { 1.0 };
        let on = if s.playing() { now.saturating_duration_since(self.at).as_secs_f64() * speed } else { 0.0 };
        let p = s.position_ms.max(0) as f64 / 1000.0 + on;
        if s.duration_ms > 0 {
            p.min(s.duration())
        } else {
            p
        }
    }
    fn most(&self) -> i32 {
        self.loud.max.max(1)
    }
    fn level(&self) -> i32 {
        self.wanted.map_or(self.loud.current, |w| w.0).clamp(0, self.most())
    }
    /// 0 to 1.
    pub fn volume(&self) -> f32 {
        self.level() as f32 / self.most() as f32
    }
    pub fn muted(&self) -> bool {
        self.wanted.is_none() && self.loud.is_muted
    }
    fn now_mut(&mut self) -> Option<&mut Session> {
        let id = self.now()?.id.clone();
        self.sessions.iter_mut().find(|s| s.id == id)
    }
    /// As if it had said so already.
    pub fn move_to(&mut self, secs: f64, now: Instant) {
        let was = self.position(now);
        if let Some(s) = self.now_mut() {
            let to = if s.duration_ms > 0 { secs.clamp(0.0, s.duration()) } else { was };
            s.position_ms = (to * 1000.0) as i64;
            self.at = now;
        }
    }
    fn heard(&mut self, s: Snapshot, now: Instant) {
        self.sessions = s.sessions;
        self.session = s.active_session_id;
        if let Some(v) = s.volume {
            self.loud = v;
        }
        // It may still tell of the time before.
        self.wanted = self.wanted.filter(|w| w.0 != self.loud.current && now.saturating_duration_since(w.1) < CONFIRM);
        self.at = now;
    }
}

/// All that are connected, and the one that is on show.
#[derive(Clone, Debug, Default)]
pub struct Phones {
    all: Vec<Phone>,
    shown: Option<String>,
    /// The user wants this one, whoever else plays.
    pinned: String,
    turns: u64,
}
impl Phones {
    pub fn all(&self) -> &[Phone] {
        &self.all
    }
    pub fn shown(&self) -> Option<&Phone> {
        self.all.iter().find(|p| Some(&p.id) == self.shown.as_ref())
    }
    fn shown_mut(&mut self) -> Option<&mut Phone> {
        self.all.iter_mut().find(|p| Some(&p.id) == self.shown.as_ref())
    }
    fn has(&self, id: &str) -> bool {
        self.all.iter().any(|p| p.id == id)
    }
    pub fn pinned(&self) -> &str {
        &self.pinned
    }
    pub fn came(&mut self, id: &str, name: &str, now: Instant) {
        if !self.has(id) {
            self.turns += 1;
            self.all.push(Phone { id: id.into(), name: short(name), sessions: vec![], session: None, loud: Loud::default(), wanted: None, at: now, turn: self.turns });
            self.all.sort_by(|a, b| (a.name.to_lowercase(), &a.id).cmp(&(b.name.to_lowercase(), &b.id)));
        }
        self.settle();
    }
    pub fn named(&mut self, id: &str, h: &Hello) {
        if let Some(p) = self.all.iter_mut().find(|p| p.id == id).filter(|_| !h.device_name.trim().is_empty()) {
            p.name = short(&h.device_name);
        }
    }
    pub fn heard(&mut self, id: &str, s: Snapshot, now: Instant) {
        self.turns += 1;
        let turn = self.turns;
        let Some(p) = self.all.iter_mut().find(|p| p.id == id) else { return };
        let was = p.playing();
        p.heard(s, now);
        p.turn = turn;
        let began = p.playing() && !was;
        // Whoever starts to play comes up, and whoever plays while the one on show does not.
        if p.playing() && (began || !self.shown().is_some_and(Phone::playing)) {
            self.shown = Some(id.into());
        }
        self.settle();
    }
    pub fn left(&mut self, id: &str) {
        self.all.retain(|p| p.id != id);
        self.settle();
    }
    pub fn clear(&mut self) {
        self.all.clear();
        self.shown = None;
    }
    /// Show this one, until another one starts to play.
    pub fn show(&mut self, id: &str) {
        if self.has(id) {
            self.shown = Some(id.into());
        }
        self.settle();
    }
    /// Stay with this one; empty for whichever plays.
    pub fn pin(&mut self, id: &str) {
        self.pinned = id.into();
        self.settle();
    }
    fn settle(&mut self) {
        if self.has(&self.pinned) {
            self.shown = Some(self.pinned.clone());
        } else if self.shown().is_none() {
            self.shown = self.all.iter().max_by_key(|p| (p.playing(), p.turn)).map(|p| p.id.clone());
        }
    }

    /// Play or pause. The picture changes at once; the phone corrects it if it does not obey.
    pub fn toggle(&mut self, now: Instant) -> Option<Say> {
        let p = self.shown_mut()?;
        let at = p.position(now);
        let s = p.now_mut()?;
        s.playback_state = if s.playing() { "paused" } else { "playing" }.into();
        let id = s.id.clone();
        s.position_ms = (at * 1000.0) as i64;
        p.at = now;
        Some(Say::Toggle(id))
    }
    pub fn next(&self) -> Option<Say> {
        self.shown()?.now().filter(|s| s.can_skip_next).map(|s| Say::Next(s.id.clone()))
    }
    pub fn prev(&self) -> Option<Say> {
        self.shown()?.now().filter(|s| s.can_skip_prev).map(|s| Say::Prev(s.id.clone()))
    }
    pub fn seek(&mut self, secs: f64, now: Instant) -> Option<Say> {
        let p = self.shown_mut()?;
        p.now().filter(|s| s.can_seek)?;
        p.move_to(secs, now);
        p.now().map(|s| Say::Seek(s.id.clone(), s.position_ms))
    }
    pub fn mute(&mut self) -> Option<Say> {
        let p = self.shown_mut()?;
        (p.loud.is_muted, p.wanted) = (!p.muted(), None);
        Some(Say::Mute)
    }
    /// Another app of the same phone.
    pub fn app(&mut self, id: &str) -> Option<Say> {
        let p = self.shown_mut()?;
        p.sessions.iter().find(|s| s.id == id)?;
        p.session = Some(id.into());
        Some(Say::App(id.into()))
    }
    /// The user wants it that loud, 0 to 1. `None`: it is already.
    pub fn volume(&mut self, v: f32, now: Instant) -> Option<Say> {
        let p = self.shown_mut()?;
        let to = (v.clamp(0.0, 1.0) * p.most() as f32).round() as i32;
        Phones::louder(p, to, now)
    }
    /// The same by steps of the wheel. Most phones have 15 steps, and some have 150.
    pub fn step(&mut self, steps: i32, now: Instant) -> Option<Say> {
        let p = self.shown_mut()?;
        let to = p.level().saturating_add(steps.saturating_mul((p.most() / 25).max(1)));
        Phones::louder(p, to, now)
    }
    fn louder(p: &mut Phone, to: i32, now: Instant) -> Option<Say> {
        let to = to.clamp(0, p.most());
        if to == p.level() && !p.muted() {
            return None;
        }
        p.wanted = Some((to, now));
        Some(Say::Volume(to))
    }
    /// A wish the phone has never confirmed is given up. `true` if there was one.
    pub fn give_up(&mut self, now: Instant) -> bool {
        let mut any = false;
        for p in &mut self.all {
            if p.wanted.is_some_and(|w| now.saturating_duration_since(w.1) >= CONFIRM) {
                (p.wanted, any) = (None, true);
            }
        }
        any
    }
    /// When to do that.
    pub fn due(&self) -> Option<Instant> {
        self.all.iter().filter_map(|p| p.wanted.map(|w| w.1 + CONFIRM)).min()
    }
}

/// Utility: a phone with a song, for the pictures of the docs and the app.
pub fn sample(now: Instant) -> Phones {
    let session = |id: &str, app: &str, title: &str, artist: &str, state: &str| Session {
        id: id.into(),
        app_name: app.into(),
        title: title.into(),
        artist: artist.into(),
        playback_state: state.into(),
        position_ms: 71_000,
        duration_ms: 198_000,
        playback_speed: 1.0,
        can_seek: true,
        can_skip_next: true,
        can_skip_prev: true,
        art_hash: None,
    };
    let mut all = Phones::default();
    let loud = Some(Loud { current: 9, max: 15, is_muted: false });
    all.came("a", "Pixel 9", now);
    all.came("b", "Old tablet", now);
    all.heard("b", Snapshot { active_session_id: None, sessions: vec![], volume: loud }, now);
    let sessions = vec![session("1", "Spotify", "Harbour Lights", "Low Tide", "playing"), session("2", "YouTube", "How bridges are built", "Field Notes", "paused")];
    all.heard("a", Snapshot { active_session_id: Some("1".into()), sessions, volume: loud }, now);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(state: &str) -> Snapshot {
        let text = format!(
            r#"{{"type":"state","activeSessionId":"s1","sessions":[{{"id":"s1","packageName":"com.spotify.music","appName":"Spotify","title":"Song","artist":"Artist","album":"Album",
            "playbackState":"{state}","positionMs":42000,"durationMs":215000,"positionUpdatedAtEpochMs":1735365000000,"playbackSpeed":1.0,"canSeek":true,"canSkipNext":true,"canSkipPrev":false,"artHash":"a1b2"}}],
            "volume":{{"current":9,"max":15,"isMuted":false}},"timestampMs":1735365000100}}"#
        );
        match read(JSON, text.as_bytes()) {
            Ok(Frame::State(s)) => s,
            other => panic!("{other:?}"),
        }
    }
    fn loud(s: Snapshot, current: i32, max: i32) -> Snapshot {
        Snapshot { volume: Some(Loud { current, max, is_muted: false }), ..s }
    }
    fn shown(p: &Phones) -> &str {
        p.shown().map_or("", |p| &p.id)
    }

    #[test]
    fn reads_what_the_phone_says() {
        let s = song("playing");
        assert_eq!((s.sessions[0].title.as_str(), s.sessions[0].app_name.as_str(), s.sessions[0].art()), ("Song", "Spotify", Some("a1b2")));
        assert!(s.sessions[0].playing() && s.sessions[0].can_skip_next && !s.sessions[0].can_skip_prev);
        let hello = br#"{"type":"hello","protocolVersion":1,"deviceId":"x","deviceName":"Pixel 9 Pro","androidVersion":"15"}"#;
        assert_eq!(read(JSON, hello), Ok(Frame::Hello(Hello { device_name: "Pixel 9 Pro".into() })));
        assert_eq!(read(JSON, br#"{"type":"pong","seq":1}"#), Ok(Frame::Other));
        // What is missing has a default, what is new is passed over, and nonsense ends nothing.
        assert!(matches!(read(JSON, br#"{"type":"state","new":[1]}"#), Ok(Frame::State(_))));
        for odd in [&b"{"[..], b"", b"[]", b"\xff\xfe", br#"{"type":"state","sessions":7}"#] {
            assert_eq!(read(JSON, odd), Ok(Frame::Other));
        }
    }
    #[test]
    fn pictures_have_their_name_in_front() {
        let mut body = vec![0, 4];
        body.extend(b"a1b2\xff\xd8\xff");
        assert_eq!(read(ART, &body), Ok(Frame::Art("a1b2".into(), vec![0xff, 0xd8, 0xff])));
        assert_eq!(read(ART, &[0, 9, b'a']), Err(Broken), "a name that is longer than all of it");
        assert_eq!(read(ART, &[0]), Err(Broken));
    }
    #[test]
    fn nothing_endless_is_waited_for() {
        assert_eq!(head([0, 0, 1, 2, 1]), Ok((258, 1)));
        assert_eq!(head([0, 8, 0, 0, 2]), Ok((MOST, 2)));
        assert_eq!(head([0, 8, 0, 1, 2]), Err(Broken));
        assert_eq!(head([255, 255, 255, 255, 1]), Err(Broken));
        assert_eq!(head([0, 0, 0, 1, 3]), Err(Broken), "nobody knows what that is");
        let many: Vec<_> = (0..90).map(|i| format!(r#"{{"id":"{i}","title":"{}"}}"#, "x".repeat(5000))).collect();
        let Ok(Frame::State(s)) = read(JSON, format!(r#"{{"type":"state","sessions":[{}]}}"#, many.join(",")).as_bytes()) else { panic!() };
        assert_eq!((s.sessions.len(), s.sessions[0].title.len()), (APPS, LONGEST));
    }
    #[test]
    fn says_what_the_phone_understands() {
        let text = |s: Say| {
            let b = s.bytes();
            let (n, kind) = head(*b.first_chunk().unwrap()).unwrap();
            assert_eq!((n, kind), (b.len() - HEAD, JSON));
            serde_json::from_slice::<serde_json::Value>(&b[HEAD..]).unwrap()
        };
        use serde_json::json;
        assert_eq!(text(Say::Hello("PC".into())), json!({"type":"hello","protocolVersion":1,"pcName":"PC"}));
        assert_eq!(text(Say::Toggle("s1".into())), json!({"type":"cmd","action":"toggle","sessionId":"s1"}));
        assert_eq!(text(Say::Seek("s1".into(), 95000)), json!({"type":"seek","positionMs":95000,"sessionId":"s1"}));
        assert_eq!(text(Say::Volume(10)), json!({"type":"set_volume","value":10}));
        assert_eq!(text(Say::Mute), json!({"type":"toggle_mute"}));
        assert_eq!(text(Say::App("s2".into())), json!({"type":"select_session","sessionId":"s2"}));
        assert_eq!(text(Say::Art("h".into(), "s1".into())), json!({"type":"get_art","artHash":"h","sessionId":"s1"}));
        assert_eq!(text(Say::Ping(3)), json!({"type":"ping","seq":3}));
    }
    #[test]
    fn whoever_starts_to_play_comes_up() {
        let (mut p, now) = (Phones::default(), Instant::now());
        p.came("a", "A", now);
        p.came("b", "B", now);
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "a");
        p.heard("b", song("paused"), now);
        assert_eq!(shown(&p), "a", "not for a song that stands still");
        p.heard("b", song("playing"), now);
        assert_eq!(shown(&p), "b");
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "b", "the other has played all along");
        p.heard("b", song("paused"), now);
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "a", "now it is the only one");
        p.left("a");
        assert_eq!(shown(&p), "b");
        p.left("b");
        assert!(p.shown().is_none());
    }
    #[test]
    fn the_pinned_one_stays() {
        let (mut p, now) = (Phones::default(), Instant::now());
        p.pin("b");
        p.came("a", "A", now);
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "a", "while it is not there");
        p.came("b", "B", now);
        p.heard("b", song("paused"), now);
        assert_eq!(shown(&p), "b");
        p.heard("a", song("paused"), now);
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "b", "whoever plays");
        p.left("b");
        assert_eq!(shown(&p), "a");
        p.came("b", "B", now);
        assert_eq!(shown(&p), "b", "it takes its place again");
        p.pin("");
        p.heard("a", song("paused"), now);
        p.heard("a", song("playing"), now);
        assert_eq!(shown(&p), "a");
    }
    #[test]
    fn the_song_goes_on_between_two_reports() {
        let (mut p, now) = (Phones::default(), Instant::now());
        p.came("a", "A", now);
        p.heard("a", song("playing"), now);
        let later = now + Duration::from_secs(10);
        assert_eq!(p.shown().unwrap().position(later), 52.0);
        assert_eq!(p.shown().unwrap().position(now + Duration::from_secs(900)), 215.0, "never past its end");
        p.heard("a", song("paused"), now);
        assert_eq!(p.shown().unwrap().position(later), 42.0);
    }
    #[test]
    fn buttons_answer_at_once() {
        let (mut p, now) = (Phones::default(), Instant::now());
        assert!(p.toggle(now).is_none() && p.next().is_none() && p.mute().is_none() && p.step(1, now).is_none());
        p.came("a", "A", now);
        assert!(p.toggle(now).is_none(), "nothing there to play");
        p.heard("a", song("playing"), now);
        let later = now + Duration::from_secs(5);
        assert_eq!(p.toggle(later), Some(Say::Toggle("s1".into())));
        assert!(!p.shown().unwrap().playing());
        assert_eq!(p.shown().unwrap().position(later + Duration::from_secs(9)), 47.0, "it stands where it was");
        assert_eq!((p.next(), p.prev()), (Some(Say::Next("s1".into())), None), "only what the app can do");
        assert_eq!(p.seek(100.0, later), Some(Say::Seek("s1".into(), 100_000)));
        assert_eq!(p.seek(900.0, later), Some(Say::Seek("s1".into(), 215_000)));
        assert_eq!(p.mute(), Some(Say::Mute));
        assert!(p.shown().unwrap().muted());
        assert_eq!(p.step(1, later), Some(Say::Volume(10)), "louder is heard again");
        assert!(!p.shown().unwrap().muted());
        assert_eq!((p.app("s9"), p.app("s1")), (None, Some(Say::App("s1".into()))));
    }
    #[test]
    fn the_volume_does_not_jump_back() {
        let (mut p, now) = (Phones::default(), Instant::now());
        p.came("a", "A", now);
        p.heard("a", loud(song("playing"), 9, 15), now);
        assert_eq!(p.step(1, now), Some(Say::Volume(10)));
        let soon = now + Duration::from_millis(200);
        // On its way to the phone, which still tells the old one.
        p.heard("a", loud(song("playing"), 9, 15), soon);
        assert_eq!(p.shown().unwrap().volume(), 10.0 / 15.0);
        assert_eq!(p.step(1, soon), Some(Say::Volume(11)), "on from there");
        p.heard("a", loud(song("playing"), 11, 15), soon);
        assert!(p.due().is_none(), "confirmed");
        // One it never does.
        p.volume(1.0, soon);
        assert!(!p.give_up(soon) && p.due().is_some());
        assert!(p.give_up(soon + CONFIRM));
        assert_eq!(p.shown().unwrap().volume(), 11.0 / 15.0);
        assert_eq!(p.volume(11.0 / 15.0, soon), None, "nothing to say");
        // Steps that can be heard, and no further than there is.
        p.heard("a", loud(song("playing"), 75, 150), soon);
        assert_eq!(p.step(1, soon), Some(Say::Volume(81)));
        assert_eq!(p.step(i32::MIN, soon), Some(Say::Volume(0)));
        p.heard("a", loud(song("playing"), 0, 0), soon + CONFIRM);
        assert_eq!(p.shown().unwrap().volume(), 0.0, "and nothing is shared by zero");
    }
    #[test]
    fn a_phone_that_is_not_there_is_looked_for_less_and_less() {
        let all: Vec<_> = (0..12).map(pause).collect();
        assert!(all.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!((all[0].as_secs(), all[11].as_secs()), (3, 60));
    }
}
