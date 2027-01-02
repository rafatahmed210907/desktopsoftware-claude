//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    shadow: Rc<Shadow>,
    pub shadow_reach: f32,
}
/// Utility: a picture of the shadow for each roundness. One for all of them was squeezed wherever the glass was lower than two of
/// its corners, which is every island and every label: then it did not begin where the glass ends. Issue 54.
struct Shadow {
    gfx: Rc<Gfx>,
    reach: f32,
    /// The largest corner.
    most: f32,
    strength: f32,
    made: RefCell<Vec<(u32, CompositionNineGridBrush)>>,
}
impl Shadow {
    fn brush(&self, corner: u32) -> Result<CompositionNineGridBrush> {
        if let Some(b) = self.made.borrow().iter().find(|b| b.0 == corner) {
            return Ok(b.1.clone());
        }
        let inset = self.reach + corner as f32;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, self.reach, corner as f32, self.strength);
        let layer = self.gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = self.gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        self.made.borrow_mut().push((corner, nine.clone()));
        Ok(nine)
    }
    /// The corner for glass that is `h` high at least and as round as `r`.
    fn corner(&self, h: f32, r: f32) -> u32 {
        r.min(h / 2.0).min(self.most).max(1.0) as u32
    }
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, most) = ((34.0 * scale).round(), (22.0 * scale).round());
        let shadow = Shadow { gfx: gfx.clone(), reach, most, strength, made: Default::default() };
        Ok(GlassStyle { backdrop, shadow: Rc::new(shadow), shadow_reach: reach })
    }
}

/// How much lower than the glass its shadow lies.
fn drop_of(reach: f32) -> f32 {
    (reach * 0.1).round()
}
fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // Utility: how far it is from where the glass, which lies a little higher, ends below. That is where the shadow
            // comes out and is darkest: a wide soft fall-off plus a tight contact shadow.
            let t = d + drop_of(reach);
            let out_there = t.max(0.0);
            let soft = (1.0 - out_there / (reach + drop_of(reach))).clamp(0.0, 1.0).powf(2.4) * 0.40;
            let tight = (1.0 - out_there / (reach * 0.3)).clamp(0.0, 1.0).powi(2) * 0.16;
            // Nothing below the glass itself: it would shine through while that comes and goes.
            let under = (1.0 + t.min(0.0) / (reach * 0.25)).clamp(0.0, 1.0);
            let a = ((soft + tight) * under * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

/// Utility: how far a shadow reaches to the left and to the right, in pixels; `None` is as far as it goes.
pub type Sides = (Option<f32>, Option<f32>);

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    /// Utility: where its pictures come from, and the corner of the one it has.
    cast: RefCell<Option<Rc<Shadow>>>,
    cornered: Cell<u32>,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    shaded: Cell<(Sides, f32)>,
    bared: Cell<bool>,
    /// Utility: a colour that lets nothing through lies over what is behind, from then on.
    covered: Cell<bool>,
    covers_at: Cell<Option<Instant>>,
    fade_until: Cell<Option<Instant>>,
    /// Utility: when the last movement is over for certain, and its end is said once more.
    rests_at: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    frosted: Cell<bool>,
    /// Utility: a colour laid over what is behind, below the tint. Only glass that was ever given one has it.
    washed: RefCell<Option<Wash>>,
}
struct Wash {
    visual: SpriteVisual,
    brush: CompositionColorBrush,
    now: (Color, f32),
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];
/// Utility: how far the glass goes on above its shape, which is then above the edge of the screen, so that only its lower
/// corners are round. After "A dynamic island at the top of the screen" by dayumcodes (github.com/fursonek/smooth/pull/45).
const LIFT: &HSTRING = h!("lift");
/// Utility: how far below its usual place the content is.
const SINK: &HSTRING = h!("sink");
/// Where the glass begins, and how large and round it is, with that.
const CORNER3: &str = "Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay - g.lift, 0)";
const WHOLE: &str = "Vector2(g.w, g.h + g.lift)";
const ROUNDED: &str = "Min(g.r, (g.h + g.lift) / 2)";

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay"), LIFT, SINK]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay - g.lift)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from(CORNER3))?;
        let size = expr(&HSTRING::from(WHOLE))?;
        let radius = expr(&HSTRING::from(format!("Vector2({ROUNDED}, {ROUNDED})")))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay - g.lift + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h + g.lift - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(&HSTRING::from(format!("Vector2({ROUNDED} - 0.5, {ROUNDED} - 0.5)")))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            cast: RefCell::new(None),
            cornered: Cell::new(0),
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            shaded: Cell::new(((None, None), 0.0)),
            bared: Cell::new(false),
            covered: Cell::new(false),
            covers_at: Cell::new(None),
            fade_until: Cell::new(None),
            rests_at: Cell::new(None),
            frost: RefCell::new(None),
            frosted: Cell::new(false),
            washed: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Utility: lay a colour over what is behind the glass, as strong as its alpha says; none at all is alpha 0. `own` is how
    /// much of the glass's own tint stays above it, and of the bright line around it, which would part it from its neighbour.
    pub fn wash(&self, colour: Color, own: f32, time: Duration) -> Result<()> {
        let c = &self.gfx.compositor;
        let mut washed = self.washed.borrow_mut();
        if washed.is_none() {
            if colour.a <= 0.0 && own >= 1.0 {
                return Ok(());
            }
            let v = c.CreateSpriteVisual()?;
            v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
            // It comes in its own colour, not out of black.
            let brush = c.CreateColorBrushWithColor(ui_color(colour.alpha(0.0)))?;
            v.SetBrush(&brush)?;
            self.tint.Parent()?.Children()?.InsertBelow(&v, &self.tint)?;
            v.SetIsVisible(!self.bared.get())?;
            *washed = Some(Wash { visual: v, brush, now: (colour.alpha(0.0), 1.0) });
        }
        let Some(w) = washed.as_mut().filter(|w| w.now != (colour, own)) else { return Ok(()) };
        // Leaving, it keeps its colour and only fades.
        let to = if colour.a <= 0.0 { w.now.0.alpha(0.0) } else { colour };
        w.now = (colour, own);
        // Behind a colour that lets nothing through nobody sees the blur, and Windows would make it all the same.
        if to.a >= 0.999 {
            if !self.covered.get() {
                self.covers_at.set(Some(Instant::now() + time + Duration::from_millis(60)));
            }
        } else {
            self.covers_at.set(None);
            self.covered.set(false);
            self.see_behind()?;
        }
        let a = c.CreateColorKeyFrameAnimation()?;
        a.InsertKeyFrame(1.0, ui_color(to))?;
        a.SetDuration(span(time.max(Duration::from_millis(1))))?;
        w.brush.StartAnimation(h!("Color"), &a)?;
        fade(&self.rim, None, own, time, Duration::ZERO)?;
        fade(&self.tint, None, own, time, Duration::ZERO)
    }
    /// Show what is behind, blurred, or not: not on glass that is bare, nor under a colour that hides it.
    fn see_behind(&self) -> Result<()> {
        let on = !self.bared.get() && !self.covered.get();
        self.backdrop.SetIsVisible(on)?;
        if let Some(f) = &*self.frost.borrow() {
            f.SetIsVisible(on && self.frosted.get())?;
        }
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            self.frosted.set(live);
        }
        self.see_behind()?;
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(&HSTRING::from(CORNER3))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(&HSTRING::from(WHOLE))?)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        *self.cast.borrow_mut() = Some(s.shadow.clone());
        self.cornered.set(0);
        let now = self.target();
        self.cast_from(now.rect.h, now.radius)?;
        let r = s.shadow_reach;
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - g.lift - {r} + {}, 0)", drop_of(r))))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + g.lift + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay + g.sink, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Utility: hang from the edge above: the glass goes on `lift` pixels above its shape. With 0 it floats, as all other glass.
    pub fn hang(&self, lift: f32) -> Result<()> {
        self.props.InsertScalar(LIFT, lift)
    }
    /// Utility: the content is `by` pixels further down than it would be, or up if that is negative: the rest of the glass is
    /// for something else.
    pub fn sink(&self, by: f32) -> Result<()> {
        self.props.InsertScalar(SINK, by)
    }
    /// Utility: nothing of the glass itself is to be seen, only what is on it: it lies on another piece.
    pub fn bare(&self, on: bool) -> Result<()> {
        if self.bared.replace(on) == on {
            return Ok(());
        }
        for v in [&self.tint, &self.shadow] {
            v.SetIsVisible(!on)?;
        }
        // The colour it may have had from the window above the bar: the glass it lies on now has that itself.
        if let Some(w) = &*self.washed.borrow() {
            w.visual.SetIsVisible(!on)?;
        }
        self.see_behind()?;
        self.rim.SetIsVisible(!on)
    }
    /// Does anything of the glass itself show? For tests.
    pub fn plain(&self) -> Result<bool> {
        let washed = self.washed.borrow().as_ref().map_or(Ok(false), |w| w.visual.IsVisible())?;
        Ok(!washed && !self.tint.IsVisible()? && !self.rim.IsVisible()? && !self.backdrop.IsVisible()?)
    }
    pub fn is_bare(&self) -> bool {
        self.bared.get()
    }
    /// Utility: small curves of `colour` where it leaves the edge it hangs from, `r` pixels large. Not for glass that lets
    /// something through: they would be another piece of it.
    pub fn flare(&self, r: f32, colour: Color) -> Result<()> {
        for left in [true, false] {
            let l = self.gfx.layer()?;
            l.paint(r, r, 1.0, |p| p.flare(left, colour))?;
            let x = if left { format!("-{r}") } else { "+ g.w".into() };
            // They go with it, and are gone before it is.
            l.visual.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax {x}, Min(g.py - g.h * g.ay, 0), 0)")))?)?;
            self.root.Children()?.InsertAtTop(&l.visual)?;
        }
        Ok(())
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        // On its way it is as low as the lower of the two.
        let low = Some(self.shape(now).rect.h).filter(|h| spring.is_some() && *h > 1.0).map_or(s.rect.h, |h| h.min(s.rect.h));
        self.cast_from(low, s.radius)?;
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        let last = vals.iter().filter_map(|a| a.rests_at()).max().filter(|t| *t > now);
        self.rests_at.set(last.map(|t| t + Duration::from_millis(80)));
        Ok(())
    }
    /// Utility: give the shadow the picture that fits glass of this height and roundness.
    fn cast_from(&self, h: f32, r: f32) -> Result<()> {
        let Some(s) = &*self.cast.borrow() else { return Ok(()) };
        let corner = s.corner(h, r);
        if self.cornered.replace(corner) != corner {
            self.shadow.SetBrush(&s.brush(corner)?)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    /// Utility: if it is at rest, say once more where.
    pub fn settle(&self) {
        let now = Instant::now();
        if self.visible() && self.settled(now) {
            self.rests_at.set(Some(now));
        }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// Utility: come out of `home`, solid nearly from the start.
    pub fn unfold(&self, home: Home, time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        // Fast at first, and a long soft landing.
        let ease = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.12, Y: 0.9 }, Vector2 { X: 0.2, Y: 1.0 })?;
        self.run(&SIDES, Some(home.small), 0.0, 1.0, 1.0, &ease, time)?;
        self.run(&[h!("Opacity")], Some(0.0), 0.0, 1.0, 0.3, &ease, time)
    }
    /// Utility: fly into `home`. It stays solid until it is nearly there. The compositor does all of it.
    pub fn stow(&self, home: Home, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        // Sets out gently and gets faster: it goes, it does not arrive.
        let ease = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.45, Y: 0.05 }, Vector2 { X: 0.8, Y: 0.55 })?;
        self.run(&SIDES, None, 0.0, home.small, 1.0, &ease, time)?;
        self.run(&[h!("Opacity")], None, 0.7, 0.0, 1.0, &ease, time)
    }
    /// Utility: grow out of `home` on a spring. What it comes from is gone by then, so it can be seen from the start.
    pub fn burst(&self, home: Home, on: Option<Spring>) -> Result<()> {
        self.show()?;
        if on.is_none() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        scale(&self.root, Some(home.small), 1.0, on, Duration::ZERO)?;
        fade(&self.root, Some(0.4), 1.0, Duration::from_millis(120), Duration::ZERO)
    }
    /// Utility: and back. It arrives there, and what it came from takes over in the last part.
    pub fn tuck(&self, home: Home, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        self.root.SetCenterPoint(Vector3 { X: home.at.0, Y: home.at.1, Z: 0.0 })?;
        let ease = self.gfx.compositor.CreateCubicBezierEasingFunction(Vector2 { X: 0.3, Y: 0.0 }, Vector2 { X: 0.15, Y: 1.0 })?;
        self.run(&SIDES, None, 0.0, home.small, 0.9, &ease, time)?;
        self.run(&[h!("Opacity")], None, 0.72, 0.0, 1.0, &ease, time)
    }
    /// From `from`, or from where it is, to `to`: it sets out at `out` and is there at `there`, both shares of the time.
    #[allow(clippy::too_many_arguments)]
    fn run(&self, names: &[&HSTRING], from: Option<f32>, out: f32, to: f32, there: f32, ease: &CubicBezierEasingFunction, time: Duration) -> Result<()> {
        let a = self.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        match from {
            Some(f) => a.InsertKeyFrame(out, f)?,
            None => a.InsertExpressionKeyFrame(out, h!("this.StartingValue"))?,
        }
        a.InsertKeyFrameWithEasingFunction(there, to, ease)?;
        if there < 1.0 {
            a.InsertKeyFrame(1.0, to)?;
        }
        a.SetDuration(span(time))?;
        names.iter().try_for_each(|n| self.root.StartAnimation(n, &a))
    }
    /// Utility: how far the shadow may reach to the left and to the right, so that it does not lie on the neighbours.
    /// `None`: as far as it goes. `reach` is that of the style in use.
    pub fn shade(&self, sides: Sides, reach: f32) -> Result<()> {
        if self.shaded.replace((sides, reach)) == (sides, reach) {
            return Ok(());
        }
        if sides == (None, None) {
            return self.shadow.SetClip(None::<&CompositionClip>);
        }
        let clip = self.gfx.compositor.CreateInsetClip()?;
        clip.SetLeftInset(sides.0.map_or(0.0, |s| (reach - s).max(0.0)))?;
        clip.SetRightInset(sides.1.map_or(0.0, |s| (reach - s).max(0.0)))?;
        self.shadow.SetClip(&clip)
    }
    /// Utility: come or go without moving. `to`: how much of it can be seen then.
    pub fn dim(&self, to: f32, time: Duration) -> Result<()> {
        if to > 0.0 {
            let from = (!self.root.IsVisible()?).then_some(0.0);
            self.visible.set(true);
            self.fade_until.set(None);
            self.root.SetIsVisible(true)?;
            return fade(&self.root, from, to.min(1.0), time, Duration::ZERO);
        }
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        if self.covers_at.get().is_some_and(|t| now >= t) {
            self.covers_at.set(None);
            self.covered.set(true);
            self.see_behind()?;
        }
        // Utility: on some laptops a panel fell back to the height of the bar when its movement was over.
        if self.rests_at.get().is_some_and(|t| now >= t) {
            self.rests_at.set(None);
            for (n, a) in NAMES.iter().zip(self.values.borrow().iter()) {
                put(&self.props, n, a.target())?;
            }
        }
        let fades = match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None)?,
            other => other,
        };
        Ok(fades.into_iter().chain(self.covers_at.get()).chain(self.rests_at.get()).min())
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            // Utility: what is written down there is where it ends. It was where it came from, and whenever Windows let go
            // of the movement, that was what came back.
            props.InsertScalar(name, target)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Utility: where something comes from and goes back to: the point that stays while it shrinks, and how small it gets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Home {
    pub at: (f32, f32),
    pub small: f32,
}
impl Home {
    /// `panel` shrinks until it fits into `from`, the button or island it came from, and its middle ends up on that.
    pub fn new(panel: Rect, from: Rect) -> Home {
        let small = (from.w.min(from.h * 1.6) / panel.w.max(1.0)).clamp(0.04, 0.6);
        let stays = |from: f32, own: f32| (from - small * own) / (1.0 - small);
        Home { at: (stays(from.cx(), panel.cx()), stays(from.cy(), panel.cy())), small }
    }
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Utility: put something where it is at rest: so large, and `at` if that is its to say. Windows can lose one number of a movement
/// while the screen wakes: icons stayed a third as wide as they are high, and the button for the desktop lay on the clock. Issue 81.
pub fn still(v: &impl Interface, size: f32, at: Option<(f32, f32)>) -> Result<()> {
    let v: Visual = v.cast()?;
    v.SetScale(Vector3 { X: size, Y: size, Z: 1.0 })?;
    SIDES.iter().try_for_each(|n| put(&v, n, size))?;
    let Some((x, y)) = at else { return Ok(()) };
    v.SetOffset(Vector3 { X: x, Y: y, Z: 0.0 })?;
    put(&v, h!("Offset.X"), x)?;
    put(&v, h!("Offset.Y"), y)
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WinRT::*;

    /// Windows looks at the formulas of an animation only when it starts.
    #[test]
    fn a_panel_comes_and_flies_back() {
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::gfx::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let glass = Glass::new(&gfx, (800.0, 600.0)).unwrap();
        glass.show().unwrap();
        let time = Duration::from_millis(200);
        // A colour comes, changes and goes.
        for (hex, own) in [(0x204060u32, 0.2), (0x802010, 0.2)] {
            glass.wash(smooth_shapes::color::rgb(hex).alpha(0.8), own, time).unwrap();
        }
        glass.wash(Color::BLACK.alpha(0.0), 1.0, Duration::ZERO).unwrap();
        let home = Home::new(rect(100.0, 50.0, 500.0, 300.0), rect(400.0, 560.0, 40.0, 40.0));
        glass.unfold(home, time).unwrap();
        assert!(glass.visible() && !glass.leaving());
        glass.stow(home, time).unwrap();
        assert!(glass.leaving() && !glass.visible());
        assert!(glass.tick(Instant::now()).unwrap().is_some(), "still to be seen");
        assert!(glass.tick(Instant::now() + time).unwrap().is_none() && !glass.leaving());
        // The same for a folder that grows out of its icon.
        glass.burst(home, Some(Spring { omega: 17.0, zeta: 0.72 })).unwrap();
        assert!(glass.visible());
        glass.tuck(home, time).unwrap();
        assert!(glass.leaving() && glass.tick(Instant::now() + time).unwrap().is_none());
        // Without animations it is gone at once.
        glass.show().unwrap();
        glass.stow(home, Duration::ZERO).unwrap();
        assert!(!glass.leaving() && !glass.visible());
    }
    /// Whatever Windows does with a movement, what is written down is where it ends, and it is said again afterwards.
    #[test]
    fn a_shape_is_written_down_before_it_moves() {
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::gfx::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let gfx = Gfx::new().unwrap();
        let glass = Glass::new(&gfx, (800.0, 600.0)).unwrap();
        glass.set_anchor(0.5, 1.0).unwrap();
        let shape = |w: f32, h: f32| Shape { rect: rect(100.0, 590.0 - h, w, h), radius: 12.0 };
        let written = || {
            let mut v = 0.0;
            glass.props.TryGetScalar(h!("h"), &mut v).unwrap();
            v
        };
        glass.move_to(shape(200.0, 44.0), None).unwrap();
        assert_eq!((written(), glass.tick(Instant::now()).unwrap()), (44.0, None));
        let spring = Some(Spring { omega: 15.0, zeta: 0.78 });
        glass.move_to(shape(360.0, 500.0), spring).unwrap();
        assert_eq!(written(), 500.0);
        let end = glass.tick(Instant::now()).unwrap().expect("to be looked at once more");
        // A second change on the way counts from then on.
        glass.move_to(shape(360.0, 540.0), spring).unwrap();
        assert!(written() == 540.0 && glass.tick(Instant::now()).unwrap().unwrap() >= end);
        assert_eq!(glass.tick(end + Duration::from_secs(1)).unwrap(), None);
        assert_eq!(glass.target().rect.h, 540.0);
    }
    #[test]
    fn a_panel_ends_on_the_button_it_came_from() {
        let (panel, button) = (rect(620.0, 300.0, 1000.0, 612.0), rect(490.0, 1030.0, 73.0, 40.0));
        let h = Home::new(panel, button);
        // Where a point of the panel is when it has become that small.
        let end = |v: f32, stays: f32| stays + (v - stays) * h.small;
        assert!((end(panel.cx(), h.at.0) - button.cx()).abs() < 0.01 && (end(panel.cy(), h.at.1) - button.cy()).abs() < 0.01);
        assert!(panel.w * h.small <= button.w && h.small > 0.03);
        assert!(Home::new(panel, rect(5.0, 5.0, 0.0, 0.0)).small > 0.0, "a point will do");
    }

    #[test]
    fn the_shadow_is_soft_and_only_around_the_glass() {
        let (reach, corner) = (34.0, 22.0);
        let n = (reach + corner) as u32 * 2 + 2;
        let line = |strength: f32| -> Vec<u8> {
            let px = shadow_pixels(n, reach, corner, strength);
            (0..n).map(|y| px[((y * n + n / 2) * 4 + 3) as usize]).collect()
        };
        let one = line(1.0);
        assert_eq!(one[n as usize / 2], 0, "nothing below the glass");
        assert!(one[n as usize - 1] < 4, "gone where the picture ends: {}", one[n as usize - 1]);
        // Darkest where the glass ends, and lighter with every pixel from there.
        let edge = (n as f32 - reach - drop_of(reach)) as usize;
        assert!(one[edge..].windows(2).all(|w| w[0] >= w[1]), "{:?}", &one[edge..]);
        assert!((120..160).contains(&one[edge]), "{}", one[edge]);
        assert!(line(1.5).iter().all(|a| *a < 230), "never a black edge");
        assert!(line(0.0).iter().all(|a| *a == 0));
    }
}
