// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

extern crate alloc;

mod engine;

use alloc::string::String;
use engine::{EvalOutput, evaluate};
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!(
    "apps.units",
    main,
    graphite_ui::app_icon(Icon::Sigma, EMERALD_600)
);

const PRESETS: [(&str, &str); 6] = [
    ("1m + 1km", "1m + 1km"),
    ("1.8 mol.L-1 -> mmol.mL-1", "1.8 mol.L-1 -> mmol.mL-1"),
    ("1.8 mol.L-1 * 500 mL", "1.8 mol.L-1 * 500 mL"),
    ("100 km/h -> m/s", "100 km/h -> m/s"),
    ("25 degC -> K", "25 degC -> K"),
    ("2h + 45min -> s", "2h + 45min -> s"),
];

const QUICK_UNITS: [&str; 22] = [
    "-> ", "m", "km", "cm", "mm", "L", "mL", "g", "kg", "s", "min", "h", "mol", "mmol", "mol.L-1",
    "mmol.L-1", "km/h", "m/s", "Pa", "bar", "J", "degC",
];

enum Modal {
    None,
    Toolbox,
}

struct State {
    expr: String,
    cursor: usize,
    result: Result<EvalOutput, &'static str>,
    modal: Modal,
}

fn main() -> u32 {
    let initial = String::from("1m + 1km");
    let len = initial.len();
    let mut state = State {
        result: evaluate(&initial),
        expr: initial,
        cursor: len,
        modal: Modal::None,
    };
    graphite_ui::run(|ui| render_app(ui, &mut state))
}

fn render_app(ui: &mut Ui, state: &mut State) {
    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }

    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        state.modal = Modal::Toolbox;
        ui.set_focus(0);
    }

    // Édition avec curseur lorsque la modale est fermée
    if matches!(state.modal, Modal::None) {
        if ui.take(Key::Left) {
            if state.cursor > 0 {
                state.cursor -= 1;
            }
        } else if ui.take(Key::Right) {
            if state.cursor < state.expr.len() {
                state.cursor += 1;
            }
        } else if ui.take(Key::Backspace) {
            if state.cursor > 0 {
                state.cursor -= 1;
                state.expr.remove(state.cursor);
                state.result = evaluate(&state.expr);
            }
        } else if ui.take(Key::Plus) {
            state.expr.insert(state.cursor, '+');
            state.cursor += 1;
            state.result = evaluate(&state.expr);
        } else if ui.take(Key::Minus) {
            state.expr.insert(state.cursor, '-');
            state.cursor += 1;
            state.result = evaluate(&state.expr);
        } else if ui.take(Key::Power) {
            state.expr.insert(state.cursor, '^');
            state.cursor += 1;
            state.result = evaluate(&state.expr);
        }
    }

    let s = Lang::current();
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;

    ui.status_bar(s.t("apps.units"));

    ui.column()
        .scroll()
        .grow(1)
        .padding(10, 4)
        .gap(8)
        .show(|ui| {
            // 1. Champ de saisie avec curseur visuel '|'
            let mut display_expr = state.expr.clone();
            let pos = state.cursor.min(display_expr.len());
            display_expr.insert(pos, '|');

            ui.text_field(s.t("units.input_placeholder"), &display_expr)
                .on_change(|next| {
                    let cleaned: String = next.chars().filter(|&c| c != '|').collect();
                    if cleaned.len() > state.expr.len() {
                        // text_field a ajouté le nouveau caractère à la fin : on le déplace au curseur
                        let added = &cleaned[state.expr.len()..];
                        let insert_pos = state.cursor.min(state.expr.len());
                        state.expr.insert_str(insert_pos, added);
                        state.cursor = insert_pos + added.len();
                    } else if cleaned.len() < state.expr.len() {
                        // Backspace géré par text_field : on supprime avant le curseur
                        if state.cursor > 0 {
                            state.cursor -= 1;
                            state.expr.remove(state.cursor);
                        }
                    } else {
                        state.expr = cleaned;
                    }
                    state.result = evaluate(&state.expr);
                });

            // 2. Bouton Toolbox
            ui.list_row(Icon::Pencil, s.t("units.insert"), "Toolbox")
                .on_click(|| {
                    state.modal = Modal::Toolbox;
                    ui.set_focus(0);
                });

            // 3. Resultats
            match &state.result {
                Ok(out) => {
                    if let Some(target) = &out.explicit_target {
                        section_card(ui, s.t("units.requested"), VIOLET_500, |ui| {
                            ui.row().gap(6).align(Align::Center).show(|ui| {
                                ui.text(&target.formatted_val)
                                    .font(Font::TitleStrong)
                                    .color(accent);
                                ui.text(&target.unit_label).font(Font::BodyStrong);
                            });
                        });
                    }

                    section_card(ui, out.dim_name, EMERALD_600, |ui| {
                        ui.row().gap(6).align(Align::Center).show(|ui| {
                            ui.text(&out.si_value).font(Font::BodyStrong);
                            ui.text(&out.si_unit)
                                .font(Font::SmallStrong)
                                .color(secondary);
                            ui.text("(SI)").font(Font::Small).color(secondary);
                        });
                    });

                    if !out.suggestions.is_empty() {
                        section_card(ui, s.t("units.common"), accent, |ui| {
                            for item in &out.suggestions {
                                ui.row().gap(6).align(Align::Center).show(|ui| {
                                    ui.text(&item.formatted_val).font(Font::BodyStrong);
                                    ui.text(&item.unit_label)
                                        .font(Font::SmallStrong)
                                        .color(secondary);
                                });
                            }
                        });
                    }
                }
                Err(err) => {
                    ui.row()
                        .focusable()
                        .background(surface)
                        .radius(10)
                        .padding(10, 8)
                        .gap(8)
                        .align(Align::Center)
                        .show(|ui| {
                            ui.icon(Icon::CircleDashed).size(16).color(AMBER_600);
                            ui.text(err).font(Font::Small).color(secondary);
                        });
                }
            }
        });

    ui.hints(&[
        ("Toolbox", s.t("units.hint_toolbox")),
        ("Back", s.t("units.hint_back")),
    ]);

    render_modal(ui, state);
}

fn section_card(ui: &mut Ui, title: &str, badge_color: u16, content: impl FnOnce(&mut Ui)) {
    let surface = ui.theme.surface;
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(4)
        .show(|ui| {
            ui.text(title).font(Font::SmallStrong).color(badge_color);
            content(ui);
        });
}

fn render_modal(ui: &mut Ui, state: &mut State) {
    if !matches!(state.modal, Modal::Toolbox) {
        return;
    }

    let s = Lang::current();
    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let mut close = false;
    let mut clear_all = false;
    let mut picked_unit: Option<&'static str> = None;
    let mut picked_preset: Option<&'static str> = None;

    ui.overlay(Align::Center)
        .width(280)
        .background(surface)
        .radius(14)
        .padding(12, 10)
        .gap(6)
        .show(|ui| {
            ui.theme.surface = track;
            ui.text(s.t("units.toolbox_title")).font(Font::TitleStrong);

            ui.column().height(155).scroll().gap(4).show(|ui| {
                ui.list_row(Icon::CircleDashed, s.t("units.clear"), "")
                    .on_click(|| clear_all = true);

                for &(label, expr) in &PRESETS {
                    ui.list_row(Icon::ChevronRight, label, "Ex")
                        .on_click(|| picked_preset = Some(expr));
                }

                for &u in &QUICK_UNITS {
                    ui.button(u).on_click(|| picked_unit = Some(u));
                }
            });

            close = ui.take(Key::Back) || ui.take(Key::Toolbox);
        });
    ui.theme.surface = surface;

    if clear_all {
        state.expr.clear();
        state.cursor = 0;
        state.result = evaluate(&state.expr);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if let Some(preset) = picked_preset {
        state.expr = String::from(preset);
        state.cursor = state.expr.len();
        state.result = evaluate(&state.expr);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if let Some(u) = picked_unit {
        let pos = state.cursor.min(state.expr.len());
        state.expr.insert_str(pos, u);
        state.cursor = pos + u.len();
        state.result = evaluate(&state.expr);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if close {
        state.modal = Modal::None;
        ui.set_focus(0);
    }
}
