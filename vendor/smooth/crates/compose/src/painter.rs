//! A small vocabulary for drawing interface: rounded boxes, text, icons, rings, charts.
//! All coordinates are device-independent pixels.
use crate::gfx::Gfx;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows_numerics::{Matrix3x2, Vector2};

const ICONS: &str = "Segoe Fluent Icons";
const ICONS_FALLBACK: &str = "Segoe MDL2 Assets";
/// Utility: two of the icons that are not, or perhaps not, in the older one, and what stands in for the second.
const MEMORY: char = '\u{EEA0}';
const HIDE: char = '\u{ED1A}';
const REMOVE: char = '\u{E738}';
/// Utility: Windows' own typeface, small and large. Windows 10 has only the older one, and asked for one that is not there it
/// takes whatever it finds, with other widths and without the weights in between.
const SYSTEM: [&str; 2] = ["Segoe UI Variable Text", "Segoe UI Variable Display"];
const SYSTEM_FALLBACK: &str = "Segoe UI";
/// Utility: draw as on Windows 10, to look at that without one. Only in what is built for trying.
fn as_on_10() -> bool {
    cfg!(debug_assertions) && std::env::var_os("SMOOTH_AS_10").is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub align: Align,
    pub color: Color,
    /// Break into lines instead of ending with an ellipsis.
    pub wrap: bool,
}

type Key = (u32, u16, Align, bool, bool);

/// Fonts; the same for every device.
pub struct Shared {
    dwrite: IDWriteFactory,
    formats: RefCell<HashMap<Key, IDWriteTextFormat>>,
    family: RefCell<(HSTRING, HSTRING)>,
    new_icons: std::cell::OnceCell<bool>,
    /// The language of the texts. It decides which typeface stands in for signs that the chosen one does not have.
    locale: RefCell<HSTRING>,
    round: ID2D1StrokeStyle,
    /// Figures of equal width, so clocks and percentages do not wobble.
    tabular: IDWriteTypography,
    widths: RefCell<Widths>,
    /// Texts that did not fit where they were drawn, once somebody asked for them.
    cut: RefCell<Option<std::collections::BTreeSet<String>>>,
}

/// The size of a line of text, by its text, size and weight.
type Widths = HashMap<(String, u32, u16), (f32, f32)>;

impl Shared {
    pub(crate) fn new(factory: &ID2D1Factory1) -> Result<Self> {
        unsafe {
            let cap = D2D1_STROKE_STYLE_PROPERTIES { startCap: D2D1_CAP_STYLE_ROUND, endCap: D2D1_CAP_STYLE_ROUND, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 1.0, ..Default::default() };
            let dwrite: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let tabular = dwrite.CreateTypography()?;
            tabular.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
            let shared = Self {
                dwrite,
                tabular,
                widths: Default::default(),
                cut: Default::default(),
                formats: Default::default(),
                family: Default::default(),
                new_icons: Default::default(),
                locale: Default::default(),
                round: factory.cast::<ID2D1Factory>()?.CreateStrokeStyle(&cap, None)?,
            };
            shared.set_family("");
            Ok(shared)
        }
    }
    /// Empty name: the system's own typeface.
    pub fn set_family(&self, name: &str) {
        let sys = name.is_empty() || !self.has_family(name);
        *self.family.borrow_mut() = if !sys {
            (name.into(), name.into())
        } else if self.has_family(SYSTEM[0]) {
            (SYSTEM[0].into(), SYSTEM[1].into())
        } else {
            (SYSTEM_FALLBACK.into(), SYSTEM_FALLBACK.into())
        };
        self.formats.borrow_mut().clear();
        self.widths.borrow_mut().clear();
    }
    /// Texts that were drawn since the last call and had to be cut. Nothing is collected before the first one.
    pub fn cut(&self) -> Vec<String> {
        self.cut.replace(Some(Default::default())).into_iter().flatten().collect()
    }
    /// A tag such as `ja-JP`.
    pub fn set_locale(&self, tag: &str) {
        if *self.locale.borrow() != tag {
            *self.locale.borrow_mut() = tag.into();
            self.formats.borrow_mut().clear();
            self.widths.borrow_mut().clear();
        }
    }
    /// Utility: whether the icons of Windows 11 are here. Asked for with every icon, so it is remembered.
    fn has_new_icons(&self) -> bool {
        *self.new_icons.get_or_init(|| self.has_family(ICONS))
    }
    pub fn has_family(&self, name: &str) -> bool {
        if as_on_10() && (name == ICONS || SYSTEM.contains(&name)) {
            return false;
        }
        unsafe {
            let mut c = None;
            let (mut i, mut ok) = (0, BOOL(0));
            self.dwrite.GetSystemFontCollection(&mut c, false).is_ok() && c.is_some_and(|c: IDWriteFontCollection| c.FindFamilyName(&HSTRING::from(name), &mut i, &mut ok).is_ok()) && ok.as_bool()
        }
    }
    fn format(&self, size: f32, weight: u16, align: Align, wrap: bool, icon: bool) -> Result<IDWriteTextFormat> {
        let key = ((size * 100.0) as u32, weight, align, wrap, icon);
        if let Some(f) = self.formats.borrow().get(&key) {
            return Ok(f.clone());
        }
        unsafe {
            let fam = self.family.borrow();
            let name = if icon {
                HSTRING::from(if self.has_new_icons() { ICONS } else { ICONS_FALLBACK })
            } else if size >= 18.0 {
                fam.1.clone()
            } else {
                fam.0.clone()
            };
            let f = self.dwrite.CreateTextFormat(&name, None, DWRITE_FONT_WEIGHT(weight as i32), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, size, &*self.locale.borrow())?;
            f.SetTextAlignment(match align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(if wrap { DWRITE_PARAGRAPH_ALIGNMENT_NEAR } else { DWRITE_PARAGRAPH_ALIGNMENT_CENTER })?;
            f.SetWordWrapping(if wrap { DWRITE_WORD_WRAPPING_WRAP } else { DWRITE_WORD_WRAPPING_NO_WRAP })?;
            if !icon {
                let dots = self.dwrite.CreateEllipsisTrimmingSign(&f)?;
                f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &dots)?;
            }
            self.formats.borrow_mut().insert(key, f.clone());
            Ok(f)
        }
    }
    fn layout(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> Result<IDWriteTextLayout> {
        unsafe {
            let f = self.format(size, weight, Align::Left, wrap.is_some(), false)?;
            let l = self.dwrite.CreateTextLayout(&text.encode_utf16().collect::<Vec<_>>(), &f, wrap.unwrap_or(1e5), 1e5)?;
            l.SetTypography(&self.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX })?;
            Ok(l)
        }
    }
    /// Width and height of one line, or of a wrapped paragraph.
    pub fn measure(&self, text: &str, size: f32, weight: u16, wrap: Option<f32>) -> (f32, f32) {
        let key = (text.to_string(), (size * 100.0) as u32, weight);
        if let Some(m) = self.widths.borrow().get(&key).filter(|_| wrap.is_none()) {
            return *m;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        let Ok(()) = self.layout(text, size, weight, wrap).and_then(|l| unsafe { l.GetMetrics(&mut m) }) else { return (0.0, 0.0) };
        let out = (m.widthIncludingTrailingWhitespace, m.height);
        if wrap.is_none() {
            let mut w = self.widths.borrow_mut();
            if w.len() > 2000 {
                w.clear();
            }
            w.insert(key, out);
        }
        out
    }
    /// Which character is at `x`.
    pub fn char_at(&self, text: &str, size: f32, weight: u16, x: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, None) else { return 0 };
            if l.HitTestPoint(x, 1.0, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let u16s = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars()
                .take_while(|c| {
                    n += c.len_utf16();
                    n <= u16s
                })
                .count()
        }
    }
    /// Utility: a paragraph `w` wide in which some words look different.
    pub fn flow(&self, text: &str, l: Letters, w: f32, spans: &[Span]) -> Option<Flow> {
        let mut units = vec![0];
        text.chars().for_each(|c| units.push(units[units.len() - 1] + c.len_utf16() as u32));
        let layout = self.layout(text, l.size, l.weight, Some(w)).ok()?;
        let mut flow = Flow { layout, units, colours: vec![], high: 0.0 };
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX };
        unsafe {
            if l.mono {
                flow.layout.SetFontFamilyName(w!("Consolas"), all).ok()?;
            }
            for s in spans {
                let (r, l) = (flow.range(s.from, s.to), &flow.layout);
                if s.bold {
                    l.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, r).ok()?;
                }
                if s.italic {
                    l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r).ok()?;
                }
                if s.underline {
                    l.SetUnderline(true, r).ok()?;
                }
                if s.strike {
                    l.SetStrikethrough(true, r).ok()?;
                }
                if let Some((w, h)) = s.room {
                    let gap: IDWriteInlineObject = Gap(w, h).into();
                    l.SetInlineObject(&gap, r).ok()?;
                }
                flow.colours.extend(s.colour.map(|c| (r, c)));
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            flow.layout.GetMetrics(&mut m).ok()?;
            flow.high = m.height;
        }
        Some(flow)
    }
    /// Utility: which character of a paragraph `w` wide is at this point.
    pub fn char_in(&self, text: &str, size: f32, weight: u16, w: f32, x: f32, y: f32) -> usize {
        unsafe {
            let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
            let Ok(l) = self.layout(text, size, weight, Some(w)) else { return 0 };
            if l.HitTestPoint(x, y, &mut trail, &mut inside, &mut m).is_err() {
                return 0;
            }
            let to = m.textPosition as usize + if trail.as_bool() { m.length as usize } else { 0 };
            let mut n = 0;
            text.chars().take_while(|c| { n += c.len_utf16(); n <= to }).count()
        }
    }
    /// Utility: where the caret stands before character `at` of such a paragraph, and how high it is.
    pub fn caret_in(&self, text: &str, size: f32, weight: u16, w: f32, at: usize) -> Rect {
        let before: usize = text.chars().take(at).map(char::len_utf16).sum();
        unsafe {
            let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            match self.layout(text, size, weight, Some(w)) {
                Ok(l) if l.HitTestTextPosition(before as u32, false, &mut x, &mut y, &mut m).is_ok() => rect(x, y, 0.0, m.height),
                _ => rect(0.0, 0.0, 0.0, size * 1.33),
            }
        }
    }
    /// Utility: the boxes behind the characters `from..to` of such a paragraph.
    pub fn marked_in(&self, text: &str, size: f32, weight: u16, w: f32, from: usize, to: usize) -> Vec<Rect> {
        let units = |n: usize| text.chars().take(n).map(char::len_utf16).sum::<usize>() as u32;
        let (a, b) = (units(from), units(to));
        let mut boxes = vec![DWRITE_HIT_TEST_METRICS::default(); 128];
        let mut n = 0;
        let read = |l: IDWriteTextLayout| unsafe { l.HitTestTextRange(a, b - a, 0.0, 0.0, Some(&mut boxes), &mut n) };
        if b <= a || self.layout(text, size, weight, Some(w)).and_then(read).is_err() {
            return vec![];
        }
        boxes.iter().take(n as usize).map(|m| rect(m.left, m.top, m.width.max(3.0), m.height)).collect()
    }
}

/// Utility: how the characters `from..to` of a paragraph look, where they differ from the rest of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub colour: Option<Color>,
    /// It is no text but leaves so much room, for a picture.
    pub room: Option<(f32, f32)>,
}
/// Utility: the letters of a paragraph as a whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letters {
    pub size: f32,
    pub weight: u16,
    /// All of them equally wide.
    pub mono: bool,
}
/// Utility: a paragraph whose words do not all look alike, broken into lines.
pub struct Flow {
    layout: IDWriteTextLayout,
    /// Where each character begins, and the end, as Windows counts them.
    units: Vec<u32>,
    colours: Vec<(DWRITE_TEXT_RANGE, Color)>,
    pub high: f32,
}
impl Flow {
    fn range(&self, from: usize, to: usize) -> DWRITE_TEXT_RANGE {
        let at = |n: usize| self.units[n.min(self.units.len() - 1)];
        DWRITE_TEXT_RANGE { startPosition: at(from), length: at(to).saturating_sub(at(from)) }
    }
    /// Where the caret stands before character `at`, and how high it is.
    pub fn caret(&self, at: usize) -> Rect {
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let _ = unsafe { self.layout.HitTestTextPosition(self.range(at, at).startPosition, false, &mut x, &mut y, &mut m) };
        rect(x, y, 0.0, m.height)
    }
    /// Which character is at this point.
    pub fn char_at(&self, x: f32, y: f32) -> usize {
        let (mut trail, mut inside, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default());
        if unsafe { self.layout.HitTestPoint(x, y, &mut trail, &mut inside, &mut m) }.is_err() {
            return 0;
        }
        let to = m.textPosition + if trail.as_bool() { m.length } else { 0 };
        self.units.iter().rposition(|u| *u <= to).unwrap_or(0)
    }
    /// The boxes behind some of the characters.
    pub fn marked(&self, from: usize, to: usize) -> Vec<Rect> {
        let r = self.range(from, to);
        let mut boxes = vec![DWRITE_HIT_TEST_METRICS::default(); 256];
        let mut n = 0;
        if r.length == 0 || unsafe { self.layout.HitTestTextRange(r.startPosition, r.length, 0.0, 0.0, Some(&mut boxes), &mut n) }.is_err() {
            return vec![];
        }
        boxes.iter().take(n as usize).map(|m| rect(m.left, m.top, m.width, m.height)).collect()
    }
}
/// What leaves the room for a picture between words. The picture itself is painted by whoever knows it.
#[implement(IDWriteInlineObject)]
struct Gap(f32, f32);
impl IDWriteInlineObject_Impl for Gap_Impl {
    fn Draw(&self, _: *const core::ffi::c_void, _: Ref<IDWriteTextRenderer>, _: f32, _: f32, _: BOOL, _: BOOL, _: Ref<IUnknown>) -> Result<()> {
        Ok(())
    }
    fn GetMetrics(&self) -> Result<DWRITE_INLINE_OBJECT_METRICS> {
        Ok(DWRITE_INLINE_OBJECT_METRICS { width: self.0, height: self.1, baseline: self.1, supportsSideways: false.into() })
    }
    fn GetOverhangMetrics(&self) -> Result<DWRITE_OVERHANG_METRICS> {
        Ok(Default::default())
    }
    fn GetBreakConditions(&self, before: *mut DWRITE_BREAK_CONDITION, after: *mut DWRITE_BREAK_CONDITION) -> Result<()> {
        unsafe {
            before.write(DWRITE_BREAK_CONDITION_NEUTRAL);
            after.write(DWRITE_BREAK_CONDITION_NEUTRAL);
        }
        Ok(())
    }
}

/// An image in main memory; uploaded once per device.
pub struct Bitmap {
    pub w: u32,
    pub h: u32,
    /// Premultiplied BGRA.
    pub bgra: Vec<u8>,
    gpu: RefCell<Option<(u64, ID2D1Bitmap1)>>,
}

impl Bitmap {
    pub fn new(w: u32, h: u32, bgra: Vec<u8>) -> Rc<Bitmap> {
        assert_eq!(bgra.len(), (w * h * 4) as usize);
        Rc::new(Bitmap { w, h, bgra, gpu: RefCell::new(None) })
    }
    /// Utility: let go of the copy the painter has. Painted again, it gets a new one.
    pub fn unload(&self) {
        self.gpu.borrow_mut().take();
    }
}

pub struct Painter<'a> {
    pub(crate) dc: &'a ID2D1DeviceContext,
    gfx: &'a Gfx,
    base: Matrix3x2,
    pub scale: f32,
    pub size: (f32, f32),
    /// What can be seen of the area; anything outside is not worth drawing.
    seen: Rect,
    clips: Vec<Rect>,
}

fn c(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}
fn r(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: v.x, top: v.y, right: v.right(), bottom: v.bottom() }
}
fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

impl<'a> Painter<'a> {
    pub(crate) fn new(dc: &'a ID2D1DeviceContext, gfx: &'a Gfx, base: Matrix3x2, scale: f32, size: (f32, f32)) -> Self {
        unsafe {
            dc.SetTransform(&base);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        }
        Self { dc, gfx, base, scale, size, seen: rect(0.0, 0.0, size.0, size.1), clips: vec![] }
    }
    /// Utility: another surface of the same device.
    pub(crate) fn like<'b>(&'b self, dc: &'b ID2D1DeviceContext, size: (f32, f32)) -> Painter<'b> {
        Painter::new(dc, self.gfx, Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 }, 1.0, size)
    }
    pub fn shared(&self) -> &'a Shared {
        &self.gfx.shared
    }
    pub fn area(&self) -> Rect {
        rect(0.0, 0.0, self.size.0, self.size.1)
    }
    /// Whether any of `a` shows.
    pub fn sees(&self, a: Rect) -> bool {
        a.x < self.seen.right() && a.right() > self.seen.x && a.y < self.seen.bottom() && a.bottom() > self.seen.y
    }
    fn brush(&self, col: Color) -> Option<ID2D1SolidColorBrush> {
        unsafe { self.dc.CreateSolidColorBrush(&c(col), None).ok() }
    }
    fn gradient(&self, stops: &[(f32, Color)], a: (f32, f32), b: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let s: Vec<_> = stops.iter().map(|s| D2D1_GRADIENT_STOP { position: s.0, color: c(s.1) }).collect();
            let col = self.dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
            self.dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &col).ok()
        }
    }
    pub fn fill(&self, a: Rect, radius: f32, col: Color) {
        if col.a <= 0.0 || a.w <= 0.0 || a.h <= 0.0 || !self.sees(a) {
            return;
        }
        let q = radius.min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn fill_gradient(&self, a: Rect, radius: f32, stops: &[(f32, Color)], horizontal: bool) {
        let q = radius.min(a.w / 2.0).min(a.h / 2.0);
        let end = if horizontal { (a.right(), a.y) } else { (a.x, a.bottom()) };
        if let Some(b) = self.gradient(stops, (a.x, a.y), end) {
            unsafe { self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b) }
        }
    }
    pub fn stroke(&self, a: Rect, radius: f32, width: f32, col: Color) {
        let a = a.inset(width / 2.0, width / 2.0);
        let q = (radius - width / 2.0).max(0.0).min(a.w / 2.0).min(a.h / 2.0);
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: q, radiusY: q }, &b, width, None) }
        }
    }
    pub fn circle(&self, x: f32, y: f32, radius: f32, col: Color) {
        if let Some(b) = self.brush(col) {
            unsafe { self.dc.FillEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b) }
        }
    }
    fn path(&self, build: impl FnOnce(&ID2D1GeometrySink)) -> Option<ID2D1PathGeometry1> {
        unsafe {
            let g = self.gfx.factory.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            build(&s);
            s.Close().ok()?;
            Some(g)
        }
    }
    /// An arc from twelve o'clock, clockwise; `from` and `to` in 0..=1.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(&self, x: f32, y: f32, radius: f32, width: f32, from: f32, to: f32, col: Color) {
        let len = (to - from).clamp(0.0, 1.0);
        if len <= 0.002 {
            return;
        }
        if len >= 0.999 {
            if let Some(b) = self.brush(col) {
                unsafe { self.dc.DrawEllipse(&D2D1_ELLIPSE { point: v2(x, y), radiusX: radius, radiusY: radius }, &b, width, None) }
            }
            return;
        }
        let at = |t: f32| {
            let (s, c) = (t * std::f32::consts::TAU).sin_cos();
            v2(x + radius * s, y - radius * c)
        };
        let g = self.path(|s| unsafe {
            s.BeginFigure(at(from), D2D1_FIGURE_BEGIN_HOLLOW);
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: at(from + len),
                size: D2D_SIZE_F { width: radius, height: radius },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if len > 0.5 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.DrawGeometry(&g, &b, width, &self.gfx.shared.round) }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, value: f32, col: Color, track: Color) {
        self.arc(x, y, radius, width, 0.0, 1.0, track);
        self.arc(x, y, radius, width, 0.0, value.clamp(0.0, 1.0), col);
    }
    /// A smooth line through `values` (0..=1, left to right), optionally with a soft fill below.
    pub fn chart(&self, a: Rect, values: &[f32], width: f32, col: Color, fill: bool) {
        if values.len() < 2 {
            return;
        }
        let step = a.w / (values.len() - 1) as f32;
        let p = |i: usize| (a.x + i as f32 * step, a.bottom() - values[i].clamp(0.0, 1.0) * a.h);
        let curve = |s: &ID2D1GeometrySink| unsafe {
            for i in 1..values.len() {
                let (p0, p1) = (p(i - 1), p(i));
                let mx = (p0.0 + p1.0) / 2.0;
                s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(mx, p0.1), point2: v2(mx, p1.1), point3: v2(p1.0, p1.1) });
            }
        };
        if fill {
            let g = self.path(|s| unsafe {
                s.BeginFigure(v2(a.x, a.bottom()), D2D1_FIGURE_BEGIN_FILLED);
                s.AddLine(v2(p(0).0, p(0).1));
                curve(s);
                s.AddLine(v2(a.right(), a.bottom()));
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
            });
            if let (Some(g), Some(b)) = (g, self.gradient(&[(0.0, col.alpha(col.a * 0.35)), (1.0, col.alpha(0.0))], (a.x, a.y), (a.x, a.bottom()))) {
                unsafe { self.dc.FillGeometry(&g, &b, None) }
            }
        }
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(p(0).0, p(0).1), D2D1_FIGURE_BEGIN_HOLLOW);
            curve(s);
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.DrawGeometry(&g, &b, width, &self.gfx.shared.round) }
        }
    }
    /// One line, vertically centred in `a`, ending with an ellipsis when it does not fit.
    pub fn text(&self, s: &str, a: Rect, t: TextStyle) {
        if let Some(cut) = self.gfx.shared.cut.borrow_mut().as_mut() {
            let (w, h) = self.gfx.shared.measure(s, t.size, t.weight, t.wrap.then_some(a.w));
            if a.w > 0.0 && if t.wrap { h > a.h + 0.5 } else { w > a.w + 0.5 } {
                cut.insert(s.to_string());
            }
        }
        if s.is_empty() || a.w <= 0.0 || !self.sees(a) {
            return;
        }
        let Some(b) = self.brush(t.color) else { return };
        unsafe {
            let sh = &self.gfx.shared;
            let Ok(f) = sh.format(t.size, t.weight, t.align, t.wrap, false) else { return };
            let utf: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = sh.dwrite.CreateTextLayout(&utf, &f, a.w, a.h) else { return };
            let _ = l.SetTypography(&sh.tabular, DWRITE_TEXT_RANGE { startPosition: 0, length: utf.len() as u32 });
            self.dc.DrawTextLayout(v2(a.x, a.y), &l, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_CLIP);
        }
    }
    /// Utility: such a paragraph with its upper left corner there.
    pub fn flow(&self, f: &Flow, x: f32, y: f32, col: Color) {
        if !self.sees(rect(x, y, 1e5, f.high)) {
            return;
        }
        let Some(b) = self.brush(col) else { return };
        unsafe {
            for (r, c) in &f.colours {
                let _ = self.brush(*c).map(|b| f.layout.SetDrawingEffect(&b, *r));
            }
            self.dc.DrawTextLayout(v2(x, y), &f.layout, &b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
    }
    pub fn measure(&self, s: &str, size: f32, weight: u16) -> f32 {
        self.gfx.shared.measure(s, size, weight, None).0
    }
    /// How high the text gets when it is broken into lines of this width.
    pub fn height(&self, s: &str, size: f32, weight: u16, w: f32) -> f32 {
        self.gfx.shared.measure(s, size, weight, Some(w)).1
    }
    /// A glyph from the system icon font, centred in `a`.
    pub fn icon(&self, glyph: char, a: Rect, size: f32, col: Color) {
        if !self.sees(a) {
            return;
        }
        // Utility: the icons of Windows 10 have no memory.
        if glyph == MEMORY && !self.gfx.shared.has_new_icons() {
            return self.memory(a, size, col);
        }
        let glyph = if glyph == HIDE && !self.gfx.shared.has_new_icons() { REMOVE } else { glyph };
        let Some(b) = self.brush(col) else { return };
        unsafe {
            let Ok(f) = self.gfx.shared.format(size, 400, Align::Center, false, true) else { return };
            let mut buf = [0u16; 2];
            let grow = a.inset(-size, -size);
            self.dc.DrawText(glyph.encode_utf16(&mut buf), &f, &r(grow), &b, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
    /// Utility: a memory module: a board with three chips, and its contacts below.
    fn memory(&self, a: Rect, size: f32, col: Color) {
        let (w, h, line) = (size * 0.94, size * 0.5, (size * 0.075).max(1.0));
        let board = rect(a.cx() - w / 2.0, a.cy() - h / 2.0 - size * 0.08, w, h);
        self.stroke(board, size * 0.09, line, col);
        let step = w / 4.0;
        for i in 1..=3 {
            self.fill(rect(board.x + step * i as f32 - size * 0.065, board.y + h * 0.3, size * 0.13, h * 0.4), 0.0, col);
        }
        for i in 0..5 {
            self.fill(rect(board.x + w * (0.14 + 0.18 * i as f32) - line / 2.0, board.bottom(), line, size * 0.13), 0.0, col);
        }
    }
    /// Utility: the same, turned clockwise around its middle.
    pub fn icon_turned(&self, glyph: char, a: Rect, size: f32, col: Color, degrees: f32) {
        let (b, k, (x, y)) = (self.base, self.scale, a.center_point());
        let (sin, cos) = degrees.to_radians().sin_cos();
        let turned = Matrix3x2 { M11: cos * k, M12: sin * k, M21: -sin * k, M22: cos * k, M31: b.M31 + k * (x - x * cos + y * sin), M32: b.M32 + k * (y - x * sin - y * cos) };
        unsafe { self.dc.SetTransform(&turned) };
        self.icon(glyph, a, size, col);
        unsafe { self.dc.SetTransform(&b) };
    }
    pub(crate) fn upload(&self, b: &Bitmap) -> Option<ID2D1Bitmap1> {
        let gen = self.gfx.generation();
        if let Some((g, x)) = b.gpu.borrow().as_ref() {
            if *g == gen {
                return Some(x.clone());
            }
        }
        let made = unsafe {
            self.dc.CreateBitmap(
                D2D_SIZE_U { width: b.w, height: b.h },
                Some(b.bgra.as_ptr() as _),
                b.w * 4,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )
        }
        .ok()?;
        *b.gpu.borrow_mut() = Some((gen, made.clone()));
        Some(made)
    }
    /// The image covering `a` (cropped, never stretched), with rounded corners.
    pub fn image(&self, b: &Bitmap, a: Rect, radius: f32, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        let k = (a.w / b.w as f32).max(a.h / b.h as f32);
        let (w, h) = (b.w as f32 * k, b.h as f32 * k);
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: a.cx() - w / 2.0, M32: a.cy() - h / 2.0 };
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            let bp = D2D1_BRUSH_PROPERTIES { opacity, transform: m };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&bp)) {
                self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: radius, radiusY: radius }, &br);
            }
        }
    }
    /// Utility: the image stretched over `whole`, of which only what lies in `a` is shown.
    pub fn image_part(&self, b: &Bitmap, whole: Rect, a: Rect, radius: f32, opacity: f32) {
        let Some(img) = self.upload(b).filter(|_| self.sees(a)) else { return };
        let m = Matrix3x2 { M11: whole.w / b.w as f32, M12: 0.0, M21: 0.0, M22: whole.h / b.h as f32, M31: whole.x, M32: whole.y };
        unsafe {
            let props = D2D1_BITMAP_BRUSH_PROPERTIES1 { extendModeX: D2D1_EXTEND_MODE_CLAMP, extendModeY: D2D1_EXTEND_MODE_CLAMP, interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR };
            if let Ok(br) = self.dc.CreateBitmapBrush(&img, Some(&props), Some(&D2D1_BRUSH_PROPERTIES { opacity, transform: m })) {
                self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r(a), radiusX: radius, radiusY: radius }, &br);
            }
        }
    }
    /// Utility: all of the area but a quarter of a circle: what is left between an edge and something round that hangs from it.
    pub fn flare(&self, left: bool, col: Color) {
        let a = self.area();
        let (corner, side, below) = if left { (a.right(), a.x, a.right()) } else { (a.x, a.right(), a.x) };
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(corner, a.y), D2D1_FIGURE_BEGIN_FILLED);
            s.AddLine(v2(side, a.y));
            s.AddArc(&D2D1_ARC_SEGMENT {
                point: v2(below, a.bottom()),
                size: D2D_SIZE_F { width: a.w, height: a.h },
                rotationAngle: 0.0,
                sweepDirection: if left { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                arcSize: D2D1_ARC_SIZE_SMALL,
            });
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.FillGeometry(&g, &b, None) }
        }
    }
    /// Utility: a filled shape with straight sides.
    pub fn shape(&self, points: &[(f32, f32)], col: Color) {
        let Some((first, rest)) = points.split_first() else { return };
        let g = self.path(|s| unsafe {
            s.BeginFigure(v2(first.0, first.1), D2D1_FIGURE_BEGIN_FILLED);
            rest.iter().for_each(|p| s.AddLine(v2(p.0, p.1)));
            s.EndFigure(D2D1_FIGURE_END_CLOSED);
        });
        if let (Some(g), Some(b)) = (g, self.brush(col)) {
            unsafe { self.dc.FillGeometry(&g, &b, None) }
        }
    }
    /// The whole image inside `a`, keeping its shape.
    pub fn image_fit(&self, b: &Bitmap, a: Rect, opacity: f32) {
        if !self.sees(a) {
            return;
        }
        let Some(img) = self.upload(b) else { return };
        let k = (a.w / b.w as f32).min(a.h / b.h as f32);
        let to = r(a.center(b.w as f32 * k, b.h as f32 * k));
        unsafe { self.dc.DrawBitmap(&img, Some(&to), opacity, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }
    }
    /// Draw inside `r` as if it were a painter of its own.
    pub fn inner(&mut self, r: Rect, draw: impl FnOnce(&mut Painter)) {
        let base = Matrix3x2 { M31: self.base.M31 + r.x * self.scale, M32: self.base.M32 + r.y * self.scale, ..self.base };
        let mut p = Painter::new(self.dc, self.gfx, base, self.scale, (r.w, r.h));
        // Things may stick out of `r`, so only the outer limits count.
        p.seen = self.seen.offset(-r.x, -r.y);
        draw(&mut p);
        drop(p);
        unsafe { self.dc.SetTransform(&self.base) }
    }
    /// Utility: draw inside `r`, given in units of this painter, with units of another size.
    pub fn zoomed(&mut self, r: Rect, k: f32, draw: impl FnOnce(&mut Painter)) {
        let base = Matrix3x2 { M11: self.base.M11 * k, M22: self.base.M22 * k, M31: self.base.M31 + r.x * self.scale, M32: self.base.M32 + r.y * self.scale, ..self.base };
        draw(&mut Painter::new(self.dc, self.gfx, base, self.scale * k, (r.w / k, r.h / k)));
        unsafe { self.dc.SetTransform(&self.base) }
    }
    /// Utility: all that is drawn is this strong.
    pub fn faded(&mut self, opacity: f32, draw: impl FnOnce(&mut Painter)) {
        let all = D2D1_LAYER_PARAMETERS1 { contentBounds: r(self.area()), opacity, maskTransform: Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 }, ..Default::default() };
        unsafe { self.dc.PushLayer(&all, None) };
        draw(self);
        unsafe { self.dc.PopLayer() };
    }
    pub fn clip(&mut self, a: Rect) {
        unsafe { self.dc.PushAxisAlignedClip(&r(a), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
        self.clips.push(self.seen);
        let s = self.seen;
        let (x, y) = (s.x.max(a.x), s.y.max(a.y));
        self.seen = rect(x, y, (s.right().min(a.right()) - x).max(0.0), (s.bottom().min(a.bottom()) - y).max(0.0));
    }
    pub fn unclip(&mut self) {
        if let Some(s) = self.clips.pop() {
            self.seen = s;
            unsafe { self.dc.PopAxisAlignedClip() }
        }
    }
    /// Black pixels of a rounded, blurred box: the shadow texture.
    pub(crate) fn raw(&self, w: u32, h: u32, bgra: &[u8]) {
        let b = Bitmap { w, h, bgra: bgra.to_vec(), gpu: RefCell::new(None) };
        if let Some(img) = self.upload(&b) {
            unsafe { self.dc.DrawBitmap(&img, Some(&r(rect(0.0, 0.0, w as f32 / self.scale, h as f32 / self.scale))), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None) }
        }
    }
}

impl Drop for Painter<'_> {
    fn drop(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
    }
}
