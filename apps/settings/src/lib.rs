// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use librecalc_i18n::Lang;
use n0120_hardware::keyboard::Key;

extern crate alloc;

use alloc::format;
use alloc::string::ToString;
use graphite_ui::{Align, Font, Icon, Ui};
use librecalc_abi::setting;

librecalc_abi::app!("apps.settings", main, 1, EXAM);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Precision,
    Time,
    Exam,
    About,
    Contributors,
}

fn read_u32(key: u32, default: u32) -> u32 {
    librecalc_abi::setting(key).unwrap_or(default)
}

fn get_precision() -> u32 {
    let raw = read_u32(setting::PRECISION, 10);
    if (1..=14).contains(&raw) { raw } else { 10 }
}

fn get_brightness() -> i16 {
    let raw = read_u32(setting::BRIGHTNESS, 8);
    if raw == 0 { 8 } else { (raw.min(15)) as i16 }
}

fn choice(ui: &mut Ui, key: u32, title: &str, options: &[&str]) {
    let index = read_u32(key, 0) as usize % options.len();
    if ui
        .list_row(Icon::CircleDashed, title, options[index])
        .clicked
    {
        let _ = librecalc_abi::set_setting(key, ((index + 1) % options.len()) as u32);
    }
}

struct Contributor {
    github: &'static str,
    role: &'static str,
    avatar: &'static [u8],
}

const CONTRIBUTORS: &[Contributor] = &[
    Contributor {
        github: "@andr3i1010",
        role: "Dev",
        avatar: include_bytes!("img/andr3i1010.rgb565"),
    },
    Contributor {
        github: "@InformatiquePro",
        role: "Dev",
        avatar: include_bytes!("img/ipro.rgb565"),
    },
];

fn main() -> u32 {
    let mut page = Page::Main;
    let mut precision_input = format!("{}", get_precision());
    let mut precision_error = false;
    let mut confirm_exam = false;

    graphite_ui::run(|ui| {
        let lang = Lang::current();
        let s = lang;

        // Quitte l'application sur pression de la touche Home
        if page == Page::Main && ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
        }

        if page != Page::Main && ui.take(Key::Back) {
            page = if page == Page::Contributors {
                Page::About
            } else {
                Page::Main
            };
            precision_error = false;
        }

        let exam_active = read_u32(setting::EXAM_MODE, 0) == 1;
        let now_ms = librecalc_abi::uptime().unwrap_or(0) / 1_000;
        let led_on = exam_active && ((now_ms / 400) % 2 == 0);

        let title = match page {
            Page::Main => s.t("settings.title"),
            Page::Precision => s.t("settings.precision_title"),
            Page::Time => s.t("settings.set_time"),
            Page::Exam => s.t("settings.exam_mode"),
            Page::About => s.t("settings.about"),
            Page::Contributors => s.t("settings.contributors"),
        };
        ui.status_bar(title);

        let surface = ui.theme.surface;
        let secondary = ui.theme.secondary;
        let accent = ui.theme.accent;
        let danger = 0xF800u16;

        ui.column()
            .scroll()
            .grow(1)
            .padding(10, 6)
            .gap(6)
            .show(|ui| {
                match page {
                    Page::Main => {
                        choice(
                            ui,
                            setting::ANGLE_UNIT,
                            s.t("settings.angle_unit"),
                            &[
                                s.t("settings.radians"),
                                s.t("settings.degrees"),
                                s.t("settings.gradians"),
                            ],
                        );

                        choice(
                            ui,
                            setting::DISPLAY_MODE,
                            s.t("settings.result_format"),
                            &[
                                s.t("settings.decimal"),
                                s.t("settings.scientific"),
                                s.t("settings.engineering"),
                            ],
                        );

                        // 3. Chiffres significatifs (1..=14)
                        let prec_val = format!("{}", get_precision());
                        if ui
                            .list_row(Icon::CircleDashed, s.t("settings.precision"), &prec_val)
                            .clicked
                        {
                            precision_input = get_precision().to_string();
                            precision_error = false;
                            page = Page::Precision;
                        }

                        choice(
                            ui,
                            setting::INPUT_FORMAT,
                            s.t("settings.input_format"),
                            &[s.t("settings.natural"), s.t("settings.linear")],
                        );

                        choice(
                            ui,
                            setting::COMPLEX_FORMAT,
                            s.t("settings.complex_format"),
                            &[
                                s.t("settings.real"),
                                s.t("settings.cartesian"),
                                s.t("settings.polar"),
                            ],
                        );

                        // 6. Thème clair / sombre
                        let light = librecalc_abi::setting(setting::THEME) == Ok(1);
                        ui.toggle(s.t("settings.light_theme"), light)
                            .on_change(|light| {
                                let _ = librecalc_abi::set_setting(setting::THEME, light.into());
                            });

                        // 7. Luminosité (Slider)
                        let bright = get_brightness();
                        ui.slider(s.t("settings.brightness"), bright, 15)
                            .on_change(|new_val| {
                                let clamped = new_val.clamp(1, 15) as u32;
                                let _ = librecalc_abi::set_setting(setting::BRIGHTNESS, clamped);
                            });

                        choice(
                            ui,
                            setting::PYTHON_FONT,
                            s.t("settings.python_font"),
                            &[s.t("settings.large"), s.t("settings.small")],
                        );

                        // 9. Langue
                        if ui
                            .list_row(
                                Icon::CircleDashed,
                                s.t("settings.language"),
                                lang.native_name(),
                            )
                            .clicked
                        {
                            let _ = lang.next().save();
                        }

                        // Heure (RTC)
                        let raw_time = librecalc_abi::get_time().unwrap_or(0);
                        let cur_h = (raw_time >> 16) & 0xFF;
                        let cur_m = (raw_time >> 8) & 0xFF;
                        let time_str = format!("{:02}:{:02}", cur_h, cur_m);
                        if ui
                            .list_row(Icon::CircleDashed, s.t("settings.time"), &time_str)
                            .clicked
                        {
                            page = Page::Time;
                        }

                        // 10. Mode examen
                        let exam_status = if exam_active {
                            s.t("settings.exam_on")
                        } else {
                            s.t("settings.exam_off")
                        };
                        if ui
                            .list_row(Icon::CircleDashed, s.t("settings.exam_mode"), exam_status)
                            .clicked
                        {
                            page = Page::Exam;
                        }

                        // 11. À propos
                        if ui
                            .list_row(Icon::CircleDashed, s.t("settings.about"), "LibreCalc")
                            .clicked
                        {
                            page = Page::About;
                        }

                        if ui.button(s.t("settings.power_off")).clicked {
                            let _ = librecalc_abi::power_off();
                        }
                    }

                    Page::Precision => {
                        ui.text(s.t("settings.precision_prompt")).font(Font::Body);

                        ui.text_field("1..14", &precision_input)
                            .on_change(|new_text| {
                                precision_input = new_text;
                                precision_error = false;
                            });

                        if precision_error {
                            ui.text(s.t("settings.precision_invalid"))
                                .font(Font::Small)
                                .color(danger);
                        }

                        if ui.button(s.t("settings.confirm")).clicked {
                            match precision_input
                                .trim()
                                .parse::<i32>()
                                .ok()
                                .filter(|value| (1..=14).contains(value))
                            {
                                Some(valid) => {
                                    let _ = librecalc_abi::set_setting(
                                        setting::PRECISION,
                                        valid as u32,
                                    );
                                    page = Page::Main;
                                }
                                None => {
                                    precision_error = true;
                                }
                            }
                        }

                        if ui.button(s.t("settings.cancel")).clicked {
                            precision_error = false;
                            page = Page::Main;
                        }
                    }

                    Page::Time => {
                        let raw_time = librecalc_abi::get_time().unwrap_or(0);
                        let h = (raw_time >> 16) & 0xFF;
                        let m = (raw_time >> 8) & 0xFF;
                        let sec = raw_time & 0xFF;
                        let full_time = format!("{:02}:{:02}:{:02}", h, m, sec);

                        // Carte d'affichage de l'heure actuelle
                        ui.row()
                            .background(surface)
                            .radius(10)
                            .padding(12, 8)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(s.t("settings.current_time"))
                                    .font(Font::BodyStrong)
                                    .grow(1);
                                ui.text(&full_time).font(Font::BodyStrong).color(accent);
                            });

                        for buttons in [
                            [("- 1 h", (h + 23) % 24, m), ("+ 1 h", (h + 1) % 24, m)],
                            [
                                ("- 10 min", h, (m + 50) % 60),
                                ("+ 10 min", h, (m + 10) % 60),
                            ],
                            [("- 1 min", h, (m + 59) % 60), ("+ 1 min", h, (m + 1) % 60)],
                        ] {
                            ui.row().gap(6).show(|ui| {
                                for (label, hours, minutes) in buttons {
                                    ui.column().grow(1).show(|ui| {
                                        if ui.button(label).clicked {
                                            let _ = librecalc_abi::set_time(hours, minutes, 0);
                                        }
                                    });
                                }
                            });
                        }

                        if ui.button(s.t("settings.back")).clicked {
                            page = Page::Main;
                        }
                    }

                    Page::Exam => {
                        ui.row()
                            .background(surface)
                            .radius(10)
                            .padding(10, 8)
                            .gap(10)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.column()
                                    .width(14)
                                    .height(14)
                                    .radius(7)
                                    .background(if led_on { danger } else { secondary })
                                    .show(|_| {});
                                ui.text(if exam_active {
                                    s.t("settings.exam_led_on")
                                } else {
                                    s.t("settings.exam_led_off")
                                })
                                .font(Font::BodyStrong)
                                .grow(1);
                            });

                        ui.text(if exam_active {
                            s.t("settings.exam_leave_hint")
                        } else {
                            s.t("settings.exam_enter_hint")
                        })
                        .font(Font::Small)
                        .color(secondary);

                        if !exam_active && ui.button(s.t("settings.enable_exam")).clicked {
                            confirm_exam = true;
                        }

                        if ui.button(s.t("settings.back")).clicked {
                            page = Page::Main;
                        }
                    }

                    Page::About => {
                        // Bouton Contributors
                        if ui
                            .list_row(
                                Icon::CircleDashed,
                                s.t("settings.contributors"),
                                &format!("{}", CONTRIBUTORS.len()),
                            )
                            .clicked
                        {
                            page = Page::Contributors;
                        }

                        let mut os_buf = [0u8; 32];
                        let mut abi_buf = [0u8; 32];
                        let os_ver = librecalc_abi::os_version(&mut os_buf).unwrap_or("0.1.0");
                        let abi_ver = librecalc_abi::abi_version(&mut abi_buf).unwrap_or("1.0.0");

                        let bat_raw = librecalc_abi::battery().unwrap_or(0);
                        let bat_pct = bat_raw & 0xFF;
                        let charging = (bat_raw >> 8) != 0;
                        let bat_str = if charging {
                            format!("{bat_pct}% +")
                        } else {
                            format!("{bat_pct}%")
                        };

                        let uptime_s = librecalc_abi::uptime().unwrap_or(0) / 1_000_000;
                        let uptime_str = format!("{}m {}s", uptime_s / 60, uptime_s % 60);

                        let rows = [
                            ("LibreCalc OS", os_ver),
                            ("ABI", abi_ver),
                            (s.t("settings.hardware"), "NumWorks N0120"),
                            (s.t("settings.battery"), &bat_str),
                            (s.t("settings.uptime"), &uptime_str),
                        ];

                        for (k, v) in rows {
                            ui.row()
                                .background(surface)
                                .radius(8)
                                .padding(10, 6)
                                .align(Align::Center)
                                .show(|ui| {
                                    ui.text(k).font(Font::BodyStrong).grow(1);
                                    ui.text(v).font(Font::Body).color(accent);
                                });
                        }

                        if ui.button(s.t("settings.back")).clicked {
                            page = Page::Main;
                        }
                    }

                    Page::Contributors => {
                        for contrib in CONTRIBUTORS {
                            ui.row()
                                .background(surface)
                                .radius(10)
                                .padding(10, 8)
                                .gap(10)
                                .align(Align::Center)
                                .show(|ui| {
                                    ui.image(contrib.avatar, 32, 32).radius(16);
                                    ui.column().grow(1).gap(2).show(|ui| {
                                        ui.text(contrib.github)
                                            .font(Font::BodyStrong)
                                            .color(accent);
                                        ui.text(contrib.role).font(Font::Small).color(secondary);
                                    });
                                });
                        }

                        if ui.button(s.t("settings.back")).clicked {
                            page = Page::About;
                        }
                    }
                }
            });

        if confirm_exam {
            let message = s.t("settings.exam_confirm_message");
            let buttons = [s.t("settings.cancel"), s.t("settings.enable")];
            ui.dialog(s.t("settings.exam_confirm_title"), message, &buttons)
                .on_change(|picked| {
                    confirm_exam = false;
                    if picked == 1 {
                        let _ = librecalc_abi::enter_exam();
                    }
                });
        }
    })
}
