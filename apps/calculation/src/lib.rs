// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod editor;

use alloc::boxed::Box;
use alloc::string::{String as AllocString, ToString};
use alloc::vec::Vec as AllocVec;
use core::fmt::Write;
use editor::{Editor, Item, Style};
use alloc::vec;
use graphite_ui::{Command, Icon, Shape, Ui, color::*};
use heapless::String;
use librecalc_abi::{Key, Rect, setting};

mod strings;
use librecalc_math::{
    self as math, AngleMode, ComplexFormat, EvalSettings, MathContext, MathErr, Scalar,
};

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::Calculator, AMBER_600),
    EXAM
);

const MAX_EXPR: usize = 160;
const MAX_HISTORY: usize = 12;

struct CalcEntry {
    expr: AllocString,
    simplified_expr: AllocString,
    exact: AllocString,
    approx: AllocString,
    is_error: bool,
    scalar: Scalar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Modal {
    None,
    ToolboxCategory,
    ToolboxItems(usize),
    Variables,
    Inspect(usize),
}

struct CalculatorApp {
    input: Editor,
    history: AllocVec<CalcEntry>,
    selected_row: Option<usize>,
    /// Flips with each new entry, which then rises into place.
    added: bool,
    settings: EvalSettings,
    modal: Modal,
    _arena: Box<math::Arena>,
    math_ctx: MathContext,
}

/// The text each toolbox item inserts, and how many characters the cursor goes back by after
/// it. Their labels are in `strings.rs`, in the same order.
const TOOLBOX_SNIPPETS: [&[(&str, usize)]; 6] = [
    &[
        ("deriv(,x)", 3),
        ("deriv(,x,)", 4),
        ("int(,x,,)", 5),
        ("sum(,n,,)", 5),
        ("prod(,n,,)", 5),
        ("derivn(,x,)", 4),
        ("tangent(,x,)", 4),
    ],
    &[
        ("abs()", 1),
        ("arg()", 1),
        ("Re()", 1),
        ("Im()", 1),
        ("conj()", 1),
        ("polar()", 1),
        ("rect()", 1),
    ],
    &[
        ("gcd(,)", 2),
        ("lcm(,)", 2),
        ("comb(,)", 2),
        ("perm(,)", 2),
        ("!", 0),
        ("floor()", 1),
        ("ceil()", 1),
    ],
    &[
        ("logb(,)", 2),
        ("root(,)", 2),
        ("sinh()", 1),
        ("cosh()", 1),
        ("tanh()", 1),
        ("abs()", 1),
    ],
    &[
        ("simplify()", 1),
        ("expand()", 1),
        ("factor()", 1),
        ("solve(,x)", 3),
        ("int(,x)", 3),
        ("taylor(,x,)", 4),
        ("solve(,,x,y)", 6),
        ("rationalize()", 1),
        ("numerator()", 1),
        ("denominator()", 1),
    ],
    &[
        ("[[,],[,]]", 7),
        ("[[,,],[,,],[,,]]", 14),
        ("[,,]", 3),
        ("det()", 1),
        ("inv()", 1),
        ("transpose()", 1),
        ("dot(,)", 2),
        ("cross(,)", 2),
        ("trace()", 1),
        ("adj()", 1),
    ],
];

fn load_system_settings() -> EvalSettings {
    let angle = match librecalc_abi::setting(setting::ANGLE_UNIT).unwrap_or(0) {
        1 => AngleMode::Deg,
        2 => AngleMode::Grad,
        _ => AngleMode::Rad,
    };
    let complex = match librecalc_abi::setting(setting::COMPLEX_FORMAT).unwrap_or(0) {
        2 => ComplexFormat::Polar,
        _ => ComplexFormat::Cartesian,
    };
    let raw_prec = librecalc_abi::setting(setting::PRECISION).unwrap_or(10);
    let precision = if (1..=14).contains(&raw_prec) {
        raw_prec as u8
    } else {
        10
    };
    EvalSettings {
        angle,
        complex,
        precision,
    }
}

impl CalculatorApp {
    fn new() -> Self {
        let mut arena = Box::new(math::Arena::new());
        let arena_ptr: *mut math::Arena = &mut *arena;
        let mut app = Self {
            input: Editor::default(),
            history: AllocVec::new(),
            selected_row: None,
            added: false,
            settings: load_system_settings(),
            modal: Modal::None,
            _arena: arena,
            math_ctx: MathContext {
                arena_ptr,
                vars: [Scalar::Rational(0, 1); 26],
                ans: Scalar::Rational(0, 1),
                cas_hook: None,
            },
        };
        math::register_cas_backend(&mut app.math_ctx, librecalc_eigenmath::eval);
        app
    }

    fn insert(&mut self, text: &str) {
        self.selected_row = None;
        if self.input.text().len() + text.len() <= MAX_EXPR {
            self.input.type_str(text);
        }
    }

    fn execute(&mut self) {
        if let Some(idx) = self.selected_row {
            if let Some(item) = self.history.get(idx) {
                self.input = Editor::from(&item.expr);
                self.selected_row = None;
            }
            return;
        }

        let text = self.input.text();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }

        let expr_display = trimmed.to_string();

        let (eval_str, assign_var) = if let Some((lhs, rhs)) = trimmed.split_once("->") {
            let v = rhs.trim();
            if v.len() == 1 && v.as_bytes()[0].is_ascii_uppercase() {
                (lhs.trim(), Some(v))
            } else {
                (trimmed, None)
            }
        } else {
            (trimmed, None)
        };

        let mut simp_str = AllocString::new();
        let mut exact_str = AllocString::new();
        let mut approx_str = AllocString::new();
        let mut is_error = false;
        let mut final_scalar = Scalar::Undefined;

        // Eigenmath gives the exact result. The native evaluator gives the decimal value, and the
        // result of what Eigenmath can't do (gcd, round...).
        let cas_only = ["expand(", "factor(", "solve(", "simplify(", "taylor("]
            .iter()
            .any(|command| eval_str.starts_with(command));
        let mut native_ok = false;
        if !cas_only {
            math::reset_arena(&mut self.math_ctx);
            match math::parse(&mut self.math_ctx, eval_str) {
                Ok(ast) => {
                    let simp = math::simplify(&mut self.math_ctx, ast).unwrap_or(ast);
                    let mut fmt_buf = [0u8; 96];
                    let flen = math::format_expr(&self.math_ctx, simp, &mut fmt_buf);
                    if let Ok(s) = core::str::from_utf8(&fmt_buf[..flen]) {
                        simp_str.push_str(s);
                    }

                    match math::eval_exact(&self.math_ctx, simp, &self.settings) {
                        Ok(sc) => {
                            native_ok = true;
                            final_scalar = sc;
                            math::set_ans(&mut self.math_ctx, sc);
                            if let Some(vname) = assign_var {
                                let _ = math::set_var(&mut self.math_ctx, vname, sc);
                            }

                            let mut b1 = [0u8; 64];
                            let n1 = math::format_scalar(&sc, &self.settings, true, &mut b1);
                            exact_str.push_str(core::str::from_utf8(&b1[..n1]).unwrap_or("?"));

                            if let Ok(ap_sc) = math::eval_approx(&self.math_ctx, simp, &self.settings) {
                                let mut b2 = [0u8; 48];
                                let n2 = math::format_scalar(&ap_sc, &self.settings, false, &mut b2);
                                approx_str.push_str(core::str::from_utf8(&b2[..n2]).unwrap_or(""));
                            }
                        }
                        Err(MathErr::UndefinedSymbol) if !simp_str.is_empty() => {
                            exact_str.push_str(&simp_str);
                        }
                        Err(err) => {
                            is_error = true;
                            exact_str.push_str(err_label(err));
                        }
                    }
                }
                Err(err) => {
                    is_error = true;
                    exact_str.push_str(err_label(err));
                }
            }
        }

        librecalc_eigenmath::set_angle_mode(self.settings.angle);
        let mut cas_buf = [0u8; 256];
        match math::eval_cas_raw(&mut self.math_ctx, eval_str, &mut cas_buf) {
            Ok(n) => {
                let cas = core::str::from_utf8(&cas_buf[..n]).unwrap_or("?");
                // A decimal from Eigenmath has 6 digits: the native one is more precise.
                if !(native_ok && cas.contains('.')) {
                    exact_str.clear();
                    exact_str.push_str(cas);
                    is_error = false;
                    // The native evaluator took x as 0, and has no matrices.
                    if librecalc_eigenmath::has_variables(cas) || cas.contains('[') {
                        approx_str.clear();
                    }
                }
            }
            // UndefinedSymbol: a function Eigenmath doesn't have, the native result stands.
            Err(err) if cas_only || (!native_ok && !is_error && err != MathErr::UndefinedSymbol) => {
                is_error = true;
                exact_str.clear();
                exact_str.push_str(err_label(err));
            }
            Err(_) => {}
        }

        // Eigenmath has its own variables: keep Ans and A..Z in step.
        if !is_error {
            for name in core::iter::once("Ans").chain(assign_var) {
                if librecalc_eigenmath::assign(name, &exact_str).is_err() && !approx_str.is_empty() {
                    let _ = librecalc_eigenmath::assign(name, &approx_str);
                }
            }
        }

        math::reset_arena(&mut self.math_ctx);

            if self.history.len() >= MAX_HISTORY {
                self.history.remove(0);
            }
            self.added = !self.added;
            self.history.push(CalcEntry {
                expr: expr_display,
                simplified_expr: simp_str,
                exact: exact_str,
                approx: approx_str,
                is_error,
                scalar: final_scalar,
            });

            self.input = Editor::default();
    }

    fn handle_keys(&mut self, ui: &mut Ui) {
        if self.modal != Modal::None {
            return;
        }

        // The modifiers are held from their press to the next one: they are never `pressed`
        // together with the key they modify.
        let shift = ui.held(Key::ShiftOn);
        let alpha = ui.held(Key::AlphaOn) || ui.held(Key::AlphaLock);

        if ui.take(Key::Back) {
            if !self.input.root.is_empty() {
                self.input = Editor::default();
                self.selected_row = None;
            } else {
                ui.exit(0);
            }
            return;
        }

        if ui.take(Key::Left) {
            match shift {
                true => self.input.home(false),
                false => self.input.left(),
            }
            return;
        }
        if ui.take(Key::Right) {
            match shift {
                true => self.input.home(true),
                false => self.input.right(),
            }
            return;
        }
        // Up and Down move in the expression, then in the history.
        if ui.take(Key::Up) {
            if self.selected_row.is_none() && self.input.vertical(true) {
                return;
            }
            if !self.history.is_empty() {
                self.selected_row = Some(match self.selected_row {
                    None => self.history.len() - 1,
                                         Some(i) => i.saturating_sub(1),
                });
            }
            return;
        }
        if ui.take(Key::Down) {
            if self.selected_row.is_none() {
                self.input.vertical(false);
            }
            if let Some(i) = self.selected_row {
                if i + 1 < self.history.len() {
                    self.selected_row = Some(i + 1);
                } else {
                    self.selected_row = None;
                }
            }
            return;
        }

        if ui.take(Key::EXE) {
            self.execute();
            return;
        }
        if ui.take(Key::OK) {
            if let Some(idx) = self.selected_row {
                if !shift {
                    self.modal = Modal::Inspect(idx);
                    return;
                }
            }
            self.execute();
            return;
        }

        if ui.take(Key::Backspace) {
            match self.selected_row {
                Some(_) => self.selected_row = None,
                None => self.input.backspace(),
            }
            return;
        }

        if !alpha {
            if ui.take(Key::Toolbox) {
                self.modal = Modal::ToolboxCategory;
                return;
            }
            if ui.take(Key::Var) {
                if shift {
                    self.insert("->");
                } else {
                    self.modal = Modal::Variables;
                }
                return;
            }
            if ui.take(Key::Ans) {
                self.insert("Ans");
                return;
            }
            if ui.take(Key::Sin) {
                self.insert(if shift { "asin(" } else { "sin(" });
                return;
            }
            if ui.take(Key::Cos) {
                self.insert(if shift { "acos(" } else { "cos(" });
                return;
            }
            if ui.take(Key::Tan) {
                self.insert(if shift { "atan(" } else { "tan(" });
                return;
            }
            if ui.take(Key::Ln) {
                self.insert(if shift { "exp(" } else { "ln(" });
                return;
            }
            if ui.take(Key::Log) {
                self.insert(if shift { "10^" } else { "log(" });
                return;
            }
            if ui.take(Key::Sqrt) {
                match shift {
                    true => self.input.node(editor::Kind::Root, 0),
                    false => self.insert("√"),
                }
                return;
            }
            if ui.take(Key::Square) {
                self.insert("^2");
                self.input.right();
                return;
            }
            if ui.take(Key::Exp) {
                self.insert(if shift { "i" } else { "e" });
                return;
            }
            if ui.take(Key::Pi) {
                // SHIFT gives =, for solve().
                self.insert(if shift { "=" } else { "π" });
                return;
            }
            if ui.take(Key::XNT) {
                let next = match self.input.before() {
                    Some('x') => "n",
                    Some('n') => "t",
                    _ => "x",
                };
                if next != "x" {
                    self.input.backspace();
                }
                self.insert(next);
                return;
            }
            if self.input.root.is_empty()
                && (ui.pressed(Key::Plus)
                || ui.pressed(Key::Minus)
                || ui.pressed(Key::Multiplication)
                || ui.pressed(Key::Division)
                || ui.pressed(Key::Power))
                {
                    self.insert("Ans");
                }
        }

        while let Some(ch) = ui.typed() {
            let mut buf = [0u8; 4];
            self.insert(ch.encode_utf8(&mut buf));
        }
    }
}

fn err_label(err: MathErr) -> &'static str {
    let s = strings::get();
    match err {
        MathErr::Ok => "",
        MathErr::Syntax => s.errors[0],
        MathErr::UndefinedSymbol => s.errors[1],
        MathErr::DomainError => s.errors[2],
        MathErr::DimensionMismatch => s.errors[3],
        MathErr::SingularMatrix => s.errors[4],
        MathErr::OutOfMemory => s.errors[5],
        MathErr::Overflow => s.errors[6],
        MathErr::InvalidArgCount => s.errors[7],
    }
}

fn main() -> u32 {
    let mut app = Box::new(CalculatorApp::new());
    graphite_ui::run(|ui| render(ui, &mut app))
}

fn render(ui: &mut Ui, app: &mut CalculatorApp) {
    app.handle_keys(ui);
    let s = strings::get();

    let shift = ui.held(Key::ShiftOn);
    let alpha_lock = ui.held(Key::AlphaLock);
    let alpha_on = ui.held(Key::AlphaOn);

    let mut status = String::<40>::new();
    let angle_str = match app.settings.angle {
        AngleMode::Rad => "RAD",
        AngleMode::Deg => "DEG",
        AngleMode::Grad => "GRAD",
    };
    let _ = write!(
        status,
        "{}  [{}]{}",
        s.app_name,
        angle_str,
        if shift {
            "  SHIFT"
        } else if alpha_lock {
            "  ALPHA"
        } else if alpha_on {
            "  alpha"
        } else {
            ""
        }
    );
    ui.status_bar(&status);

    let theme = ui.theme;
    let style = |text, input| Style { text, faint: theme.secondary, accent: theme.accent, input };
    // History rows, then the input: the scroll follows the selected one.
    if app.modal == Modal::None {
        ui.focus = app.selected_row.unwrap_or(app.history.len());
    }
    ui.column().grow(1).padding(6, 4).show(|ui| {
        ui.column().scroll().grow(1).gap(4).show(|ui| {
            ui.spacer();
            let rise = ui.animate(if app.added { 100 } else { 0 }, 300);
            let rise = if app.added { rise } else { 100 - rise };
            for (idx, item) in app.history.iter().enumerate() {
                let color = if app.selected_row == Some(idx) { theme.focus_text } else { theme.text };
                let mut result = match item.is_error {
                    true => item.exact.chars().map(Item::Char).collect(),
                    false => editor::parse(&item.exact),
                };
                if !item.is_error && !item.approx.is_empty() && item.approx != item.exact {
                    result.push(Item::Char('≈'));
                    result.extend(editor::parse(&item.approx));
                }
                // A pill with the expression, and the result on the right under it.
                let (_, top, expr, _) = editor::draw(&editor::parse(&item.expr), None, &style(color, true));
                let (width, bottom, result, _) = editor::draw(&result, None, &style(color, false));
                let height = top + bottom + 18;
                let rect = Rect { x: 0, y: 0, width: 308, height };
                let shape = Shape::Fill { radius: 10, alpha: 255 };
                let mut shapes = vec![Command { rect, clip: rect, color: theme.surface, shape }];
                let place = |(x, y): (i16, i16)| move |mut shape: Command| {
                    (shape.rect.x, shape.rect.y) = (shape.rect.x + x, shape.rect.y + y);
                    shape
                };
                shapes.extend(expr.into_iter().map(place((10, 8))));
                shapes.extend(result.into_iter().map(place(((298 - width).max(10), top + 10))));
                // The newest one grows from nothing, its bottom hidden under the input.
                let shown = if idx + 1 == app.history.len() { height * rise / 100 } else { height };
                ui.shapes(308, shown, shapes).focusable();
            }

            let surface = theme.surface;
            ui.row().focusable().background(surface).radius(10).padding(10, 8).show(|ui| {
                let (_, height, mut shapes, caret) = app.input.draw(&style(theme.text, true));
                // Keeps the cursor in view.
                let scroll = (caret - 284).max(0);
                shapes.iter_mut().for_each(|shape| shape.rect.x -= scroll);
                ui.shapes(288, height, shapes);
            });
        });
    });

    match app.modal {
        Modal::None => {}
        Modal::ToolboxCategory => {
            ui.menu(s.toolbox, &s.toolbox_categories)
            .on_change(|picked| {
                app.modal = match picked {
                    Some(cat) => Modal::ToolboxItems(cat),
                       None => Modal::None,
                };
            });
        }
        Modal::ToolboxItems(cat) => {
            let items = TOOLBOX_SNIPPETS[cat];
            ui.menu(s.toolbox_categories[cat], s.toolbox_items[cat])
            .on_change(|picked| {
                app.modal = Modal::None;
                if let Some(i) = picked {
                    let (snippet, back_steps) = items[i];
                    app.insert(snippet);
                    for _ in 0..back_steps {
                        app.input.left();
                    }
                }
            });
        }
        Modal::Variables => {
            let names = [
                "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O",
                "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
            ];
            ui.menu(s.variables, &names).on_change(|picked| {
                app.modal = Modal::None;
                if let Some(i) = picked {
                    app.insert(names[i]);
                }
            });
        }
        Modal::Inspect(idx) => {
            if let Some(item) = app.history.get(idx) {
                let mut info = String::<256>::new();
                let _ = write!(info, "{}{}\n{}{}", s.input_label, item.expr, s.exact_label, item.exact);
                if !item.approx.is_empty() {
                    let _ = write!(info, "\n{}{}", s.decimal_label, item.approx);
                }
                if !item.simplified_expr.is_empty() && item.simplified_expr != item.exact {
                    let _ = write!(info, "\n{}{}", s.simplified_label, item.simplified_expr);
                }
                if let Scalar::Complex(_, _) = item.scalar {
                    let polar_cfg = EvalSettings {
                        angle: AngleMode::Rad,
                        complex: ComplexFormat::Polar,
                        precision: 6,
                    };
                    let mut pbuf = [0u8; 48];
                    let plen = math::format_scalar(&item.scalar, &polar_cfg, false, &mut pbuf);
                    if let Ok(pstr) = core::str::from_utf8(&pbuf[..plen]) {
                        let _ = write!(info, "\n{}{}", s.polar_label, pstr);
                    }
                }
                ui.dialog(s.details, &info, &[s.close, s.reuse])
                .on_change(|choice| {
                    app.modal = Modal::None;
                    if choice == 1 {
                        if let Some(it) = app.history.get(idx) {
                            app.input = Editor::from(&it.exact);
                            app.selected_row = None;
                        }
                    }
                });
            } else {
                app.modal = Modal::None;
            }
        }
    }
}
