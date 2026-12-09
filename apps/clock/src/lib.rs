// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;

extern crate alloc;

use alloc::format;
use graphite_ui::{Align, Font, Icon};
use n0120_hardware::keyboard::Key;

librecalc_abi::app!("apps.clock", main, graphite_ui::app_icon(Icon::Calculator, 0), EXAM);

fn main() -> u32 {
    let mut tab = 0;
    let mut running = false;
    let mut start_us: u64 = 0;
    let mut accumulated_us: u64 = 0;

    graphite_ui::run(|ui| {
        let s = Lang::current();
        if ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
        }

        let now_us = librecalc_abi::uptime().unwrap_or(0);

        let tabs = [s.t("clock.clock"), s.t("clock.stopwatch")];
        ui.status_bar(tabs[tab]);
        ui.tabs(&tabs, tab).on_change(|next| tab = next);

        if tab == 1 && (ui.take(Key::OK) || ui.take(Key::EXE)) {
            if running {
                accumulated_us += now_us.saturating_sub(start_us);
                running = false;
            } else {
                start_us = now_us;
                running = true;
            }
        }

        let text_color = ui.theme.text;
        let secondary = ui.theme.secondary;

        ui.column().grow(1).align(Align::Center).show(|ui| {
            ui.spacer();
            match tab {
                0 => {
                    let raw = librecalc_abi::get_time().unwrap_or(0);
                    let h = ((raw >> 16) & 0xFF) as u8;
                    let m = ((raw >> 8) & 0xFF) as u8;
                    let s = (raw & 0xFF) as u8;

                    let time = format!("{h:02}:{m:02}:{s:02}");
                    ui.text(&time).font(Font::DisplayStrong).color(text_color);
                }
                _ => {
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
