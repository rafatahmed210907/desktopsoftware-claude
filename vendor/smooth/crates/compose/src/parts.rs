//! Small things that move on top of painted content. The compositor runs all of them; once
//! started they cost the program nothing. Sizes are physical pixels.
use crate::gfx::{Gfx, Layer};
use crate::glass::{fade, go, put, span, ui_color};
use crate::painter::TextStyle;
use smooth_motion::Spring;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn v3(x: f32, y: f32) -> Vector3 {
    Vector3 { X: x, Y: y, Z: 0.0 }
}

/// Move a visual to a place, on a spring or at once.
pub fn glide(v: &impl Interface, x: f32, y: f32, on: Option<Spring>) -> Result<()> {
    let v: Visual = v.cast()?;
    match on {
        Some(s) => {
            go(&v, h!("Offset.X"), None, x, Some(s), Duration::ZERO)?;
            go(&v, h!("Offset.Y"), None, y, Some(s), Duration::ZERO)
        }
        None => {
            v.SetOffset(v3(x, y))?;
            put(&v, h!("Offset.X"), x)?;
            put(&v, h!("Offset.Y"), y)
        }
    }
}

/// Let a visual go on up or down as fast as it was pushed, in pixels per second.
pub fn push(v: &impl Interface, y: f32, speed: f32, s: Spring) -> Result<()> {
    let v: CompositionObject = v.cast()?;
    let a = v.Compositor()?.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetInitialVelocity(speed)?;
    a.SetFinalValue(&windows::Foundation::PropertyValue::CreateSingle(y)?.cast::<windows::Foundation::IReference<f32>>()?)?;
    v.StartAnimation(h!("Offset.Y"), &a)
}

/// A rounded outline or highlight that glides from place to place.
pub struct Frame {
    pub visual: ShapeVisual,
    geo: CompositionRoundedRectangleGeometry,
    shape: CompositionSpriteShape,
    line: f32,
    at: Cell<Option<Rect>>,
}

impl Frame {
    /// `line`: thickness of the outline; 0 for a filled highlight.
    pub fn new(gfx: &Gfx, area: (f32, f32), line: f32, col: Color) -> Result<Frame> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(area.0, area.1))?;
        visual.SetOpacity(0.0)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        let shape = c.CreateSpriteShapeWithGeometry(&geo)?;
        if line > 0.0 {
            shape.SetStrokeThickness(line)?;
        }
        visual.Shapes()?.Append(&shape)?;
        let f = Frame { visual, geo, shape, line, at: Cell::new(None) };
        f.color(gfx, col)?;
        Ok(f)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        if self.line > 0.0 {
            self.shape.SetStrokeBrush(&b)
        } else {
            self.shape.SetFillBrush(&b)
        }
    }
    pub fn at(&self) -> Option<Rect> {
        self.at.get()
    }
    /// Glides when it is already showing, otherwise appears in place.
    pub fn go(&self, r: Rect, radius: f32, on: Option<Spring>, time: Duration) -> Result<()> {
        let was = self.at.replace(Some(r));
        if was == Some(r) {
            return Ok(());
        }
        let i = self.line / 2.0;
        let a = r.inset(i, i);
        let q = (radius - i).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        self.geo.SetCornerRadius(v2(q, q))?;
        match on.filter(|_| was.is_some()) {
            Some(k) => self.shape_to(a, k)?,
            None => {
                self.geo.SetOffset(v2(a.x, a.y))?;
                self.geo.SetSize(v2(a.w, a.h))?;
                Self::parts(a).into_iter().try_for_each(|(n, v)| put(&self.geo, n, v))?;
            }
        }
        if was.is_none() {
            fade(&self.visual, None, 1.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
    fn shape_to(&self, a: Rect, on: Spring) -> Result<()> {
        Self::parts(a).into_iter().try_for_each(|(n, v)| go(&self.geo, n, None, v, Some(on), Duration::ZERO))
    }
    fn parts(a: Rect) -> [(&'static HSTRING, f32); 4] {
        [(h!("Offset.X"), a.x), (h!("Offset.Y"), a.y), (h!("Size.X"), a.w), (h!("Size.Y"), a.h)]
    }
    /// Draw in by `by` under a finger, and out again with 0.
    pub fn squeeze(&self, by: f32, on: Option<Spring>) -> Result<()> {
        let i = self.line / 2.0 + by;
        match (self.at.get(), on) {
            (Some(r), Some(s)) => self.shape_to(r.inset(i, i), s),
            _ => Ok(()),
        }
    }
    pub fn hide(&self, time: Duration) -> Result<()> {
        if self.at.take().is_some() {
            fade(&self.visual, None, 0.0, time, Duration::ZERO)?;
        }
        Ok(())
    }
}

/// Utility: a ring, or what is left of one, from the top around to the right. It runs down in the compositor.
pub struct Arc {
    pub visual: ShapeVisual,
    ring: CompositionEllipseGeometry,
}
impl Arc {
    pub fn new(gfx: &Gfx, r: Rect, line: f32, col: Color) -> Result<Arc> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let ring = c.CreateEllipseGeometry()?;
        ring.SetCenter(v2(r.w / 2.0, r.h / 2.0))?;
        ring.SetRadius(v2((r.w - line) / 2.0, (r.h - line) / 2.0))?;
        let s = c.CreateSpriteShapeWithGeometry(&ring)?;
        s.SetStrokeBrush(&c.CreateColorBrushWithColor(ui_color(col))?)?;
        s.SetStrokeThickness(line)?;
        s.SetStrokeStartCap(CompositionStrokeCap::Round)?;
        s.SetStrokeEndCap(CompositionStrokeCap::Round)?;
        visual.Shapes()?.Append(&s)?;
        Ok(Arc { visual, ring })
    }
    /// `share` of it is there now, and none in `time`; `None`: it stays.
    pub fn run(&self, share: f32, time: Option<Duration>) -> Result<()> {
        self.ring.SetTrimStart(1.0 - share.clamp(0.0, 1.0))?;
        let Some(time) = time.filter(|t| !t.is_zero()) else { return Ok(()) };
        let c = self.ring.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(time))?;
        self.ring.StartAnimation(h!("TrimStart"), &a)
    }
}

impl Arc {
    /// Utility: it fills up to this in `time`, from where it is; `None`: a piece of it goes round and round, for as long as
    /// this ring is there.
    pub fn fill(&self, share: Option<f32>, time: Option<Duration>) -> Result<()> {
        let c = self.ring.Compositor()?;
        let time = time.filter(|t| !t.is_zero());
        let center = self.visual.Size()?;
        self.visual.SetCenterPoint(v3(center.X / 2.0, center.Y / 2.0))?;
        if share.is_none() && time.is_some() {
            let a = c.CreateScalarKeyFrameAnimation()?;
            let even = c.CreateLinearEasingFunction()?;
            a.InsertKeyFrameWithEasingFunction(0.0, 0.0, &even)?;
            a.InsertKeyFrameWithEasingFunction(1.0, 360.0, &even)?;
            a.SetDuration(span(Duration::from_millis(1600)))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            self.visual.StartAnimation(h!("RotationAngleInDegrees"), &a)?;
        }
        let to = share.unwrap_or(0.22).clamp(0.0, 1.0);
        let Some(time) = time else {
            self.ring.StopAnimation(h!("TrimEnd"))?;
            return self.ring.SetTrimEnd(to);
        };
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, to, &c.CreateLinearEasingFunction()?)?;
        a.SetDuration(span(time))?;
        self.ring.StartAnimation(h!("TrimEnd"), &a)
    }
    /// Nothing of it yet.
    pub fn empty(&self) -> Result<()> {
        self.ring.SetTrimStart(0.0)?;
        self.ring.SetTrimEnd(0.0)
    }
}

/// Bars that dance to the music.
pub struct Wave {
    pub visual: ShapeVisual,
    props: CompositionPropertySet,
    shapes: Vec<CompositionSpriteShape>,
    /// Utility: they move by themselves.
    dances: std::cell::Cell<bool>,
}
const BAR: [&HSTRING; 5] = [h!("a"), h!("b"), h!("c"), h!("d"), h!("e")];

impl Wave {
    pub fn new(gfx: &Gfx, r: Rect, col: Color) -> Result<Wave> {
        let c = &gfx.compositor;
        let visual = c.CreateShapeVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        let props = c.CreatePropertySet()?;
        let step = r.w / BAR.len() as f32;
        let w = (step * 0.62).round().max(2.0);
        let mut shapes = vec![];
        for (i, n) in BAR.iter().enumerate() {
            props.InsertScalar(n, 0.0)?;
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.SetCornerRadius(v2(w / 2.0, w / 2.0))?;
            let x = (i as f32 * step + (step - w) / 2.0).round();
            let tall = format!("({w} + ({} - {w}) * p.{n})", r.h);
            for (name, e) in [(h!("Size"), format!("Vector2({w}, {tall})")), (h!("Offset"), format!("Vector2({x}, ({} - {tall}) / 2)", r.h))] {
                let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
                e.SetReferenceParameter(h!("p"), &props)?;
                geo.StartAnimation(name, &e)?;
            }
            let s = c.CreateSpriteShapeWithGeometry(&geo)?;
            visual.Shapes()?.Append(&s)?;
            shapes.push(s);
        }
        let w = Wave { visual, props, shapes, dances: Default::default() };
        w.color(gfx, col)?;
        Ok(w)
    }
    pub fn color(&self, gfx: &Gfx, col: Color) -> Result<()> {
        let b = gfx.compositor.CreateColorBrushWithColor(ui_color(col))?;
        self.shapes.iter().try_for_each(|s| s.SetFillBrush(&b))
    }
    pub fn dances(&self) -> bool {
        self.dances.get()
    }
    /// Loudness of each bar, 0–1; it is reached in `time`. Not for those that move by themselves.
    pub fn set(&self, levels: &[f32; 5], time: Duration) -> Result<()> {
        if self.dances() {
            return Ok(());
        }
        let c = self.props.Compositor()?;
        // Utility: many times a second they are only put there. Something that moves all the time makes Windows draw the glass
        // around it with every picture the screen shows.
        if time.is_zero() {
            for (n, v) in BAR.iter().zip(levels) {
                self.props.StopAnimation(n)?;
                self.props.InsertScalar(n, v.clamp(0.0, 1.0))?;
            }
            return Ok(());
        }
        for (n, v) in BAR.iter().zip(levels) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrameWithEasingFunction(1.0, v.clamp(0.0, 1.0), &c.CreateLinearEasingFunction()?)?;
            a.SetDuration(span(time))?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// Utility: how each bar goes up and down when nobody listens to the music: times in seconds, and heights on the way. The
/// times have nothing in common, so it does not look like something that starts over.
const DANCE_STEP: Duration = Duration::from_millis(50);
fn dance_steps(time: f32) -> u32 {
    (time / DANCE_STEP.as_secs_f32()).round().max(1.0) as u32
}
/// How high a bar is at a moment of its way, 0–1, softly from one height to the next and back to the first.
fn dance_at(high: &[f32; 4], at: f32) -> f32 {
    let x = at.clamp(0.0, 1.0) * 4.0;
    let i = (x as usize).min(3);
    let (a, b, t) = (high[i], high[(i + 1) % 4], x - i as f32);
    a + (b - a) * t * t * (3.0 - 2.0 * t)
}
pub const DANCE: [(f32, [f32; 4]); 5] = [(1.13, [0.35, 0.9, 0.5, 0.75]), (0.89, [0.7, 0.3, 1.0, 0.45]), (1.31, [0.95, 0.5, 0.8, 0.3]), (1.01, [0.4, 0.85, 0.35, 0.95]), (1.21, [0.6, 0.25, 0.7, 0.4])];
impl Wave {
    /// Utility: go up and down by itself, in the compositor, until it is taken away.
    pub fn dance(&self) -> Result<()> {
        self.dances.set(true);
        let c = self.props.Compositor()?;
        // In steps that all of them take at the same moments, 20 a second: smooth enough for something this small, and on a
        // screen with 144 Hz a seventh of the work.
        let hold = c.CreateStepEasingFunctionWithStepCount(1)?;
        for (n, (time, high)) in BAR.iter().zip(DANCE) {
            let a = c.CreateScalarKeyFrameAnimation()?;
            let steps = dance_steps(time);
            a.InsertKeyFrame(0.0, dance_at(&high, 0.0))?;
            for i in 1..=steps {
                let at = i as f32 / steps as f32;
                a.InsertKeyFrameWithEasingFunction(at, dance_at(&high, at), &hold)?;
            }
            a.SetDuration(span(DANCE_STEP * steps))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            self.props.StartAnimation(n, &a)?;
        }
        Ok(())
    }
}

/// A line of text too long for its place, passing by with soft edges.
pub struct Marquee {
    pub visual: SpriteVisual,
    _text: Layer,
    _mask: Layer,
}
impl Marquee {
    pub fn new(gfx: &Rc<Gfx>, r: Rect, scale: f32, text: &str, style: TextStyle) -> Result<Marquee> {
        let c = &gfx.compositor;
        // The edge on the left lies before the text, so its first letter is whole at rest.
        const SOFT: f32 = 8.0;
        let r = rect(r.x - SOFT * scale, r.y, r.w + SOFT * scale, r.h);
        let one = gfx.shared.measure(text, style.size, style.weight, None).0.ceil() + 36.0;
        let (w, h) = (r.w / scale, r.h / scale);
        let line = gfx.layer()?;
        line.paint(one + w, h, scale, |p| {
            p.text(text, rect(SOFT, 0.0, one, h), style);
            p.text(text, rect(SOFT + one, 0.0, one, h), style);
        })?;
        let mask = gfx.layer()?;
        mask.paint(w, h, scale, |p| {
            let white = Color::WHITE;
            p.fill_gradient(p.area(), 0.0, &[(0.0, white.alpha(0.0)), (SOFT / w, white), (0.9, white), (1.0, white.alpha(0.0))], true)
        })?;
        let b = c.CreateMaskBrush()?;
        b.SetSource(line.brush())?;
        b.SetMask(mask.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetSize(v2(r.w, r.h))?;
        visual.SetOffset(v3(r.x, r.y))?;
        visual.SetBrush(&b)?;
        // Rest, pass by, rest again.
        let a = c.CreateScalarKeyFrameAnimation()?;
        let linear = c.CreateLinearEasingFunction()?;
        let (rest, go) = (3.0, one / 32.0);
        a.InsertKeyFrame(0.0, 0.0)?;
        a.InsertKeyFrame(rest / (rest + go), 0.0)?;
        a.InsertKeyFrameWithEasingFunction(1.0, -(one * scale).round(), &linear)?;
        a.SetDuration(span(Duration::from_secs_f32(rest + go)))?;
        // Utility: twice, then it rests, looking as it did at first: the text stands there twice. A new title starts over.
        a.SetIterationBehavior(AnimationIterationBehavior::Count)?;
        a.SetIterationCount(2)?;
        line.brush().StartAnimation(h!("Offset.X"), &a)?;
        Ok(Marquee { visual, _text: line, _mask: mask })
    }
}

/// Let a strip of scrolled content fade out at the edges of its view instead of being cut off.
/// `scroller` moves the strips, `y` is the strip's place on it, `view` and `total` are heights.
pub fn soft_edges(gfx: &Gfx, strip: &Layer, scroller: &Visual, y: f32, view: f32, total: f32, soft: f32) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    g.SetStartPoint(v2(0.0, 0.0))?;
    g.SetEndPoint(v2(0.0, view))?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        Ok(e)
    };
    // Nothing fades at an end that has been reached.
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(last as u8 as f32, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("Offset"), &expr(format!("Vector2(0, -s.Offset.Y - {y})"))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(strip.brush())?;
    b.SetMask(&g)?;
    strip.visual.SetBrush(&b)
}

/// Utility: the same for something that moves and grows on the scrolled part. `holder` lies on `scroller` and moves and scales it; in
/// there it begins at `y` and is drawn `by` times as large.
pub fn soft_edges_of(gfx: &Gfx, layer: &Layer, scroller: &Visual, holder: &Visual, (y, by): (f32, f32), (view, total, soft): (f32, f32, f32)) -> Result<()> {
    let c = &gfx.compositor;
    let g = c.CreateLinearGradientBrush()?;
    g.SetMappingMode(CompositionMappingMode::Absolute)?;
    let expr = |e: String| -> Result<ExpressionAnimation> {
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(e))?;
        e.SetReferenceParameter(h!("s"), scroller)?;
        e.SetReferenceParameter(h!("h"), holder)?;
        Ok(e)
    };
    // Where the view begins and ends, as the layer sees it.
    let seen = |at: f32| format!("Vector2(0, ({at} - s.Offset.Y - h.Offset.Y - h.Scale.Y * {y}) / (h.Scale.Y * {by}))");
    let top = format!("Clamp(-s.Offset.Y, 0, {soft}) / {view}");
    let bottom = format!("1 - Clamp({total} - {view} + s.Offset.Y, 0, {soft}) / {view}");
    for (a, at) in [(0.0, None), (1.0, Some(top)), (1.0, Some(bottom)), (0.0, None)] {
        let last = g.ColorStops()?.Size()? == 3;
        let s = c.CreateColorGradientStopWithOffsetAndColor(if last { 1.0 } else { 0.0 }, ui_color(Color::WHITE.alpha(a)))?;
        if let Some(e) = at {
            s.StartAnimation(h!("Offset"), &expr(e)?)?;
        }
        g.ColorStops()?.Append(&s)?;
    }
    g.StartAnimation(h!("StartPoint"), &expr(seen(0.0))?)?;
    g.StartAnimation(h!("EndPoint"), &expr(seen(view))?)?;
    let b = c.CreateMaskBrush()?;
    b.SetSource(layer.brush())?;
    b.SetMask(&g)?;
    layer.visual.SetBrush(&b)
}

/// The blinking line in a text field.
pub struct Caret {
    pub visual: SpriteVisual,
}
impl Caret {
    pub fn new(gfx: &Gfx, col: Color) -> Result<Caret> {
        let visual = gfx.compositor.CreateSpriteVisual()?;
        visual.SetBrush(&gfx.compositor.CreateColorBrushWithColor(ui_color(col))?)?;
        Ok(Caret { visual })
    }
    /// Every move starts the blink over, so it is always visible while typing.
    pub fn place(&self, r: Rect) -> Result<()> {
        self.visual.SetOffset(v3(r.x.round(), r.y.round()))?;
        self.visual.SetSize(v2(r.w.max(1.0).round(), r.h.round()))?;
        let c = self.visual.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        let step = c.CreateStepEasingFunctionWithStepCount(1)?;
        a.InsertKeyFrame(0.0, 1.0)?;
        a.InsertKeyFrameWithEasingFunction(0.5, 0.0, &step)?;
        a.InsertKeyFrameWithEasingFunction(1.0, 1.0, &step)?;
        a.SetDuration(span(Duration::from_millis(1060)))?;
        a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
        self.visual.StartAnimation(h!("Opacity"), &a)
    }
}

/// How far the pointer reaches: icons near it grow. One per bar.
pub struct Lens {
    pub props: CompositionPropertySet,
}
impl Lens {
    pub fn new(gfx: &Gfx) -> Result<Lens> {
        let props = gfx.compositor.CreatePropertySet()?;
        props.InsertScalar(h!("x"), 0.0)?;
        props.InsertScalar(h!("k"), 0.0)?;
        Ok(Lens { props })
    }
    /// Let a visual centred at `x` (in the lens' coordinates) grow up to `max` times.
    pub fn attach(&self, v: &Visual, reach: f32, max: f32) -> Result<()> {
        let c = v.Compositor()?;
        let near = "Max(0, 1 - Abs(this.Target.Offset.X + this.Target.Size.X / 2 - l.x) / r)";
        let e = c.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1 + l.k * m * {near} * {near} * (3 - 2 * {near}), 1)")))?;
        e.SetReferenceParameter(h!("l"), &self.props)?;
        e.SetScalarParameter(h!("r"), reach)?;
        e.SetScalarParameter(h!("m"), max - 1.0)?;
        v.StartAnimation(h!("Scale"), &e)
    }
    pub fn follow(&self, x: f32) -> Result<()> {
        self.props.InsertScalar(h!("x"), x)
    }
    /// 1 while the pointer is over the bar, 0 otherwise.
    pub fn strength(&self, k: f32, time: Duration) -> Result<()> {
        let c = self.props.Compositor()?;
        let a = c.CreateScalarKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, k)?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        self.props.StartAnimation(h!("k"), &a)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_dance_in_steps_they_take_together() {
        for (time, high) in DANCE {
            let n = dance_steps(time);
            assert!(((n * DANCE_STEP).as_secs_f32() - time).abs() < 0.026);
            for (at, wanted) in [(0.0, high[0]), (0.25, high[1]), (1.0, high[0])] {
                assert!((dance_at(&high, at) - wanted).abs() < 1e-5);
            }
            assert!((0..=n).all(|i| (0.0..=1.0).contains(&dance_at(&high, i as f32 / n as f32))));
        }
    }
}
