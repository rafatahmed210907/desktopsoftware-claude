//! Utility: a note as Apple has it: paragraphs of several kinds, words that look different, and pictures between them that
//! cannot be taken away here. No drawing. Places count characters, not bytes.
use crate::edit::{joined, Move, Preedit};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// What stands for a picture, a table or a file in the text.
pub const OBJECT: char = '\u{fffc}';
/// A new line that begins no new paragraph.
pub const BREAK: char = '\u{2028}';
/// How many steps can be taken back.
const STEPS: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    Title,
    Heading,
    Subheading,
    #[default]
    Body,
    Mono,
    Bullet,
    Dash,
    Number,
    Check,
}
impl Style {
    pub const ALL: [Style; 9] = [Style::Title, Style::Heading, Style::Subheading, Style::Body, Style::Mono, Style::Bullet, Style::Dash, Style::Number, Style::Check];
    pub fn lists(self) -> bool {
        matches!(self, Style::Bullet | Style::Dash | Style::Number | Style::Check)
    }
    pub fn heads(self) -> bool {
        matches!(self, Style::Title | Style::Heading | Style::Subheading)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    pub id: String,
    pub kind: String,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trait {
    Bold,
    Italic,
    Underline,
    Strike,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub link: Option<Rc<str>>,
    pub object: Option<Rc<Object>>,
}
impl Look {
    pub fn has(&self, t: Trait) -> bool {
        match t {
            Trait::Bold => self.bold,
            Trait::Italic => self.italic,
            Trait::Underline => self.underline,
            Trait::Strike => self.strike,
        }
    }
    fn set(&mut self, t: Trait, on: bool) {
        *match t {
            Trait::Bold => &mut self.bold,
            Trait::Italic => &mut self.italic,
            Trait::Underline => &mut self.underline,
            Trait::Strike => &mut self.strike,
        } = on;
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Para {
    pub style: Style,
    pub indent: u8,
    pub done: bool,
    pub text: Vec<char>,
    /// One for each character.
    pub looks: Vec<Look>,
}
impl Para {
    pub fn words(&self) -> String {
        self.text.iter().collect()
    }
    fn cut(&mut self, from: usize, to: usize) {
        self.text.drain(from..to);
        self.looks.drain(from..to);
    }
}

/// As the helper writes and reads it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    #[serde(skip_serializing_if = "String::is_empty")]
    t: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    b: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    i: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    u: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    x: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    a: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    o: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    k: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    s: Style,
    n: u8,
    c: bool,
    r: Vec<Run>,
}

/// A paragraph, and a character in it.
pub type At = (usize, usize);
type Step = (Vec<Rc<Para>>, At);

#[derive(Clone, Debug)]
pub struct Doc {
    pub paras: Vec<Rc<Para>>,
    pub caret: At,
    /// The other end of the selection.
    pub anchor: At,
    /// Only text: nothing looks different from the rest.
    pub plain: bool,
    pub preedit: Option<Preedit>,
    /// Another number after each change.
    pub version: u64,
    /// Something was not done, as a picture would have gone with it.
    pub refused: bool,
    /// How the next letter will look.
    next: Option<Look>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    typing: bool,
}
impl Default for Doc {
    fn default() -> Self {
        Doc::text("")
    }
}

impl Doc {
    fn with(paras: Vec<Para>, plain: bool) -> Doc {
        let paras = if paras.is_empty() { vec![Para::default()] } else { paras }.into_iter().map(Rc::new).collect();
        Doc { paras, caret: (0, 0), anchor: (0, 0), plain, preedit: None, version: 0, refused: false, next: None, undo: vec![], redo: vec![], typing: false }
    }
    /// Plain text of several lines.
    pub fn text(s: &str) -> Doc {
        let line = |l: &str| Para { text: l.chars().collect(), looks: vec![Look::default(); l.chars().count()], ..Default::default() };
        Doc::with(s.replace("\r\n", "\n").split('\n').map(line).collect(), true)
    }
    /// A new note begins with its title.
    pub fn note() -> Doc {
        Doc::with(vec![Para { style: Style::Title, ..Default::default() }], false)
    }
    pub fn read(lines: Vec<Line>) -> Doc {
        let para = |l: Line| {
            let mut p = Para { style: l.s, indent: l.n, done: l.c, ..Default::default() };
            for r in l.r {
                let object = r.o.map(|id| Rc::new(Object { id, kind: r.k.unwrap_or_default() }));
                let t = if object.is_some() { OBJECT.to_string() } else { r.t };
                let look = Look { bold: r.b, italic: r.i, underline: r.u, strike: r.x, link: r.a.map(Into::into), object };
                p.text.extend(t.chars());
                p.looks.resize(p.text.len(), look);
            }
            p
        };
        Doc::with(lines.into_iter().map(para).collect(), false)
    }
    pub fn lines(&self) -> Vec<Line> {
        let line = |p: &Rc<Para>| {
            let mut r: Vec<Run> = vec![];
            for (n, (c, l)) in p.text.iter().zip(&p.looks).enumerate() {
                match r.last_mut() {
                    Some(last) if l.object.is_none() && p.looks[n - 1] == *l => last.t.push(*c),
                    _ => {
                        let (o, k) = l.object.as_ref().map(|o| (o.id.clone(), o.kind.clone())).unzip();
                        r.push(Run { t: c.to_string(), b: l.bold, i: l.italic, u: l.underline, x: l.strike, a: l.link.as_deref().map(Into::into), o, k });
                    }
                }
            }
            Line { s: p.style, n: p.indent, c: p.done && p.style == Style::Check, r }
        };
        self.paras.iter().map(line).collect()
    }
    /// All of it, or what is selected, as plain text without pictures.
    pub fn words(&self) -> String {
        self.part((0, 0), self.end())
    }
    pub fn selected(&self) -> String {
        let (a, b) = self.selection();
        self.part(a, b)
    }
    fn part(&self, a: At, b: At) -> String {
        let of = |n: usize| {
            let p = &self.paras[n].text;
            let (from, to) = (if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { p.len() });
            p[from..to].iter().filter(|c| **c != OBJECT).map(|c| if *c == BREAK { '\n' } else { *c }).collect::<String>()
        };
        (a.0..=b.0).map(of).collect::<Vec<_>>().join("\n")
    }
    pub fn blank(&self) -> bool {
        self.paras.iter().all(|p| p.text.iter().all(|c| c.is_whitespace()))
    }
    pub fn end(&self) -> At {
        (self.paras.len() - 1, self.paras[self.paras.len() - 1].text.len())
    }
    pub fn selection(&self) -> (At, At) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }
    pub fn composing(&self) -> bool {
        self.preedit.is_some()
    }
    /// The paragraphs the selection touches.
    pub fn touched(&self) -> std::ops::RangeInclusive<usize> {
        let (a, b) = self.selection();
        // One of which only the beginning is reached is not meant.
        a.0..=if b.0 > a.0 && b.1 == 0 { b.0 - 1 } else { b.0 }
    }
    /// The numbers of a numbered list; 0 for everything else.
    pub fn numbers(&self) -> Vec<u32> {
        let mut at = [0u32; 256];
        let count = |p: &Rc<Para>| {
            let n = p.indent as usize;
            at[n + 1..].fill(0);
            at[n] = if p.style == Style::Number { at[n] + 1 } else { 0 };
            at[n]
        };
        self.paras.iter().map(count).collect()
    }

    // Changes.

    fn before(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push((self.paras.clone(), self.caret));
            if self.undo.len() > STEPS {
                self.undo.remove(0);
            }
        }
        self.typing = typing;
        self.redo.clear();
        self.version += 1;
        self.preedit = None;
    }
    pub fn take_back(&mut self, again: bool) {
        let (from, to) = if again { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some((paras, at)) = from.pop() else { return };
        to.push((std::mem::replace(&mut self.paras, paras), self.caret));
        (self.caret, self.anchor, self.next, self.typing, self.preedit) = (at, at, None, false, None);
        self.version += 1;
    }
    fn para(&mut self, n: usize) -> &mut Para {
        Rc::make_mut(&mut self.paras[n])
    }
    fn holds(&self, a: At, b: At) -> bool {
        (a.0..=b.0).any(|n| {
            let l = &self.paras[n].looks;
            l[if n == a.0 { a.1 } else { 0 }..if n == b.0 { b.1 } else { l.len() }].iter().any(|l| l.object.is_some())
        })
    }
    /// `false`: a picture lies there, and everything stays as it is.
    fn remove(&mut self, a: At, b: At) -> bool {
        if self.holds(a, b) {
            self.refused = true;
            return false;
        }
        if a.0 == b.0 {
            self.para(a.0).cut(a.1, b.1);
        } else {
            let last = self.paras[b.0].clone();
            let p = self.para(a.0);
            let len = p.text.len();
            if a.1 == 0 && len == 0 {
                (p.style, p.indent, p.done) = (last.style, last.indent, last.done);
            }
            p.cut(a.1, len);
            p.text.extend(&last.text[b.1..]);
            p.looks.extend_from_slice(&last.looks[b.1..]);
            self.paras.drain(a.0 + 1..=b.0);
        }
        (self.caret, self.anchor) = (a, a);
        true
    }
    fn clear_selection(&mut self) -> bool {
        let (a, b) = self.selection();
        a == b || self.remove(a, b)
    }
    /// How a letter typed now looks: like the one before it. A link goes on only in its middle.
    pub fn look(&self) -> Look {
        if self.plain {
            return Look::default();
        }
        if let Some(l) = &self.next {
            return l.clone();
        }
        let ((n, i), l) = (self.selection().0, &self.paras[self.selection().0 .0].looks);
        let after = l.get(i).and_then(|l| l.link.clone());
        let mut now = if i > 0 { l[i - 1].clone() } else { l.first().cloned().unwrap_or_default() };
        let _ = n;
        if i == 0 || now.link != after {
            now.link = None;
        }
        now.object = None;
        now
    }
    pub fn insert(&mut self, s: &str) {
        let clean: String = s.replace("\r\n", "\n").chars().filter(|c| *c == '\n' || *c == '\t' || !c.is_control() && *c != OBJECT && *c != BREAK).collect();
        let (a, b) = self.selection();
        if a != b && self.holds(a, b) {
            self.refused = true;
            return;
        }
        let look = self.look();
        let one = clean.chars().count() == 1 && !clean.starts_with(char::is_whitespace);
        self.before(one && a == b);
        self.typing = one;
        self.clear_selection();
        for (k, part) in clean.split('\n').enumerate() {
            if k > 0 {
                self.split();
            }
            let (n, i) = self.caret;
            let chars: Vec<char> = part.chars().collect();
            let p = self.para(n);
            p.looks.splice(i..i, vec![look.clone(); chars.len()]);
            p.text.splice(i..i, chars.iter().copied());
            self.caret = (n, i + chars.len());
        }
        (self.anchor, self.next) = (self.caret, None);
    }
    fn split(&mut self) {
        let (n, i) = self.caret;
        let p = self.para(n);
        let mut new = Para { style: p.style, indent: p.indent, done: false, text: p.text.split_off(i), looks: p.looks.split_off(i) };
        if p.style.heads() && new.text.is_empty() {
            new.style = Style::Body;
        }
        self.paras.insert(n + 1, Rc::new(new));
        self.caret = (n + 1, 0);
    }
    pub fn enter(&mut self) {
        let (a, b) = self.selection();
        let p = &self.paras[a.0];
        if a == b && p.text.is_empty() && p.style.lists() {
            // An empty line ends the list.
            self.before(false);
            return self.less(a.0);
        }
        if a != b && self.holds(a, b) {
            self.refused = true;
            return;
        }
        let look = self.look();
        self.before(false);
        self.clear_selection();
        self.split();
        let heads = self.paras[self.caret.0 - 1].style.heads();
        (self.anchor, self.next) = (self.caret, (!heads && look != Look::default()).then_some(look));
    }
    /// A new line in the same paragraph.
    pub fn line(&mut self) {
        let (a, b) = self.selection();
        if a == b {
            self.before(false);
            let look = self.look();
            let p = self.para(a.0);
            p.text.insert(a.1, BREAK);
            p.looks.insert(a.1, look);
            (self.caret, self.anchor) = ((a.0, a.1 + 1), (a.0, a.1 + 1));
        }
    }
    fn less(&mut self, n: usize) {
        let p = self.para(n);
        if p.indent > 0 {
            p.indent -= 1;
        } else {
            (p.style, p.done) = (Style::Body, false);
        }
    }
    pub fn delete(&mut self, m: Move) {
        let (a, b) = self.selection();
        let (a, b) = if a != b { (a, b) } else { (self.to(m).min(self.caret), self.to(m).max(self.caret)) };
        let p = &self.paras[self.caret.0];
        if self.caret == self.anchor && self.caret.1 == 0 && matches!(m, Move::Left | Move::WordLeft) && (p.style.lists() || p.indent > 0) {
            // At its beginning it stops being part of a list first.
            self.before(false);
            let n = self.caret.0;
            return if self.paras[n].style.lists() { self.para(n).style = Style::Body } else { self.less(n) };
        }
        if a == b {
            return;
        }
        if self.holds(a, b) {
            self.refused = true;
            return;
        }
        self.before(false);
        self.remove(a, b);
        self.next = None;
    }
    pub fn toggle(&mut self, t: Trait) {
        if self.plain {
            return;
        }
        let (a, b) = self.selection();
        if a == b {
            let mut l = self.look();
            l.set(t, !l.has(t));
            self.next = Some(l);
            return;
        }
        let on = !self.has(t);
        self.each(|l| l.set(t, on));
    }
    /// Does all that is selected look so, or the next letter?
    pub fn has(&self, t: Trait) -> bool {
        let (a, b) = self.selection();
        if a == b {
            return self.look().has(t);
        }
        self.looks(a, b).all(|l| l.has(t))
    }
    fn looks(&self, a: At, b: At) -> impl Iterator<Item = &Look> {
        (a.0..=b.0).flat_map(move |n| {
            let l = &self.paras[n].looks;
            l[if n == a.0 { a.1 } else { 0 }..if n == b.0 { b.1 } else { l.len() }].iter().filter(|l| l.object.is_none())
        })
    }
    fn each(&mut self, f: impl Fn(&mut Look)) {
        let (a, b) = self.selection();
        self.before(false);
        for n in a.0..=b.0 {
            let p = self.para(n);
            let (from, to) = (if n == a.0 { a.1 } else { 0 }, if n == b.0 { b.1 } else { p.looks.len() });
            p.looks[from..to].iter_mut().filter(|l| l.object.is_none()).for_each(&f);
        }
    }
    /// The link at the caret or where the selection begins.
    pub fn link(&self) -> Option<Rc<str>> {
        let (n, i) = self.selection().0;
        self.paras[n].looks.get(i).or(self.paras[n].looks.last()).and_then(|l| l.link.clone())
    }
    /// What is selected leads there, or nowhere any more.
    pub fn lead(&mut self, to: Option<&str>) {
        let to: Option<Rc<str>> = to.map(Into::into);
        self.each(|l| l.link = to.clone());
    }
    pub fn style(&mut self, s: Style) {
        self.before(false);
        let all = self.touched();
        let same = s != Style::Body && all.clone().all(|n| self.paras[n].style == s);
        for n in all {
            let p = self.para(n);
            (p.style, p.done) = (if same { Style::Body } else { s }, false);
        }
    }
    pub fn indent(&mut self, more: bool) {
        self.before(false);
        for n in self.touched() {
            let p = self.para(n);
            p.indent = if more { (p.indent + 1).min(p.indent.max(8)) } else { p.indent.saturating_sub(1) };
        }
    }
    pub fn check(&mut self, n: usize) {
        if self.paras.get(n).is_some_and(|p| p.style == Style::Check) {
            self.before(false);
            let p = self.para(n);
            p.done = !p.done;
        }
    }

    // The caret.

    fn to(&self, m: Move) -> At {
        let (n, mut i) = self.caret;
        let c = &self.paras[n].text;
        match m {
            Move::Left | Move::WordLeft if i == 0 => return n.checked_sub(1).map_or((0, 0), |n| (n, self.paras[n].text.len())),
            Move::Right | Move::WordRight if i == c.len() => return if n + 1 < self.paras.len() { (n + 1, 0) } else { (n, i) },
            Move::Left => i = (0..i).rev().find(|i| !joined(c, *i)).unwrap_or(0),
            Move::Right => i = (i + 1..c.len()).find(|i| !joined(c, *i)).unwrap_or(c.len()),
            Move::Start => return (0, 0),
            Move::End => return self.end(),
            Move::WordLeft => {
                while i > 0 && c[i - 1].is_whitespace() {
                    i -= 1;
                }
                while i > 0 && !c[i - 1].is_whitespace() {
                    i -= 1;
                }
            }
            Move::WordRight => {
                while i < c.len() && !c[i].is_whitespace() {
                    i += 1;
                }
                while i < c.len() && c[i].is_whitespace() {
                    i += 1;
                }
            }
        }
        (n, i)
    }
    pub fn go(&mut self, m: Move, select: bool) {
        let (a, b) = self.selection();
        let to = match m {
            Move::Left if !select && a != b => a,
            Move::Right if !select && a != b => b,
            _ => self.to(m),
        };
        self.place(to, select);
    }
    pub fn place(&mut self, at: At, select: bool) {
        let n = at.0.min(self.paras.len() - 1);
        self.caret = (n, at.1.min(self.paras[n].text.len()));
        if !select {
            self.anchor = self.caret;
        }
        (self.preedit, self.next, self.typing) = (None, None, false);
    }
    pub fn select_all(&mut self) {
        (self.anchor, self.caret, self.next) = ((0, 0), self.end(), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn doc(json: &str) -> Doc {
        Doc::read(serde_json::from_str(json).unwrap())
    }
    const NOTE: &str = r#"[{"s":"title","n":0,"c":false,"r":[{"t":"List"}]},{"s":"check","n":0,"c":true,"r":[{"t":"milk "},{"t":"now","b":true}]},
        {"s":"body","n":0,"c":false,"r":[{"t":"see "},{"t":"￼","o":"P1","k":"public.png"},{"t":"this","a":"https://a.b"}]},{"s":"body","n":0,"c":false,"r":[]}]"#;

    #[test]
    fn a_note_comes_back_as_it_was() {
        let d = doc(NOTE);
        let back: Vec<Line> = serde_json::from_str(&serde_json::to_string(&d.lines()).unwrap()).unwrap();
        assert_eq!(back, serde_json::from_str::<Vec<Line>>(NOTE).unwrap());
        assert_eq!(d.words(), "List\nmilk now\nsee this\n");
    }
    #[test]
    fn pictures_stay() {
        let mut d = doc(NOTE);
        d.place((2, 5), false);
        d.delete(Move::Left);
        assert!(d.refused && d.paras[2].text.len() == 9);
        d.select_all();
        d.insert("x");
        d.enter();
        assert_eq!((d.version, d.paras.len()), (0, 4), "nothing has happened");
        d.place((2, 5), false);
        d.insert("\u{fffc}!");
        assert_eq!(d.paras[2].text[5], '!');
        assert_eq!(d.paras[2].looks.iter().filter(|l| l.object.is_some()).count(), 1, "what is typed next to one is no picture");
    }
    #[test]
    fn lists_go_on_and_end() {
        let mut d = doc(NOTE);
        d.place((1, 8), false);
        d.enter();
        assert_eq!((d.paras[2].style, d.paras[2].done, d.caret), (Style::Check, false, (2, 0)), "the next one is open");
        d.insert("a");
        assert!(d.paras[2].looks[0].bold, "the look goes on");
        d.delete(Move::Left);
        d.enter();
        assert_eq!((d.paras[2].style, d.paras.len()), (Style::Body, 5));
        d.place((0, 4), false);
        d.enter();
        assert_eq!(d.paras[1].style, Style::Body, "after the title");
        d.style(Style::Number);
        d.enter();
        assert_eq!(d.paras[1].style, Style::Body);
        d.style(Style::Number);
        d.insert("a\nb\nc");
        assert_eq!(d.numbers()[..5], [0, 1, 2, 3, 0]);
        d.indent(true);
        assert_eq!(d.numbers()[..5], [0, 1, 2, 1, 0]);
        d.place((3, 0), false);
        d.delete(Move::Left);
        assert_eq!((d.paras[3].style, d.paras[3].indent), (Style::Body, 1));
        d.delete(Move::Left);
        d.delete(Move::Left);
        assert_eq!((d.caret, d.words().starts_with("List\na\nbc")), ((2, 1), true));
    }
    #[test]
    fn everything_can_be_taken_back() {
        let mut d = doc(NOTE);
        let first = d.lines();
        d.place((0, 4), false);
        "ing".chars().for_each(|c| d.insert(&c.to_string()));
        d.anchor = (0, 0);
        d.toggle(Trait::Italic);
        assert!(d.has(Trait::Italic));
        d.lead(Some("https://x.y"));
        assert_eq!(d.link().as_deref(), Some("https://x.y"));
        d.take_back(false);
        d.take_back(false);
        assert_eq!(d.paras[0].words(), "Listing");
        d.take_back(false);
        assert_eq!(d.lines(), first, "what was typed goes at once");
        (0..3).for_each(|_| d.take_back(true));
        assert_eq!(d.link().as_deref(), Some("https://x.y"));
        d.take_back(true);
        assert_eq!(d.undo.len(), 3);
    }
    #[test]
    fn any_order_of_changes_keeps_it_whole() {
        let mut seed = 7u64;
        let mut roll = |n: u64| {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 33) % n
        };
        for _ in 0..300 {
            let mut d = doc(NOTE);
            for _ in 0..60 {
                let moves = [Move::Left, Move::Right, Move::WordLeft, Move::WordRight, Move::Start, Move::End];
                match roll(11) {
                    0 | 1 => d.insert(["a", "👨‍👩‍👧", "two\nlines", " "][roll(4) as usize]),
                    2 => d.enter(),
                    3 => d.delete(moves[roll(4) as usize]),
                    4 | 5 => d.go(moves[roll(6) as usize], roll(2) == 0),
                    6 => d.toggle([Trait::Bold, Trait::Strike][roll(2) as usize]),
                    7 => d.style(Style::ALL[roll(9) as usize]),
                    8 => d.take_back(roll(2) == 0),
                    9 => d.indent(roll(2) == 0),
                    _ => d.line(),
                }
                assert!(d.paras.iter().all(|p| p.text.len() == p.looks.len()) && !d.paras.is_empty());
                for (n, i) in [d.caret, d.anchor] {
                    assert!(i <= d.paras[n].text.len());
                }
                assert_eq!(d.paras.iter().flat_map(|p| &p.looks).filter(|l| l.object.is_some()).count(), 1);
                assert_eq!(Doc::read(d.lines()).lines(), d.lines());
            }
        }
    }
}
