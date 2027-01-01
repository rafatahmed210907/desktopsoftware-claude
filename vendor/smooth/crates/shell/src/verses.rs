//! Utility: the lines of a song in the large player. Each is a layer of its own: the compositor moves it, lets it grow when it is sung,
//! and runs the light through its words. So all of that goes on smoothly whatever this program is doing at the moment.
use crate::surface::Cx;
use crate::ui::Ui;
use smooth_compose::glass::{fade, go, put, scale, span};
use smooth_compose::parts::{glide, soft_edges_of};
use smooth_compose::Layer;
use smooth_core::color::Color;
use smooth_core::{rect, Rect};
use smooth_motion::Spring;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;

/// How a line is to look now. Painting says it, and `Verses` sees to it.
#[derive(Clone)]
pub struct Verse {
    pub n: usize,
    /// Its place on the scrolled part, and its size in large letters.
    pub at: Rect,
    /// Of the letters while it is sung, and how large it is at other times.
    pub size: f32,
    pub small: f32,
    pub ink: Color,
    /// How strong it is while another one is sung.
    pub quiet: f32,
    /// While it is sung.
    pub light: Option<Light>,
    /// Its words, each with its place, and which part of the time each one takes.
    pub pieces: Vec<(Rect, String)>,
    pub shares: Vec<(f32, f32)>,
}
/// The light that runs through a line: since when, for how long, both in seconds, and whether the song goes on.
#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub since: f64,
    pub lasts: f64,
    pub runs: bool,
}
/// What is to be seen of the list they are in.
pub struct View<'a> {
    pub kids: &'a VisualCollection,
    pub scroller: &'a Visual,
    pub scroll: f32,
    pub high: f32,
    pub total: f32,
    pub soft: f32,
}

/// What has not been sung yet of the line that is.
const DIM: f32 = 0.42;
/// A player tells where it is every now and then, and never quite exactly. Less than this is not worth a jump of the light.
const LATE: f64 = 0.12;

#[derive(Default)]
pub struct Verses {
    all: HashMap<usize, Live>,
}
struct Live {
    /// Moves and grows.
    holder: ContainerVisual,
    /// The same words twice: painted large, and painted small, so that they are crisp whenever they rest.
    large: Layer,
    small: Layer,
    made: Made,
    y: f32,
    on: bool,
    quiet: f32,
    rows: Vec<Row>,
    /// When the line began, by our clock, and whether the song goes on.
    began: Option<(Instant, f64, bool)>,
}
#[derive(PartialEq)]
struct Made {
    text: String,
    size: (f32, f32),
    ink: Color,
    k: f32,
    soft: bool,
}
/// The bright words of one row, which are cut off where the light ends.
struct Row {
    layer: Layer,
    clip: InsetClip,
    w: f32,
    marks: Marks,
}

/// Where the light is at which part of the time of a line.
type Marks = Vec<(f32, f32)>;
/// Where the light is in each row: top, height, and the marks.
fn rows(v: &Verse) -> Vec<(f32, f32, Marks)> {
    let mut out: Vec<(f32, f32, Marks)> = vec![];
    for (n, ((r, _), share)) in v.pieces.iter().zip(&v.shares).enumerate() {
        if out.last().is_none_or(|o| o.0 != r.y) {
            out.push((r.y, r.h, vec![(share.0, r.x)]));
        }
        // To the beginning of the next word, if that is in the same row.
        let to = v.pieces.get(n + 1).filter(|p| p.0.y == r.y).map_or(r.right(), |p| p.0.x);
        out.last_mut().expect("just added").2.push((share.1, to));
    }
    out
}
/// How far the light is in a row at this part of the time.
fn reached(marks: &[(f32, f32)], share: f32) -> f32 {
    let Some(next) = marks.iter().position(|m| m.0 > share) else { return marks.last().map_or(0.0, |m| m.1) };
    let Some(before) = next.checked_sub(1).map(|n| marks[n]) else { return 0.0 };
    before.1 + (marks[next].1 - before.1) * (share - before.0) / (marks[next].0 - before.0)
}

impl Row {
    /// Let the light run from `share` to the end of the line in `left`, or stand still there.
    fn run(&self, k: f32, share: f32, left: Duration) -> Result<()> {
        // What is cut off on the right, in pixels.
        let cut = |x: f32| if x <= 0.0 { self.w } else { (self.w - x * k).max(0.0) };
        // The last letter may reach a little over its end.
        let last = self.marks.last().map_or((0.0, 0.0), |m| (m.0, m.1 + 4.0));
        let now = if share >= last.0 { last.1 } else { reached(&self.marks, share) };
        if left < Duration::from_millis(20) || share >= last.0 {
            return put(&self.clip, h!("RightInset"), cut(now));
        }
        let c = self.clip.Compositor()?;
        let (a, even) = (c.CreateScalarKeyFrameAnimation()?, c.CreateLinearEasingFunction()?);
        a.InsertKeyFrame(0.0, cut(now))?;
        let part = |s: f32| ((s - share) / (1.0 - share)).clamp(0.0, 1.0);
        for (s, x) in self.marks.iter().filter(|m| m.0 > share) {
            // The row before this one comes first.
            a.InsertKeyFrameWithEasingFunction(part(*s).max(0.0001), cut(if *s == last.0 { last.1 } else { *x }), &even)?;
        }
        if part(last.0) < 1.0 {
            a.InsertKeyFrame(1.0, cut(last.1))?;
        }
        a.SetDuration(span(left))?;
        self.clip.StartAnimation(h!("RightInset"), &a)
    }
}

impl Live {
    fn new(cx: &Cx, view: &View, v: &Verse, made: Made) -> Result<Live> {
        let (k, c) = (cx.scale, &cx.gfx.compositor);
        let holder = c.CreateContainerVisual()?;
        let paint = |l: &Layer, by: f32| {
            l.paint(v.at.w * by, v.at.h * by + 2.0, k, |p| {
                let ui = Ui::new(p, cx.st, cx.ctx);
                for (r, word) in &v.pieces {
                    ui.text(word, rect(r.x * by, r.y * by, r.w * by + 6.0, r.h * by), v.size * by, 700, v.ink);
                }
            })
        };
        let (large, small) = (cx.gfx.layer()?, cx.gfx.layer()?);
        paint(&large, 1.0)?;
        paint(&small, v.small)?;
        scale(&small.visual, None, 1.0 / v.small, None, Duration::ZERO)?;
        holder.Children()?.InsertAtTop(&small.visual)?;
        holder.Children()?.InsertAtTop(&large.visual)?;
        let live = Live { holder, large, small, made, y: f32::NAN, on: false, quiet: v.quiet, rows: vec![], began: None };
        live.soften(cx, view, &live.large, 0.0, 1.0)?;
        live.soften(cx, view, &live.small, 0.0, 1.0 / v.small)?;
        Ok(live)
    }
    /// It fades at the ends of the list, wherever it is and however large.
    fn soften(&self, cx: &Cx, view: &View, l: &Layer, y: f32, by: f32) -> Result<()> {
        if view.soft <= 0.0 {
            return Ok(());
        }
        let k = cx.scale;
        soft_edges_of(cx.gfx, l, view.scroller, &self.holder.cast()?, (y, by), (view.high * k, view.total * k, view.soft * k))
    }
    /// The bright words, painted once it is their turn.
    fn lit(&mut self, cx: &Cx, view: &View, v: &Verse) -> Result<()> {
        let k = cx.scale;
        for (y, h, marks) in rows(v) {
            let layer = cx.gfx.layer()?;
            // On a whole pixel, and the words exactly over the dim ones.
            let top = (y * k).floor();
            layer.paint(v.at.w, h + 1.0, k, |p| {
                p.inner(rect(0.0, y - top / k, v.at.w, h), |p| {
                    let ui = Ui::new(p, cx.st, cx.ctx);
                    for (r, word) in v.pieces.iter().filter(|p| p.0.y == y) {
                        ui.text(word, rect(r.x, 0.0, r.w + 6.0, r.h), v.size, 700, v.ink);
                    }
                });
            })?;
            let clip = cx.gfx.compositor.CreateInsetClip()?;
            layer.visual.SetClip(&clip)?;
            glide(&layer.visual, 0.0, top, None)?;
            self.soften(cx, view, &layer, top, 1.0)?;
            self.holder.Children()?.InsertAtTop(&layer.visual)?;
            self.rows.push(Row { layer, clip, w: (v.at.w * k).ceil(), marks });
        }
        Ok(())
    }
    fn place(&mut self, cx: &Cx, view: &View, v: &Verse, spring: Option<Spring>) -> Result<()> {
        let (k, on, fresh) = (cx.scale, v.light.is_some(), self.y.is_nan());
        let spring = spring.filter(|_| !fresh);
        let time = if spring.is_some() { Duration::from_millis(320) } else { Duration::ZERO };
        let y = (v.at.y * k).round();
        if fresh {
            glide(&self.holder, (v.at.x * k).round(), y, None)?;
        } else if self.y != y {
            go(&self.holder, h!("Offset.Y"), None, y, spring, Duration::ZERO)?;
        }
        self.y = y;
        if fresh || self.on != on {
            scale(&self.holder, None, if on { 1.0 } else { v.small }, spring, Duration::ZERO)?;
            fade(&self.large.visual, None, if on { DIM } else { 0.0 }, time, Duration::ZERO)?;
        }
        if fresh || self.on != on || self.quiet != v.quiet {
            fade(&self.small.visual, None, if on { 0.0 } else { v.quiet }, time, Duration::ZERO)?;
        }
        (self.on, self.quiet) = (on, v.quiet);
        let Some(l) = v.light else {
            // The light goes out while the line gets small.
            if self.began.take().is_some() {
                for r in &self.rows {
                    fade(&r.layer.visual, None, 0.0, time, Duration::ZERO)?;
                }
            }
            return Ok(());
        };
        if self.rows.is_empty() {
            self.lit(cx, view, v)?;
        }
        let now = Instant::now();
        let same = self.began.is_some_and(|(at, since, runs)| {
            let should = since + if runs { now.duration_since(at).as_secs_f64() } else { 0.0 };
            runs == l.runs && (should - l.since).abs() < LATE
        });
        if same {
            return Ok(());
        }
        if self.began.is_none() {
            for r in &self.rows {
                fade(&r.layer.visual, None, 1.0, Duration::ZERO, Duration::ZERO)?;
            }
        }
        self.began = Some((now, l.since, l.runs));
        let share = (l.since / l.lasts).clamp(0.0, 1.0) as f32;
        let left = if l.runs && !cx.motion.reduced { Duration::from_secs_f64((l.lasts - l.since).max(0.0)) } else { Duration::ZERO };
        // Without animations the words are there all at once.
        self.rows.iter().try_for_each(|r| r.run(k, if cx.motion.reduced { 1.0 } else { share }, left))
    }
}

impl Verses {
    /// Only those near what is to be seen are there. With a spring they move from where they are.
    pub fn show(&mut self, cx: &Cx, view: &View, all: &[Verse], spring: Option<Spring>) -> Result<()> {
        if all.is_empty() && self.all.is_empty() {
            return Ok(());
        }
        let near = |v: &&Verse| v.light.is_some() || v.at.y < view.scroll + view.high * 1.6 && v.at.y + v.at.h > view.scroll - view.high * 0.6;
        let mut old = std::mem::take(&mut self.all);
        for v in all.iter().filter(near) {
            let made = Made { text: v.pieces.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join(" "), size: (v.at.w, v.at.h), ink: v.ink, k: cx.scale, soft: view.soft > 0.0 };
            let mut l = match old.remove(&v.n) {
                Some(l) if l.made == made && !l.large.stale() => l,
                other => {
                    if let Some(l) = other {
                        view.kids.Remove(&l.holder)?;
                    }
                    let l = Live::new(cx, view, v, made)?;
                    view.kids.InsertAtBottom(&l.holder)?;
                    l
                }
            };
            l.place(cx, view, v, spring)?;
            self.all.insert(v.n, l);
        }
        old.into_values().try_for_each(|l| view.kids.Remove(&l.holder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Two rows: "one two" and "three".
    fn verse() -> Verse {
        let pieces = vec![(rect(0.0, 0.0, 30.0, 32.0), "one".into()), (rect(40.0, 0.0, 30.0, 32.0), "two".into()), (rect(0.0, 32.0, 50.0, 32.0), "three".into())];
        Verse { n: 0, at: rect(0.0, 0.0, 80.0, 64.0), size: 25.0, small: 0.66, ink: Color::WHITE, quiet: 0.4, light: None, pieces, shares: vec![(0.0, 0.3), (0.3, 0.6), (0.6, 1.0)] }
    }
    #[test]
    fn the_light_goes_through_one_row_after_the_other() {
        let r = rows(&verse());
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].2, [(0.0, 0.0), (0.3, 40.0), (0.6, 70.0)]);
        assert_eq!(r[1].2, [(0.6, 0.0), (1.0, 50.0)]);
        let at = |s| (reached(&r[0].2, s).round(), reached(&r[1].2, s).round());
        assert_eq!([0.0, 0.15, 0.3, 0.45, 0.6, 0.8, 1.0].map(at), [(0.0, 0.0), (20.0, 0.0), (40.0, 0.0), (55.0, 0.0), (70.0, 0.0), (70.0, 25.0), (70.0, 50.0)]);
    }
}
