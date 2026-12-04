// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

mod data;

use core::fmt::{self, Write};
use data::{ELEMENTS, Element, Family, unpack};
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!(
    "apps.elements",
    main,
    graphite_ui::app_icon(Icon::CircleDashed, SKY_500),
    EXAM
);

struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackBuf<N> {
    const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let n = bytes.len().min(avail);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

struct State {
    selected: usize,
    details: bool,
}

fn family_color(family: Family) -> u16 {
    match family {
        Family::NonMetal => EMERALD_600,
        Family::NobleGas => VIOLET_500,
        Family::AlkaliMetal => ROSE_500,
        Family::AlkalineEarth => AMBER_600,
        Family::Metalloid => SKY_500,
        Family::Halogen => BLUE_500,
        Family::PostTransition => SKY_800,
        Family::TransitionMetal => NEUTRAL_600,
        Family::Lanthanide => SKY_400,
        Family::Actinide => NEUTRAL_500,
    }
}

fn find_by_pos(row: u8, col: u8) -> Option<usize> {
    ELEMENTS
        .iter()
        .position(|el| el.row == row && el.col == col)
}

fn move_selection(selected: usize, d_row: i8, d_col: i8) -> usize {
    let cur = &ELEMENTS[selected];
    let mut r = cur.row as i8;
    let mut c = cur.col as i8;

    if d_col != 0 {
        for _ in 0..18 {
            c = (c + d_col).rem_euclid(18);
            if let Some(idx) = find_by_pos(r as u8, c as u8) {
                return idx;
            }
        }
    }

    if d_row != 0 {
        for _ in 0..9 {
            r = (r + d_row).rem_euclid(9);
            if let Some(idx) = find_by_pos(r as u8, c as u8) {
                return idx;
            }
            for offset in 1..18 {
                if c - offset >= 0 {
                    if let Some(idx) = find_by_pos(r as u8, (c - offset) as u8) {
                        return idx;
                    }
                }
                if c + offset < 18 {
                    if let Some(idx) = find_by_pos(r as u8, (c + offset) as u8) {
                        return idx;
                    }
                }
            }
        }
    }

    selected
}

fn main() -> u32 {
    let mut state = State {
        selected: 0,
        details: false,
    };
    graphite_ui::run(|ui| render(ui, &mut state))
}

fn render(ui: &mut Ui, state: &mut State) {
    if ui.pressed(Key::Back) && !state.details {
        let _ = librecalc_abi::exit(0);
    }

    if state.details {
        if ui.pressed(Key::Back) {
            state.details = false;
            ui.transition(false);
            return;
        }
        if ui.pressed(Key::Left) {
            state.selected = if state.selected == 0 {
                ELEMENTS.len() - 1
            } else {
                state.selected - 1
            };
        } else if ui.pressed(Key::Right) {
            state.selected = (state.selected + 1) % ELEMENTS.len();
        }
        render_details(ui, &ELEMENTS[state.selected]);
    } else {
        if ui.pressed(Key::Back) {
            ui.exit(0);
            return;
        }
        if ui.pressed(Key::Left) {
            state.selected = move_selection(state.selected, 0, -1);
        } else if ui.pressed(Key::Right) {
            state.selected = move_selection(state.selected, 0, 1);
        } else if ui.pressed(Key::Up) {
            state.selected = move_selection(state.selected, -1, 0);
        } else if ui.pressed(Key::Down) {
            state.selected = move_selection(state.selected, 1, 0);
        } else if ui.pressed(Key::OK) || ui.pressed(Key::EXE) {
            state.details = true;
            ui.transition(true);
            return;
        }
        render_table(ui, state);
    }
}

fn render_table(ui: &mut Ui, state: &mut State) {
    let s = Lang::current();
    let el = &ELEMENTS[state.selected];
    let mut header = StackBuf::<64>::new();
    let _ = write!(
        header,
        "Z={} {} ({}) - {} g/mol",
        el.z,
        s.list("chemistry.element_names")[usize::from(el.z) - 1],
        unpack(&el.symbol),
        unpack(&el.molar_mass)
    );
    ui.status_bar(header.as_str());

    ui.column().grow(1).padding(4, 2).gap(1).show(|ui| {
        for r in 0..9u8 {
            ui.row().gap(1).show(|ui| {
                for c in 0..18u8 {
                    if let Some(idx) = find_by_pos(r, c) {
                        let item = &ELEMENTS[idx];
                        let is_sel = idx == state.selected;
                        let bg = if is_sel {
                            WHITE
                        } else {
                            family_color(item.family)
                        };
                        let fg = if is_sel { BLACK } else { WHITE };
                        ui.column()
                            .width(16)
                            .height(18)
                            .background(bg)
                            .radius(2)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(unpack(&item.symbol)).color(fg).font(Font::Small);
                            });
                    } else {
                        let placeholder = if (r == 5 || r == 6) && c == 2 {
                            "*"
                        } else {
                            ""
                        };
                        ui.column()
                            .width(16)
                            .height(18)
                            .align(Align::Center)
                            .show(|ui| {
                                if !placeholder.is_empty() {
                                    ui.text(placeholder).color(NEUTRAL_400).font(Font::Small);
                                }
                            });
                    }
                }
            });
        }

        ui.row()
            .padding(2, 1)
            .gap(6)
            .align(Align::Center)
            .show(|ui| {
                ui.text(s.list("elements.families")[el.family as usize])
                    .color(SKY_400)
                    .font(Font::Small);
                ui.spacer();
                ui.text(s.t("elements.table_hint"))
                    .color(NEUTRAL_400)
                    .font(Font::Small);
            });
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    let (surface, secondary) = (ui.theme.surface, ui.theme.secondary);
    ui.row()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(10)
        .align(Align::Center)
        .show(|ui| {
            ui.text(label);
            ui.spacer();
            ui.text(value).color(secondary);
        });
}

fn render_details(ui: &mut Ui, el: &Element) {
    let s = Lang::current();
    let mut title = StackBuf::<64>::new();
    let _ = write!(
        title,
        "{} ({}) - Z={}",
        s.list("chemistry.element_names")[usize::from(el.z) - 1],
        unpack(&el.symbol),
        el.z
    );
    ui.status_bar(title.as_str());

    let mut buf = StackBuf::<48>::new();

    ui.column()
        .scroll()
        .grow(1)
        .padding(8, 4)
        .gap(4)
        .show(|ui| {
            buf.len = 0;
            let _ = write!(buf, "{}", el.z);
            info_row(ui, s.t("elements.atomic_number"), buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{}", el.a);
            info_row(ui, s.t("elements.mass_number"), buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{} g.mol⁻¹", unpack(&el.molar_mass));
            info_row(ui, s.t("elements.molar_mass"), buf.as_str());

            info_row(ui, s.t("elements.configuration"), unpack(&el.config));
            info_row(
                ui,
                s.t("elements.electronegativity"),
                unpack(&el.electronegativity),
            );
            info_row(
                ui,
                s.t("elements.family"),
                s.list("elements.families")[el.family as usize],
            );
            info_row(ui, s.t("elements.radius"), unpack(&el.radius));
            info_row(
                ui,
                s.t("elements.state"),
                s.list("elements.states")[el.state as usize],
            );
            info_row(ui, s.t("elements.melting"), unpack(&el.t_fus));
            info_row(ui, s.t("elements.boiling"), unpack(&el.t_ebu));

            buf.len = 0;
            let _ = write!(buf, "{} g.cm⁻³", unpack(&el.density));
            info_row(ui, s.t("elements.density"), buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{} J.mol⁻¹", unpack(&el.e_ea));
            info_row(ui, s.t("elements.electron_affinity"), buf.as_str());

            info_row(ui, s.t("elements.ionisation"), unpack(&el.e_i));

            ui.divider();
            ui.column().padding(4, 4).show(|ui| {
                ui.text(s.t("elements.conditions"))
                    .color(NEUTRAL_400)
                    .font(Font::Small);
                ui.text(s.t("elements.conditions_note"))
                    .color(NEUTRAL_400)
                    .font(Font::Small);
            });
        });
}
