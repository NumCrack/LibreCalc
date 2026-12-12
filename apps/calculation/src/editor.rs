// SPDX-License-Identifier: GPL-3.0-only

use alloc::{string::String, vec, vec::Vec};
use core::iter::Peekable;
use graphite_ui::{Command, Font, Shape, text_size};
use n0120_hardware::Rect;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Fraction,
    Power,
    Sqrt,
    Root,
    Abs,
    Paren(bool),
}

#[derive(Clone)]
pub enum Item {
    Char(char),
    Node(Kind, Vec<Row>),
}

pub type Row = Vec<Item>;

#[derive(Default)]
pub struct Editor {
    pub root: Row,
    path: Vec<(usize, usize)>,
    pos: usize,
}

fn at<'a>(mut row: &'a mut Row, path: &[(usize, usize)]) -> &'a mut Row {
    for &(item, slot) in path {
        let Item::Node(_, boxes) = &mut row[item] else {
            unreachable!()
        };
        row = &mut boxes[slot];
    }
    row
}

/// Where the operand that ends `row[..pos]` starts: it stops at operators and commas.
fn operand_start(row: &[Item], pos: usize) -> usize {
    row[..pos]
        .iter()
        .rposition(|item| matches!(item, Item::Char(c) if "+-*×·=,;:<>[".contains(*c)))
        .map_or(0, |index| index + 1)
}

impl Editor {
    pub fn from(text: &str) -> Self {
        let root = parse(text);
        Self { pos: root.len(), root, path: Vec::new() }
    }

    pub fn text(&self) -> String {
        let mut out = String::new();
        write(&self.root, &mut out);
        out
    }

    pub fn before(&mut self) -> Option<char> {
        let pos = self.pos.checked_sub(1)?;
        match at(&mut self.root, &self.path)[pos] {
            Item::Char(c) => Some(c),
            Item::Node(..) => None,
        }
    }

    fn kind(&mut self, depth: usize) -> Kind {
        let (item, _) = self.path[depth];
        match at(&mut self.root, &self.path[..depth])[item] {
            Item::Node(kind, _) => kind,
            Item::Char(_) => unreachable!(),
        }
    }

    fn enter(&mut self, item: usize, slot: usize, end: bool) {
        self.path.push((item, slot));
        self.pos = if end { at(&mut self.root, &self.path).len() } else { 0 };
    }

    /// Inserts an empty `kind` and puts the cursor in its box `slot`.
    pub fn node(&mut self, kind: Kind, slot: usize) {
        let boxes = if matches!(kind, Kind::Fraction | Kind::Root) { 2 } else { 1 };
        let pos = self.pos;
        at(&mut self.root, &self.path).insert(pos, Item::Node(kind, vec![Row::new(); boxes]));
        self.enter(pos, slot, false);
    }

    /// Types `text` at the cursor, unless the expression would get longer than 160 characters.
    pub fn type_str(&mut self, text: &str) {
        if self.text().len() + text.len() > 160 {
            return;
        }
        for c in text.chars() {
            let pos = self.pos;
            let row = at(&mut self.root, &self.path);
            match c {
                '/' => {
                    // The operand before the cursor becomes the numerator.
                    let start = operand_start(row, pos);
                    let numerator: Row = row.drain(start..pos).collect();
                    let slot = usize::from(!numerator.is_empty());
                    row.insert(start, Item::Node(Kind::Fraction, vec![numerator, Row::new()]));
                    self.enter(start, slot, false);
                }
                '^' => self.node(Kind::Power, 0),
                '√' => self.node(Kind::Sqrt, 0),
                '|' => self.node(Kind::Abs, 0),
                '(' => self.node(Kind::Paren(false), 0),
                ')' => {
                    let Some(depth) = (0..self.path.len()).rev().find(|&depth| matches!(self.kind(depth), Kind::Paren(_)))
                    else {
                        continue;
                    };
                    let (item, _) = self.path[depth];
                    self.path.truncate(depth);
                    if let Item::Node(kind, _) = &mut at(&mut self.root, &self.path)[item] {
                        *kind = Kind::Paren(true);
                    }
                    self.pos = item + 1;
                }
                c => {
                    row.insert(pos, Item::Char(c));
                    self.pos += 1;
                }
            }
        }
    }

    pub fn paste(&mut self, text: &str) {
        if self.text().len() + text.len() > 160 {
            return;
        }
        let items = parse(text);
        let (pos, count) = (self.pos, items.len());
        at(&mut self.root, &self.path).splice(pos..pos, items);
        self.pos += count;
    }

    pub fn horizontal(&mut self, right: bool) {
        let pos = if right { self.pos } else { self.pos.wrapping_sub(1) };
        match at(&mut self.root, &self.path).get(pos) {
            Some(Item::Node(_, boxes)) => {
                let slot = if right { 0 } else { boxes.len() - 1 };
                self.enter(pos, slot, !right);
            }
            Some(Item::Char(_)) => self.pos = pos + usize::from(right),
            None => {
                let Some((item, slot)) = self.path.pop() else {
                    return;
                };
                let Item::Node(_, boxes) = &at(&mut self.root, &self.path)[item] else {
                    unreachable!()
                };
                let next = slot.wrapping_add_signed(if right { 1 } else { -1 });
                if next < boxes.len() {
                    self.enter(item, next, !right);
                } else {
                    self.pos = item + usize::from(right);
                }
            }
        }
    }

    pub fn home(&mut self, end: bool) {
        self.path.clear();
        self.pos = if end { self.root.len() } else { 0 };
    }

    /// Up or down inside the expression; false when there is nowhere to go.
    pub fn vertical(&mut self, up: bool) -> bool {
        for depth in (0..self.path.len()).rev() {
            let (item, slot) = self.path[depth];
            let to = match (self.kind(depth), slot, up) {
                (Kind::Fraction | Kind::Root, 1, true) => 0,
                (Kind::Fraction | Kind::Root, 0, false) => 1,
                (Kind::Power, 0, false) => {
                    self.path.truncate(depth);
                    self.pos = item + 1;
                    return true;
                }
                _ => continue,
            };
            let end = self.pos > 0;
            self.path.truncate(depth);
            self.enter(item, to, end);
            return true;
        }
        // Up from beside an exponent goes into it.
        let pos = self.pos;
        let row = at(&mut self.root, &self.path);
        let power = [pos, pos.wrapping_sub(1)]
            .into_iter()
            .find(|&index| matches!(row.get(index), Some(Item::Node(Kind::Power, _))));
        match power {
            Some(index) if up => {
                self.enter(index, 0, index < pos);
                true
            }
            _ => false,
        }
    }

    pub fn backspace(&mut self) {
        let pos = self.pos;
        let row = at(&mut self.root, &self.path);
        if pos > 0 {
            // Goes into a structure that holds something, removes anything else.
            if matches!(&row[pos - 1], Item::Node(_, boxes) if boxes.iter().any(|b| !b.is_empty())) {
                self.horizontal(false);
            } else {
                row.remove(pos - 1);
                self.pos -= 1;
            }
            return;
        }
        // At the start of a box: the structure goes, its content stays.
        let Some((item, slot)) = self.path.pop() else {
            return;
        };
        let row = at(&mut self.root, &self.path);
        let Item::Node(_, boxes) = row.remove(item) else {
            unreachable!()
        };
        self.pos = item + boxes[..slot].iter().map(Vec::len).sum::<usize>();
        row.splice(item..item, boxes.into_iter().flatten());
    }

    pub fn draw(&self, style: &Style) -> Drawing {
        draw(&self.root, Some((&self.path, self.pos)), style)
    }
}

fn write(row: &[Item], out: &mut String) {
    for (index, item) in row.iter().enumerate() {
        let (kind, boxes) = match item {
            Item::Char(c) => {
                out.push(*c);
                continue;
            }
            Item::Node(kind, boxes) => (*kind, boxes),
        };
        let wrap = kind == Kind::Fraction
            && matches!(row.get(index + 1), Some(Item::Node(Kind::Power, _) | Item::Char('!')));
        let (open, between) = match kind {
            Kind::Fraction => ("(", ")/("),
            Kind::Power => ("^(", ""),
            Kind::Sqrt => ("√(", ""),
            Kind::Root => ("root(", ","),
            Kind::Abs => ("abs(", ""),
            Kind::Paren(_) => ("(", ""),
        };
        out.push_str(if wrap { "((" } else { open });
        for (slot, row) in boxes.iter().enumerate() {
            if slot > 0 {
                out.push_str(between);
            }
            write(row, out);
        }
        out.push_str(if wrap { "))" } else { ")" });
    }
}

/// Reads the math library's and Eigenmath's text (`1/2·√3`, `x^(2)`, `root(3,x)`...) into a row.
pub fn parse(text: &str) -> Row {
    fn group(chars: &mut impl Iterator<Item = char>) -> Row {
        let mut items = core::iter::from_fn(|| match chars.find(|&c| c != ' ')? {
            '(' => Some(Item::Node(Kind::Paren(true), vec![group(chars)])),
            ')' => None,
            c => Some(Item::Char(c)),
        })
        // An incomplete operand must not resume reading past this group's closing parenthesis.
        .fuse()
        .peekable();
        let mut out = Row::new();
        while let Some(item) = items.next() {
            match item {
                Item::Char('/') => {
                    let start = operand_start(&out, out.len());
                    let mut numerator = out.split_off(start);
                    if let [Item::Node(Kind::Paren(_), boxes)] = numerator.as_mut_slice() {
                        numerator = core::mem::take(&mut boxes[0]);
                    }
                    out.push(Item::Node(Kind::Fraction, vec![numerator, atom(&mut items)]));
                }
                Item::Char('^') => out.push(Item::Node(Kind::Power, vec![atom(&mut items)])),
                Item::Char('√') => out.push(Item::Node(Kind::Sqrt, vec![atom(&mut items)])),
                Item::Node(Kind::Paren(_), mut boxes) => {
                    let name = ["sqrt", "abs", "root"].into_iter().find(|name| {
                        let start = out.len().wrapping_sub(name.len());
                        out.get(start..).is_some_and(|end| {
                            end.iter().zip(name.chars()).all(|(item, c)| matches!(item, Item::Char(d) if *d == c))
                        }) && !matches!(out.get(start.wrapping_sub(1)), Some(Item::Char(c)) if c.is_alphabetic())
                    });
                    let Some(name) = name else {
                        out.push(Item::Node(Kind::Paren(true), boxes));
                        continue;
                    };
                    out.truncate(out.len() - name.len());
                    out.push(match name {
                        "sqrt" => Item::Node(Kind::Sqrt, boxes),
                        "abs" => Item::Node(Kind::Abs, boxes),
                        _ => {
                            let mut index = boxes.remove(0);
                            let comma = index.iter().position(|item| matches!(item, Item::Char(',')));
                            let radicand = comma.map_or(Row::new(), |comma| {
                                let radicand = index.split_off(comma + 1);
                                index.pop();
                                radicand
                            });
                            Item::Node(Kind::Root, vec![index, radicand])
                        }
                    });
                }
                item => out.push(item),
            }
        }
        out
    }
    group(&mut text.chars())
}

/// The operand after `/`, `^` or `√`: `-`, then a number, a name with its arguments, a box or
/// `(...)`, with its exponents and `!`.
fn atom(items: &mut Peekable<impl Iterator<Item = Item>>) -> Row {
    let mut out = Row::new();
    if matches!(items.peek(), Some(Item::Char('-'))) {
        out.extend(items.next());
    }
    match items.next() {
        Some(Item::Node(Kind::Paren(_), mut boxes)) if out.is_empty() => out = boxes.remove(0),
        Some(Item::Char('√')) => out.push(Item::Node(Kind::Sqrt, vec![atom(items)])),
        Some(Item::Char(c)) if c.is_alphanumeric() || c == '.' => {
            let digits = c.is_ascii_digit() || c == '.';
            out.push(Item::Char(c));
            while let Some(Item::Char(c)) = items.peek() {
                let more = if digits { c.is_ascii_digit() || *c == '.' } else { c.is_alphanumeric() };
                if !more {
                    break;
                }
                out.extend(items.next());
            }
            if !digits && matches!(items.peek(), Some(Item::Node(Kind::Paren(_), _))) {
                out.extend(items.next());
            }
        }
        item => out.extend(item),
    }
    loop {
        match items.peek() {
            Some(Item::Char('^')) => {
                items.next();
                out.push(Item::Node(Kind::Power, vec![atom(items)]));
            }
            Some(Item::Char('!')) => out.extend(items.next()),
            _ => return out,
        }
    }
}

pub struct Style {
    pub text: u16,
    pub faint: u16,
    pub accent: u16,
    /// `*` is × in the input and `·`, or nothing as in `2x`, in results.
    pub input: bool,
}

/// Shapes from the top left corner, the space they take, and the cursor's x.
pub struct Drawing {
    pub width: i16,
    pub height: i16,
    pub shapes: Vec<Command>,
    pub caret: i16,
}

pub fn draw(row: &Row, cursor: Option<(&[(usize, usize)], usize)>, style: &Style) -> Drawing {
    let laid = lay(row, Font::Body, cursor, style, false);
    let (width, height, caret) = (laid.width + 1, laid.above + laid.below, laid.caret.unwrap_or(0));
    Drawing { width, height, shapes: moved(laid.shapes, 0, laid.above).collect(), caret }
}

/// `shapes` moved by `x`, `y`.
pub fn moved(shapes: Vec<Command>, x: i16, y: i16) -> impl Iterator<Item = Command> {
    shapes.into_iter().map(move |mut shape| {
        (shape.rect.x, shape.rect.y) = (shape.rect.x + x, shape.rect.y + y);
        shape
    })
}

/// Shapes from the left end of the math axis (fraction bars sit on it).
#[derive(Default)]
struct Laid {
    width: i16,
    above: i16,
    below: i16,
    shapes: Vec<Command>,
    caret: Option<i16>,
}

impl Laid {
    fn put(&mut self, part: Laid, x: i16, y: i16) {
        self.caret = self.caret.or(part.caret.map(|caret| caret + x));
        self.above = self.above.max(part.above - y);
        self.below = self.below.max(part.below + y);
        self.shapes.extend(moved(part.shapes, x, y));
    }

    fn push(&mut self, rect: Rect, color: u16, shape: Shape) {
        self.shapes.push(Command { rect, clip: rect, color, shape });
    }

    fn fill(&mut self, x: i16, y: i16, width: i16, height: i16, color: u16) {
        self.push(Rect { x, y, width, height }, color, Shape::Fill { radius: 0, alpha: 255 });
    }

    /// A one pixel line, as a staircase.
    fn line(&mut self, (x0, y0): (i16, i16), (x1, y1): (i16, i16), color: u16) {
        let (x0, y0, x1, y1) = (i32::from(x0), i32::from(y0), i32::from(x1), i32::from(y1));
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for step in 0..=steps {
            self.fill((x0 + (x1 - x0) * step / steps) as i16, (y0 + (y1 - y0) * step / steps) as i16, 1, 1, color);
        }
    }

    fn text(&mut self, c: char, x: i16, font: Font, color: u16) -> i16 {
        let size = text_size(c.encode_utf8(&mut [0; 4]), font);
        self.push(Rect { x, y: -size.height / 2, ..size }, color, Shape::Text(c.into(), font));
        size.width
    }
}

fn lay(row: &[Item], font: Font, cursor: Option<(&[(usize, usize)], usize)>, style: &Style, boxed: bool) -> Laid {
    let line = text_size("", font).height;
    let mut laid = Laid { above: line / 2, below: line - line / 2, ..Laid::default() };
    let here = cursor.and_then(|(path, pos)| path.is_empty().then_some(pos));
    let mut beside = line / 2;
    for (index, item) in row.iter().enumerate() {
        if here == Some(index) {
            laid.caret = Some(laid.width);
        }
        let inner = cursor.and_then(|(path, pos)| match path {
            [(item, slot), rest @ ..] if *item == index => Some((*slot, (rest, pos))),
            _ => None,
        });
        let inside = |slot: usize| inner.filter(|inner| inner.0 == slot).map(|inner| inner.1);
        let mut part = Laid::default();
        let mut y = 0;
        match item {
            Item::Char(c) => {
                let (previous, next) = (index.checked_sub(1).and_then(|i| row.get(i)), row.get(index + 1));
                let shown = match c {
                    '-' => '−',
                    '*' if style.input => '×',
                    '*' => match (previous, next) {
                        (Some(Item::Char(a)), Some(Item::Char(b))) if a.is_ascii_digit() && b.is_ascii_digit() => '×',
                        (Some(Item::Char(a)), Some(Item::Char(b))) if a.is_ascii_digit() && b.is_alphabetic() => '\0',
                        (Some(Item::Char(a)), Some(Item::Node(kind, _))) if a.is_ascii_digit() && *kind != Kind::Fraction => '\0',
                        _ => '·',
                    },
                    c => *c,
                };
                // Room around operators, but not after a sign at the start.
                let pad = i16::from(index > 0 && "+−×·=<>≈≤≥≠".contains(shown)) * 3;
                (part.above, part.below) = (line / 2, line - line / 2);
                if shown != '\0' {
                    part.width = part.text(shown, pad, font, style.text) + 2 * pad;
                }
                if shown == ',' {
                    part.width += 3;
                }
            }
            Item::Node(kind, boxes) => {
                // Exponents and root indices are small.
                let small = |slot| match kind {
                    Kind::Power | Kind::Root if slot == 0 => Font::Small,
                    _ => font,
                };
                let mut boxes = (0..boxes.len())
                    .map(|slot| lay(&boxes[slot], small(slot), inside(slot), style, true))
                    .rev();
                let content = boxes.next().unwrap();
                let (top, bottom) = (-content.above, content.below);
                match kind {
                    Kind::Fraction => {
                        let numerator = boxes.next().unwrap();
                        let width = numerator.width.max(content.width) + 4;
                        part.fill(1, 0, width - 2, 1, style.text);
                        let (x, y) = ((width - numerator.width) / 2, -2 - numerator.below);
                        part.put(numerator, x, y);
                        let (x, y) = ((width - content.width) / 2, 3 + content.above);
                        part.put(content, x, y);
                        part.width = width;
                    }
                    Kind::Power => {
                        // Its bottom is halfway up what it is beside.
                        y = line / 2 - beside - content.below;
                        part.width = content.width + 1;
                        part.put(content, 1, 0);
                    }
                    Kind::Sqrt | Kind::Root => {
                        let degree = boxes.next();
                        let x = degree.as_ref().map_or(0, |degree| (degree.width - 3).max(0));
                        let (top, bottom) = (top - 3, bottom + 1);
                        part.line((x + 1, bottom - 4), (x + 3, bottom), style.text);
                        part.line((x + 3, bottom), (x + 7, top), style.text);
                        part.fill(x + 7, top, content.width + 2, 1, style.text);
                        if let Some(degree) = degree {
                            let y = bottom - 6 - degree.below;
                            part.put(degree, 0, y);
                        }
                        part.width = x + 9 + content.width;
                        part.put(content, x + 8, 0);
                        (part.above, part.below) = (part.above.max(-top), part.below.max(bottom + 1));
                    }
                    Kind::Abs => {
                        part.fill(1, top, 1, bottom - top, style.text);
                        part.fill(content.width + 4, top, 1, bottom - top, style.text);
                        part.width = content.width + 6;
                        part.put(content, 3, 0);
                    }
                    Kind::Paren(closed) => {
                        let close = if *closed { style.text } else { style.faint };
                        let x = if bottom - top <= line + 2 {
                            let x = part.text('(', 0, font, style.text);
                            part.text(')', x + content.width, font, close);
                            x
                        } else {
                            let right = content.width + 7;
                            part.line((3, top), (1, top + 3), style.text);
                            part.fill(1, top + 3, 1, bottom - top - 6, style.text);
                            part.line((1, bottom - 3), (3, bottom), style.text);
                            part.line((right - 3, top), (right - 1, top + 3), close);
                            part.fill(right - 1, top + 3, 1, bottom - top - 6, close);
                            part.line((right - 1, bottom - 3), (right - 3, bottom), close);
                            4
                        };
                        part.width = content.width + 2 * x;
                        part.put(content, x, 0);
                    }
                }
            }
        }
        if !matches!(item, Item::Node(Kind::Power, _)) {
            beside = part.above;
        }
        let x = laid.width;
        laid.width += part.width;
        laid.put(part, x, y);
    }
    if here == Some(row.len()) {
        laid.caret = Some(laid.width);
    }
    if row.is_empty() && boxed {
        let rect = Rect { x: 1, y: -(line - 6) / 2, width: 7, height: line - 6 };
        laid.push(rect, style.faint, Shape::Outline { radius: 1, alpha: 255 });
        laid.width = 9;
    }
    if let (Some(_), Some(x)) = (here, laid.caret) {
        laid.fill(x, -line / 2, 1, line, style.accent);
    }
    laid
}
