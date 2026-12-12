// SPDX-License-Identifier: GPL-3.0-only

use crate::{Align, Font, Icon, Response, Theme, Ui};
use alloc::string::String;
use n0120_hardware::keyboard::{InputMode, Key};

pub struct Change<T>(pub Option<T>);

impl<T> Change<T> {
    pub fn on_change(self, change: impl FnOnce(T)) {
        self.0.map(change);
    }
}

impl Response {
    pub fn on_click(self, click: impl FnOnce()) {
        if self.clicked {
            click();
        }
    }
}

impl Ui {
    pub fn status_bar(&mut self, title: &str) {
        let raw_time = librecalc_abi::get_time().unwrap_or(0);
        let hours = (raw_time >> 16) & 0xFF;
        let minutes = (raw_time >> 8) & 0xFF;
        let clock = alloc::format!("{:02}:{:02}", hours, minutes);
        let status = librecalc_abi::battery().unwrap_or(0);
        let (percent, charging) = (status & 0xFF, status >> 8 & 1 != 0);
        let battery = alloc::format!("{percent}%");
        let Theme {
            secondary, accent, ..
        } = self.theme;
        self.row()
            .height(22)
            .padding(12, 3)
            .gap(4)
            .align(Align::Center)
            .show(|ui| {
                ui.text(title).font(Font::SmallStrong).color(secondary);
                ui.spacer();
                let lock = Key::AlphaLock.is_pressed(ui.held);
                let modifier = match (
                    Key::ShiftOn.is_pressed(ui.held),
                    lock || Key::AlphaOn.is_pressed(ui.held),
                ) {
                    (false, false) => "",
                    (true, false) => "shift",
                    (false, true) => "alpha",
                    (true, true) => "ALPHA",
                };
                if !modifier.is_empty() {
                    ui.text(modifier).font(Font::SmallStrong).color(accent);
                }
                if lock {
                    ui.icon(Icon::Lock).size(16).color(accent);
                }
                ui.text(&clock).font(Font::SmallStrong).color(secondary);
                ui.text("|").font(Font::SmallStrong).color(secondary);
                ui.text(&battery).font(Font::SmallStrong).color(secondary);
                let (icon, color) = match percent {
                    _ if charging => (Icon::BatteryCharging, accent),
                    0..=20 => (Icon::BatteryLow, crate::color::RED_500),
                    21..=60 => (Icon::BatteryMedium, secondary),
                    _ => (Icon::BatteryFull, secondary),
                };
                ui.icon(icon).size(16).color(color);
            });
    }

    pub fn hints(&mut self, hints: &[(&str, &str)]) {
        let Theme {
            track, secondary, ..
        } = self.theme;
        self.row()
            .padding(12, 5)
            .gap(12)
            .align(Align::Center)
            .show(|ui| {
                for &(key, action) in hints {
                    ui.row()
                        .background(track)
                        .radius(4)
                        .padding(5, 1)
                        .show(|ui| {
                            ui.text(key).font(Font::SmallStrong);
                        });
                    ui.text(action).font(Font::Small).color(secondary);
                }
            });
    }

    pub fn tabs(&mut self, labels: &[&str], selected: usize) -> Change<usize> {
        let count = labels.len();
        if count == 0 {
            return Change(None);
        }
        let mut next = selected.min(count - 1);
        for (key, step) in [(Key::Right, 1), (Key::Left, count - 1)] {
            if self.take(key) {
                next = (next + step) % count;
            }
        }
        let Theme { accent, background, surface, secondary, .. } = self.theme;
        self.row().padding(12, 4).gap(8).align(Align::Center).show(|ui| {
            for (index, label) in labels.iter().enumerate() {
                let (bg, fg) = if index == next {
                    (accent, background)
                } else {
                    (surface, secondary)
                };
                ui.row()
                    .background(bg)
                    .radius(8)
                    .padding(10, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(label).font(Font::SmallStrong).color(fg);
                    });
            }
        });
        Change((next != selected).then_some(next))
    }

    pub fn card(&mut self, title: &str, color: u16, content: impl FnOnce(&mut Ui)) {
        let surface = self.theme.surface;
        self.column()
            .focusable()
            .background(surface)
            .radius(10)
            .padding(10, 8)
            .gap(4)
            .show(|ui| {
                ui.text(title).font(Font::SmallStrong).color(color);
                content(ui);
            });
    }

    pub fn button(&mut self, label: &str) -> Response {
        self.item(|ui| {
            ui.spacer();
            ui.text(label).font(Font::BodyStrong);
            ui.spacer();
        })
    }

    pub fn list_row(&mut self, icon: Icon, label: &str, value: &str) -> Response {
        let secondary = self.theme.secondary;
        self.item(|ui| {
            ui.icon(icon);
            ui.text(label);
            ui.spacer();
            ui.text(value).color(secondary);
            ui.icon(Icon::ChevronRight).size(16).color(secondary);
        })
    }

    pub fn toggle(&mut self, label: &str, on: bool) -> Change<bool> {
        let Theme { track, accent, .. } = self.theme;
        let response = self.item(|ui| {
            ui.text(label);
            ui.spacer();
            let color = if on { accent } else { track };
            ui.row()
                .width(34)
                .height(20)
                .padding(2, 2)
                .radius(10)
                .background(color)
                .show(|ui| {
                    let left = ui.animate(if on { 100 } else { 0 }, 150);
                    ui.column().grow(left);
                    ui.column()
                        .width(16)
                        .radius(8)
                        .background(crate::color::WHITE);
                    ui.column().grow(100 - left);
                });
        });
        Change(response.clicked.then_some(!on))
    }

    pub fn slider(&mut self, label: &str, value: i16, max: i16) -> Change<i16> {
        let Theme { track, accent, .. } = self.theme;
        let response = self.item(|ui| {
            ui.text(label);
            ui.spacer();
            ui.row().width(120).align(Align::Center).show(|ui| {
                ui.column()
                    .height(4)
                    .radius(2)
                    .background(accent)
                    .grow(value);
                ui.column()
                    .width(12)
                    .height(12)
                    .radius(6)
                    .background(accent);
                ui.column()
                    .height(4)
                    .radius(2)
                    .background(track)
                    .grow(max - value);
            });
        });
        let step = i16::from(response.focused && self.take(Key::Right))
            - i16::from(response.focused && self.take(Key::Left));
        let next = (value + step).clamp(0, max);
        Change((next != value).then_some(next))
    }

    pub fn divider(&mut self) {
        let track = self.theme.track;
        self.column().height(1).background(track);
    }

    pub fn text_field(&mut self, placeholder: &str, value: &str) -> Change<String> {
        let Theme {
            secondary, accent, ..
        } = self.theme;
        let focused = self.focusables == self.focus;
        let response = self.item(|ui| {
            ui.row().gap(1).align(Align::Center).show(|ui| {
                if !value.is_empty() {
                    ui.text(value);
                }
                if focused {
                    ui.column().width(1).height(16).background(accent);
                }
                if value.is_empty() {
                    ui.text(placeholder).color(secondary);
                }
            });
        });
        let mut next = String::from(value);
        if response.focused && self.take_copy() {
            crate::shared::copy(value);
        }
        if let Some(pasted) = response.focused.then(|| self.take_paste()).flatten() {
            next.push_str(&pasted);
            return Change(Some(next));
        }
        match response.focused.then(|| self.typed(InputMode::Text)).flatten() {
            Some(typed) => next.push_str(typed),
            None if response.focused && self.take(Key::Backspace) => _ = next.pop(),
            None => return Change(None),
        }
        Change(Some(next))
    }

    /// A field for a number or an expression, typed as in the calculation app (`sin(`, `√`, `π`,
    /// `^2`): its text is what `librecalc_numeric::parse` reads. `label` is shown before it
    /// (`f(x)=`), `placeholder` while it is empty. BACKSPACE erases a whole `sin(` at once;
    /// SHIFT + BACKSPACE (or CLEAR) empties it. Copy and paste work as in `text_field`.
    pub fn math_field(&mut self, label: &str, placeholder: &str, value: &str) -> Change<String> {
        let Theme { secondary, accent, .. } = self.theme;
        let focused = self.focusables == self.focus;
        let response = self.item(|ui| {
            ui.row().gap(1).align(Align::Center).show(|ui| {
                if !label.is_empty() {
                    ui.text(label).color(secondary);
                    ui.column().width(4);
                }
                if !value.is_empty() {
                    ui.text(value);
                }
                if focused {
                    ui.column().width(1).height(16).background(accent);
                }
                if value.is_empty() && !focused {
                    ui.text(placeholder).color(secondary);
                }
            });
        });
        if !response.focused {
            return Change(None);
        }
        let mut next = String::from(value);
        if self.take_copy() {
            crate::shared::copy(value);
        }
        if let Some(pasted) = self.take_paste() {
            next.push_str(&pasted);
            return Change(Some(next));
        }
        if self.take(Key::Backspace) {
            if self.held(Key::ShiftOn) {
                next.clear();
            } else {
                let functions = ["asin(", "acos(", "atan(", "sin(", "cos(", "tan(", "ln(", "log(", "exp(", "root(", "Ans", "10^"];
                match functions.iter().find(|f| next.ends_with(*f)) {
                    Some(f) => next.truncate(next.len() - f.len()),
                    None => _ = next.pop(),
                }
            }
            return Change((next != value).then_some(next));
        }
        let mut typed = false;
        while let Some(text) = self.typed(InputMode::Math) {
            next.push_str(text);
            typed = true;
        }
        Change(typed.then_some(next))
    }

    pub fn dialog(&mut self, title: &str, message: &str, buttons: &[&str]) -> Change<usize> {
        let (secondary, mut picked) = (self.theme.secondary, None);
        let back = self.panel(Align::Center, |ui| {
            ui.text(title).font(Font::TitleStrong);
            ui.text(message).color(secondary);
            ui.grid(buttons.len() as i16).gap(8).show(|ui| {
                for (index, button) in buttons.iter().enumerate() {
                    ui.button(button).on_click(|| picked = Some(index));
                }
            });
        });
        Change(picked.or(back.then_some(0)))
    }

    pub fn menu(&mut self, title: &str, items: &[&str]) -> Change<Option<usize>> {
        let (secondary, mut picked) = (self.theme.secondary, None);
        let back = self.panel(Align::End, |ui| {
            ui.text(title).font(Font::SmallStrong).color(secondary);
            for (index, item) in items.iter().enumerate() {
                ui.item(|ui| _ = ui.text(item))
                    .on_click(|| picked = Some(Some(index)));
            }
        });
        Change(picked.or(back.then_some(None)))
    }
    fn panel(&mut self, place: Align, content: impl FnOnce(&mut Ui)) -> bool {
        let Theme { surface, track, .. } = self.theme;
        let mut back = false;
        let panel = self
            .overlay(place)
            .width(260)
            .background(surface)
            .radius(16);
        panel.padding(14, 12).gap(8).show(|ui| {
            ui.theme.surface = track;
            content(ui);
            back = ui.take(Key::Back);
        });
        self.theme.surface = surface;
        back
    }

    fn item(&mut self, content: impl FnOnce(&mut Ui)) -> Response {
        let surface = self.theme.surface;
        let row = self.row().focusable().background(surface).radius(10);
        row.padding(10, 8)
            .gap(10)
            .align(Align::Center)
            .show(content)
    }
}
