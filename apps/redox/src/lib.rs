// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

extern crate alloc;

mod chem;
mod elements;

use alloc::{format, string::String, vec::Vec};
use chem::{AnalysisResult, analyze_equation};
use elements::SYMBOLS;
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!(
    "apps.redox",
    main,
    graphite_ui::app_icon(Icon::Sigma, SKY_500)
);

const FREQUENT_ITEMS: [&str; 16] = [
    "-> ", "MnO4-", "Mn2+", "Fe2+", "Fe3+", "Cu2+", "Cu", "Cr2O7^2-", "Cr3+", "I2", "I-",
    "S2O3^2-", "S4O6^2-", "H+", "H2O", "HO-",
];

enum Modal {
    None,
    Frequent,
    Elements { query: String },
    Ion { symbol: &'static str, delta_e: i8 },
}

struct State {
    equation: String,
    result: Result<AnalysisResult, &'static str>,
    modal: Modal,
}

fn main() -> u32 {
    let initial = String::from("MnO4- + Fe2+ -> Mn2+ + Fe3+");
    let mut state = State {
        result: analyze_equation(&initial),
        equation: initial,
        modal: Modal::None,
    };
    graphite_ui::run(|ui| render_app(ui, &mut state))
}

fn render_app(ui: &mut Ui, state: &mut State) {
    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }

    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        state.modal = Modal::Frequent;
        ui.set_focus(0);
    }

    // Raccourcis clavier directs pour les symboles chimiques
    if matches!(state.modal, Modal::None) {
        if ui.take(Key::Plus) {
            state.equation.push('+');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Minus) {
            state.equation.push('-');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Power) {
            state.equation.push('^');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Pi) {
            state.equation.push('=');
            state.result = analyze_equation(&state.equation);
        }
    }

    let s = Lang::current();
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;

    ui.status_bar(s.t("apps.redox"));

    ui.column()
        .scroll()
        .grow(1)
        .padding(10, 4)
        .gap(8)
        .show(|ui| {
            // 1. Champ de saisie natif
            ui.text_field(s.t("redox.input_placeholder"), &state.equation)
                .on_change(|next| {
                    state.equation = smart_chem_format(&state.equation, next);
                    state.result = analyze_equation(&state.equation);
                });

            // 2. Bouton rapide Toolbox
            ui.list_row(Icon::Pencil, s.t("redox.insert"), "Toolbox")
                .on_click(|| {
                    state.modal = Modal::Frequent;
                    ui.set_focus(0);
                });

            // 3. Affichage des resultats (cartes focusables pour permettre le defilement)
            match &state.result {
                Ok(res) => {
                    section_card(ui, s.t("redox.pairs"), accent, |ui| {
                        for p in &res.pairs {
                            ui.row().gap(6).align(Align::Center).show(|ui| {
                                ui.text(&p.ox).font(Font::BodyStrong).color(accent);
                                ui.text("/").color(secondary);
                                ui.text(&p.red).font(Font::BodyStrong);
                            });
                        }
                    });

                    section_card(ui, s.t("redox.half_equations"), EMERALD_600, |ui| {
                        for p in &res.pairs {
                            ui.text(&p.equation).font(Font::SmallStrong);
                        }
                    });

                    section_card(ui, s.t("redox.spectators"), AMBER_600, |ui| {
                        if res.spectators.is_empty() {
                            ui.text(s.t("redox.none"))
                                .font(Font::Small)
                                .color(secondary);
                        } else {
                            let joined = res.spectators.join(", ");
                            ui.text(&joined).font(Font::BodyStrong);
                        }
                    });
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
        ("Toolbox", s.t("redox.hint_toolbox")),
        ("Back", s.t("redox.hint_back")),
    ]);

    render_modals(ui, state);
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

fn render_modals(ui: &mut Ui, state: &mut State) {
    let s = Lang::current();
    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let secondary = ui.theme.secondary;
    let accent = ui.theme.accent;

    match &mut state.modal {
        Modal::None => {}

        Modal::Frequent => {
            let mut close = false;
            let mut open_elements = false;
            let mut picked_token: Option<&'static str> = None;

            ui.overlay(Align::Center)
                .width(280)
                .background(surface)
                .radius(14)
                .padding(12, 10)
                .gap(6)
                .show(|ui| {
                    ui.theme.surface = track;
                    ui.text(s.t("redox.toolbox_title")).font(Font::TitleStrong);

                    ui.column().height(145).scroll().gap(4).show(|ui| {
                        ui.list_row(Icon::Folder, s.t("redox.all_elements"), "")
                            .on_click(|| open_elements = true);

                        for &item in &FREQUENT_ITEMS {
                            ui.button(item).on_click(|| picked_token = Some(item));
                        }
                    });

                    close = ui.take(Key::Back) || ui.take(Key::Toolbox);
                });
            ui.theme.surface = surface;

            if open_elements {
                state.modal = Modal::Elements {
                    query: String::new(),
                };
                ui.set_focus(0);
            } else if let Some(tok) = picked_token {
                insert_token(&mut state.equation, tok);
                state.result = analyze_equation(&state.equation);
                state.modal = Modal::None;
                ui.set_focus(0);
            } else if close {
                state.modal = Modal::None;
                ui.set_focus(0);
            }
        }

        Modal::Elements { query } => {
            let mut back_to_freq = false;
            let mut chosen_symbol: Option<&'static str> = None;

            ui.overlay(Align::Center)
                .width(280)
                .background(surface)
                .radius(14)
                .padding(12, 10)
                .gap(6)
                .show(|ui| {
                    ui.theme.surface = track;
                    ui.text(s.t("redox.elements_title")).font(Font::TitleStrong);

                    ui.text_field(s.t("redox.search"), query)
                        .on_change(|q| *query = q);

                    let names = s.list("chemistry.element_names");
                    let contains = |text: &str| {
                        query.is_empty()
                            || text
                                .as_bytes()
                                .windows(query.len())
                                .any(|part| part.eq_ignore_ascii_case(query.as_bytes()))
                    };
                    let filtered: Vec<_> = SYMBOLS
                        .iter()
                        .enumerate()
                        .filter(|(index, symbol)| contains(symbol) || contains(names[*index]))
                        .collect();

                    ui.column().height(115).scroll().gap(4).show(|ui| {
                        for (index, symbol) in filtered.iter().take(25) {
                            let label = format!("{} - {}", symbol, names[*index]);
                            let z_str = format!("Z={}", index + 1);
                            ui.list_row(Icon::ChevronRight, &label, &z_str)
                                .on_click(|| chosen_symbol = Some(*symbol));
                        }
                    });

                    back_to_freq = ui.take(Key::Back);
                });
            ui.theme.surface = surface;

            if let Some(sym) = chosen_symbol {
                state.modal = Modal::Ion {
                    symbol: sym,
                    delta_e: 0,
                };
                ui.set_focus(0);
            } else if back_to_freq {
                state.modal = Modal::Frequent;
                ui.set_focus(0);
            }
        }

        Modal::Ion { symbol, delta_e } => {
            let sym = *symbol;
            let mut back_to_elements = false;
            let mut confirm = false;

            ui.overlay(Align::Center)
                .width(270)
                .background(surface)
                .radius(14)
                .padding(14, 12)
                .gap(8)
                .show(|ui| {
                    ui.theme.surface = track;
                    ui.text(s.t("redox.ion_title")).font(Font::TitleStrong);

                    let preview = format_ion(sym, *delta_e);
                    ui.row().align(Align::Center).show(|ui| {
                        ui.spacer();
                        ui.text(&preview).font(Font::TitleStrong).color(accent);
                        ui.spacer();
                    });

                    let desc = match *delta_e {
                        0 => String::from(s.t("redox.neutral")),
                        n if n > 0 => s.t("redox.cation").replace("{n}", &format!("{n}")),
                        n => s.t("redox.anion").replace("{n}", &format!("{}", -n)),
                    };
                    ui.text(&desc).font(Font::Small).color(secondary);

                    let slider_val = (*delta_e + 4) as i16;
                    ui.slider(s.t("redox.electrons"), slider_val, 11)
                        .on_change(|v| *delta_e = (v - 4) as i8);

                    ui.button(s.t("redox.insert_equation"))
                        .on_click(|| confirm = true);

                    back_to_elements = ui.take(Key::Back);
                });
            ui.theme.surface = surface;

            if confirm {
                let token = format_ion(sym, *delta_e);
                insert_token(&mut state.equation, &token);
                state.result = analyze_equation(&state.equation);
                state.modal = Modal::None;
                ui.set_focus(0);
            } else if back_to_elements {
                state.modal = Modal::Elements {
                    query: String::new(),
                };
                ui.set_focus(0);
            }
        }
    }
}

fn smart_chem_format(old: &str, mut new: String) -> String {
    if new.len() == old.len() + 1 {
        if let Some(last) = new.pop() {
            let prev = new.as_bytes().last().copied().unwrap_or(b' ');
            let capitalize = last.is_ascii_lowercase()
                && (prev == b' '
                    || prev == b'+'
                    || prev == b'('
                    || prev == b'>'
                    || prev == b'='
                    || prev.is_ascii_digit());
            new.push(if capitalize {
                last.to_ascii_uppercase()
            } else {
                last
            });
        }
    }
    new
}

fn format_ion(symbol: &str, delta_e: i8) -> String {
    match delta_e {
        0 => String::from(symbol),
        1 => format!("{}+", symbol),
        -1 => format!("{}-", symbol),
        n if n > 1 => format!("{}{}+", symbol, n),
        n => format!("{}{}-", symbol, -n),
    }
}

fn insert_token(input: &mut String, token: &str) {
    let trimmed = input.trim_end();
    if !trimmed.is_empty()
        && !trimmed.ends_with('+')
        && !trimmed.ends_with('>')
        && !trimmed.ends_with('=')
    {
        input.push_str(" + ");
    } else if !input.is_empty() && !input.ends_with(' ') {
        input.push(' ');
    }
    input.push_str(token);
}
