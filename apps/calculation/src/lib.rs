// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;
use n0120_hardware::{Rect, keyboard::Key};

extern crate alloc;

mod editor;

use alloc::{format, string::String, vec, vec::Vec};
use editor::{Editor, Item, Style};
use graphite_ui::{Command, Icon, Shape, color::*};
use librecalc_abi::setting;
use librecalc_eigenmath as eigenmath;
use librecalc_math::AngleMode;

librecalc_abi::app!(
    "apps.calculation",
    main,
    graphite_ui::app_icon(Icon::Calculator, AMBER_600),
    EXAM
);

const TOOLBOX: [&[&str]; 6] = [
    &[
        "deriv(,x)",
        "deriv(,x,)",
        "int(,x,,)",
        "sum(,n,,)",
        "prod(,n,,)",
        "derivn(,x,)",
        "tangent(,x,)",
    ],
    &[
        "abs()", "arg()", "Re()", "Im()", "conj()", "polar()", "rect()",
    ],
    &[
        "gcd(,)", "lcm(,)", "comb(,)", "perm(,)", "!", "floor()", "ceil()",
    ],
    &["logb(,)", "root(,)", "sinh()", "cosh()", "tanh()", "abs()"],
    &[
        "simplify()",
        "expand()",
        "factor()",
        "solve(,x)",
        "int(,x)",
        "taylor(,x,)",
        "solve(,,x,y)",
        "rationalize()",
        "numerator()",
        "denominator()",
    ],
    &[
        "[[,],[,]]",
        "[[,,],[,,],[,,]]",
        "[,,]",
        "det()",
        "inv()",
        "transpose()",
        "dot(,)",
        "cross(,)",
        "trace()",
        "adj()",
    ],
];

#[derive(Clone, Copy, PartialEq)]
enum Menu {
    None,
    Toolbox,
    Category(usize),
    Variables,
}

fn main() -> u32 {
    let items = Lang::En.lists("calculation.toolbox_items");
    assert!(
        items.len() == TOOLBOX.len()
            && items
                .iter()
                .zip(TOOLBOX)
                .all(|(labels, snippets)| labels.len() == snippets.len())
    );
    let angle = librecalc_abi::setting(setting::ANGLE_UNIT)
        .unwrap_or(0)
        .min(2) as usize;
    eigenmath::set_angle_mode([AngleMode::Rad, AngleMode::Deg, AngleMode::Grad][angle]);
    let mut history: Vec<(String, Result<String, &str>, String)> = Vec::new();
    let (mut input, mut selected, mut menu) = (Editor::default(), None::<usize>, Menu::None);
    let mut added = false;
    graphite_ui::run(|ui| {
        let s = Lang::current();
        let before = input.text();
        // The modifiers are held from their press to the next one: never `pressed` with the key they modify.
        let (shift, alpha) = (
            ui.held(Key::ShiftOn),
            ui.held(Key::AlphaOn) || ui.held(Key::AlphaLock),
        );
        let mut calculate = false;
        if menu != Menu::None {
            // The open menu takes the keys.
        } else if ui.take(Key::Back) {
            if input.root.is_empty() {
                ui.exit(0)
            } else {
                input = Editor::default()
            }
        } else if ui.take(Key::Left) {
            if shift {
                input.home(false)
            } else {
                input.left()
            }
        } else if ui.take(Key::Right) {
            if shift {
                input.home(true)
            } else {
                input.right()
            }
        } else if ui.take(Key::Up) {
            // Up and Down move in the expression, then in the history.
            if selected.is_some() || !input.vertical(true) {
                selected = selected.map_or(history.len().checked_sub(1), |row| {
                    Some(row.saturating_sub(1))
                });
            }
        } else if ui.take(Key::Down) {
            match selected {
                Some(row) => selected = Some(row + 1).filter(|&row| row < history.len()),
                None => _ = input.vertical(false),
            }
        } else if ui.take(Key::OK) {
            match selected.take().map(|row| &history[row]) {
                Some((_, Ok(result), _)) => input = Editor::from(result),
                Some(_) => {}
                None => calculate = true,
            }
        } else if ui.take(Key::EXE) {
            match selected.take().map(|row| &history[row]) {
                Some((expr, ..)) => input = Editor::from(expr),
                None => calculate = true,
            }
        } else if ui.take(Key::Backspace) {
            if selected.take().is_none() {
                input.backspace()
            }
        } else if !alpha && ui.take(Key::Toolbox) {
            menu = Menu::Toolbox;
        } else if !alpha && ui.take(Key::Var) {
            if shift {
                input.type_str("->")
            } else {
                menu = Menu::Variables
            }
        } else if !alpha && ui.take(Key::Sqrt) {
            if shift {
                input.node(editor::Kind::Root, 0)
            } else {
                input.type_str("√")
            }
        } else if !alpha && ui.take(Key::Square) {
            input.type_str("^2");
            input.right();
        } else if !alpha && ui.take(Key::XNT) {
            let next = match input.before() {
                Some('x') => "n",
                Some('n') => "t",
                _ => "x",
            };
            if next != "x" {
                input.backspace()
            }
            input.type_str(next);
        } else if let Some(&(_, text, shifted)) = [
            (Key::Ans, "Ans", "Ans"),
            (Key::Sin, "sin(", "asin("),
            (Key::Cos, "cos(", "acos("),
            (Key::Tan, "tan(", "atan("),
            (Key::Ln, "ln(", "exp("),
            (Key::Log, "log(", "10^"),
            (Key::Exp, "e", "i"),
            (Key::Pi, "π", "="),
        ]
        .iter()
        .find(|word| !alpha && ui.take(word.0))
        {
            input.type_str(if shift { shifted } else { text });
        } else {
            let operators = [
                Key::Plus,
                Key::Minus,
                Key::Multiplication,
                Key::Division,
                Key::Power,
            ];
            if !alpha && input.root.is_empty() && operators.into_iter().any(|key| ui.pressed(key)) {
                input.type_str("Ans");
            }
            while let Some(typed) = ui.typed() {
                input.type_str(typed.encode_utf8(&mut [0; 4]));
            }
        }

        if calculate && !input.root.is_empty() {
            let line = input.text();
            let line = line.trim();
            let (expr, name) = match line
                .split_once("->")
                .map(|(expr, name)| (expr.trim(), name.trim()))
            {
                Some((expr, name)) if matches!(name.as_bytes(), [b'A'..=b'Z']) => {
                    (expr, Some(name))
                }
                _ => (line, None),
            };
            let eval = |text: &str| {
                let mut out = [0; 256];
                eigenmath::eval(text, &mut out)
                    .map(|length| String::from_utf8_lossy(&out[..length]).into_owned())
            };
            let result =
                eval(expr).map_err(|error| s.list("calculation.errors")[error as usize - 1]);
            let approx = result
                .as_ref()
                .ok()
                .filter(|exact| exact.parse::<f64>().is_err() && !exact.contains('['))
                .filter(|exact| !eigenmath::has_variables(exact))
                .and_then(|exact| eval(&format!("float({exact})")).ok())
                .unwrap_or_default();
            if let Ok(exact) = &result {
                for name in core::iter::once("Ans").chain(name) {
                    let _ = eigenmath::assign(name, exact);
                }
            }
            if history.len() == 12 {
                _ = history.remove(0);
            }
            history.push((String::from(line), result, approx));
            (input, added) = (Editor::default(), !added);
        }

        ui.status_bar(&format!(
            "{}  [{}]",
            s.t("apps.calculation"),
            ["RAD", "DEG", "GRAD"][angle]
        ));
        let theme = ui.theme;
        let style = |text, input| Style {
            text,
            faint: theme.secondary,
            accent: theme.accent,
            input,
        };
        if menu == Menu::None {
            ui.focus = selected.unwrap_or(history.len());
        }
        ui.column().grow(1).padding(6, 4).show(|ui| {
            ui.column().scroll().grow(1).gap(4).show(|ui| {
                ui.spacer();
                let rise = ui.animate(if added { 100 } else { 0 }, 300);
                let rise = if added { rise } else { 100 - rise };
                for (row, (expr, result, approx)) in history.iter().enumerate() {
                    let color = if selected == Some(row) {
                        theme.focus_text
                    } else {
                        theme.text
                    };
                    let mut items = match result {
                        Ok(exact) => editor::parse(exact),
                        Err(error) => error.chars().map(Item::Char).collect(),
                    };
                    if !approx.is_empty() {
                        items.push(Item::Char('≈'));
                        items.extend(editor::parse(approx));
                    }
                    let top = editor::draw(&editor::parse(expr), None, &style(color, true));
                    let bottom = editor::draw(&items, None, &style(color, false));
                    let height = top.height + bottom.height + 18;
                    let rect = Rect {
                        x: 0,
                        y: 0,
                        width: 308,
                        height,
                    };
                    let pill = Shape::Fill {
                        radius: 10,
                        alpha: 255,
                    };
                    let mut shapes = vec![Command {
                        rect,
                        clip: rect,
                        color: theme.surface,
                        shape: pill,
                    }];
                    shapes.extend(editor::moved(top.shapes, 10, 8));
                    shapes.extend(editor::moved(
                        bottom.shapes,
                        (298 - bottom.width).max(10),
                        top.height + 10,
                    ));
                    // The newest one grows from nothing, its bottom hidden under the input.
                    let shown = if row + 1 == history.len() {
                        height * rise / 100
                    } else {
                        height
                    };
                    ui.shapes(308, shown, shapes).radius(10).focusable();
                }
                ui.row()
                    .focusable()
                    .background(theme.surface)
                    .radius(10)
                    .padding(10, 8)
                    .show(|ui| {
                        let drawing = input.draw(&style(theme.text, true));
                        // Keeps the cursor in view.
                        let scroll = (drawing.caret - 284).max(0);
                        ui.shapes(
                            288,
                            drawing.height,
                            editor::moved(drawing.shapes, -scroll, 0).collect(),
                        );
                    });
            });
        });

        match menu {
            Menu::None => {}
            Menu::Toolbox => ui
                .menu(
                    s.t("calculation.toolbox"),
                    &s.list("calculation.toolbox_categories"),
                )
                .on_change(|picked| {
                    menu = picked.map_or(Menu::None, Menu::Category);
                }),
            Menu::Category(index) => ui
                .menu(
                    s.list("calculation.toolbox_categories")[index],
                    s.lists("calculation.toolbox_items")[index],
                )
                .on_change(|picked| {
                    menu = Menu::None;
                    if let Some(snippet) = picked.map(|item| TOOLBOX[index][item]) {
                        input.type_str(snippet);
                        for _ in snippet
                            .find([',', ')', ']'])
                            .map_or("", |start| &snippet[start..])
                            .chars()
                        {
                            input.left();
                        }
                    }
                }),
            Menu::Variables => {
                let names = [
                    "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N",
                    "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
                ];
                ui.menu(s.t("calculation.variables"), &names)
                    .on_change(|picked| {
                        menu = Menu::None;
                        if let Some(name) = picked {
                            input.type_str(names[name])
                        }
                    });
            }
        }
        // Typing deselects the history row.
        if input.text() != before {
            selected = None;
        }
    })
}
