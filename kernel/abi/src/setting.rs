// SPDX-License-Identifier: GPL-3.0-only
/// 0 = Sombre, 1 = Clair
pub const THEME: u32 = 0;
/// 0 = Radians, 1 = Degrés, 2 = Grad
pub const ANGLE_UNIT: u32 = 1;
/// 0 = Décimal, 1 = Scientifique, 2 = Ingénieur
pub const DISPLAY_MODE: u32 = 2;
/// Nombre de chiffres significatifs (1..=14, 0 = défaut 10)
pub const PRECISION: u32 = 3;
/// 0 = Naturelle, 1 = En ligne
pub const INPUT_FORMAT: u32 = 4;
/// 0 = Réel, 1 = Algébrique (a+bi), 2 = Exponentielle (r·e^iθ)
pub const COMPLEX_FORMAT: u32 = 5;
/// 0 = Grand, 1 = Petit
pub const PYTHON_FONT: u32 = 6;
/// Language ID: 0 = Français, 1 = English, 2 = Nederlands. English until one is picked.
pub const LANGUAGE: u32 = 7;
/// Luminosité (1..=15, 0 = défaut 8)
pub const BRIGHTNESS: u32 = 8;
// 9 was exam mode, and devices may still hold a value for it: do not reuse it.
/// Dernière heure réglée : (heures << 16) | (minutes << 8) | secondes
pub const TIME: u32 = 10;
/// Minutes without a key press before the calculator goes to sleep: 0 = default 5,
/// `u32::MAX` = never. It doesn't while USB powers it.
pub const AUTO_OFF: u32 = 11;
pub const COUNT: usize = 12;
