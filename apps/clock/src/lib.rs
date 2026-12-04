// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

extern crate alloc;

use alloc::format;
use graphite_ui::{Align, Font};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!("apps.clock", main, 1, EXAM);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Clock,
    Stopwatch,
}

fn main() -> u32 {
    let mut tab = Tab::Clock;
    let mut running = false;
    let mut start_us: u64 = 0;
    let mut accumulated_us: u64 = 0;

    graphite_ui::run(|ui| {
        let s = Lang::current();
        // Quitte complètement l'application avec exit(0) sur la touche Home
        if ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
        }

        // Navigation entre Horloge et Chronomètre avec Gauche / Droite
        if ui.take(Key::Right) {
            tab = match tab {
                Tab::Clock => Tab::Stopwatch,
                Tab::Stopwatch => Tab::Clock,
            };
        }
        if ui.take(Key::Left) {
            tab = match tab {
                Tab::Clock => Tab::Stopwatch,
                Tab::Stopwatch => Tab::Clock,
            };
        }

        let now_us = librecalc_abi::uptime().unwrap_or(0);

        if tab == Tab::Stopwatch {
            if ui.take(Key::OK) || ui.take(Key::EXE) {
                if running {
                    accumulated_us += now_us.saturating_sub(start_us);
                    running = false;
                } else {
                    start_us = now_us;
                    running = true;
                }
            }
            if ui.take(Key::Back) {
                running = false;
                accumulated_us = 0;
                start_us = now_us;
            }
        }

        let title = match tab {
            Tab::Clock => s.t("clock.clock"),
            Tab::Stopwatch => s.t("clock.stopwatch"),
        };
        ui.status_bar(title);

        let theme_surface = ui.theme.surface;
        let text_color = ui.theme.text;
        let secondary = ui.theme.secondary;
        let accent = ui.theme.accent;

        // Barre d'onglets en haut
        ui.row()
            .padding(12, 4)
            .gap(8)
            .align(Align::Center)
            .show(|ui| {
                let (c_bg, c_fg) = if tab == Tab::Clock {
                    (accent, ui.theme.background)
                } else {
                    (theme_surface, secondary)
                };
                ui.row()
                    .background(c_bg)
                    .radius(8)
                    .padding(10, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(s.t("clock.clock"))
                            .font(Font::SmallStrong)
                            .color(c_fg);
                    });

                let (s_bg, s_fg) = if tab == Tab::Stopwatch {
                    (accent, ui.theme.background)
                } else {
                    (theme_surface, secondary)
                };
                ui.row()
                    .background(s_bg)
                    .radius(8)
                    .padding(10, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(s.t("clock.stopwatch"))
                            .font(Font::SmallStrong)
                            .color(s_fg);
                    });
            });

        // Heure et chronomètre centrés
        ui.column().grow(1).align(Align::Center).show(|ui| {
            ui.spacer();
            match tab {
                Tab::Clock => {
                    let raw = librecalc_abi::get_time().unwrap_or(0);
                    let h = ((raw >> 16) & 0xFF) as u8;
                    let m = ((raw >> 8) & 0xFF) as u8;
                    let s = (raw & 0xFF) as u8;

                    let time = format!("{h:02}:{m:02}:{s:02}");
                    ui.text(&time).font(Font::DisplayStrong).color(text_color);
                }
                Tab::Stopwatch => {
                    let total_us = if running {
                        accumulated_us + now_us.saturating_sub(start_us)
                    } else {
                        accumulated_us
                    };
                    let total_hundredths = total_us / 10_000;
                    let hundredths = (total_hundredths % 100) as u8;
                    let total_secs = total_hundredths / 100;
                    let secs = (total_secs % 60) as u8;
                    let mins = ((total_secs / 60) % 100) as u8;

                    if running {
                        ui.repaint_after(20);
                    }

                    let time = format!("{mins:02}:{secs:02}.{hundredths:02}");
                    ui.text(&time).font(Font::DisplayStrong).color(text_color);

                    ui.column().height(10).show(|_| {});
                    let state_label = if running {
                        s.t("clock.running")
                    } else if total_us > 0 {
                        s.t("clock.paused")
                    } else {
                        s.t("clock.ready")
                    };
                    ui.text(state_label)
                        .font(Font::SmallStrong)
                        .color(secondary);
                }
            }
            ui.spacer();
        });
    })
}
