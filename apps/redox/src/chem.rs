use alloc::{format, string::String, vec, vec::Vec};
use core::fmt::Write;
use librecalc_i18n::Lang;

struct Species {
    formula: String,
    atoms: Vec<(String, u32)>,
    charge: i32,
}

impl Species {
    fn count(&self, element: &str) -> u32 {
        self.atoms
            .iter()
            .filter(|(symbol, _)| symbol == element)
            .map(|(_, count)| *count)
            .sum()
    }
}

#[derive(Clone, Debug)]
pub struct HalfEquation {
    pub ox: String,
    pub red: String,
    pub equation: String,
}

#[derive(Clone, Debug)]
pub struct AnalysisResult {
    pub balanced_equation: Option<String>,
    pub pairs: Vec<HalfEquation>,
    pub spectators: Vec<String>,
}

fn gcd(mut a: i64, mut b: i64) -> i64 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Frac {
    num: i64,
    den: i64,
}

impl Frac {
    const ZERO: Self = Self { num: 0, den: 1 };
    const ONE: Self = Self { num: 1, den: 1 };

    fn new(mut num: i64, mut den: i64) -> Self {
        if den < 0 {
            num = -num;
            den = -den;
        }
        if num == 0 {
            return Self::ZERO;
        }
        let g = gcd(num, den);
        Self {
            num: num / g,
            den: den / g,
        }
    }

    fn from_int(n: i64) -> Self {
        Self { num: n, den: 1 }
    }

    fn sub(self, other: Self) -> Self {
        Self::new(
            self.num * other.den - other.num * self.den,
            self.den * other.den,
        )
    }

    fn mul(self, other: Self) -> Self {
        Self::new(self.num * other.num, self.den * other.den)
    }

    fn div(self, other: Self) -> Self {
        Self::new(self.num * other.den, self.den * other.num)
    }
}

pub fn analyze_equation(input: &str) -> Result<AnalysisResult, &'static str> {
    let (lhs_str, rhs_str) = input
        .split_once("->")
        .or_else(|| input.split_once('='))
        .ok_or_else(|| Lang::current().t("redox.missing_arrow"))?;

    let mut lhs = parse_side(lhs_str)?;
    let mut rhs = parse_side(rhs_str)?;
    if lhs.is_empty() || rhs.is_empty() {
        return Err(Lang::current().t("redox.empty_sides"));
    }

    let balanced_equation = solve_universal_balance(&lhs, &rhs);

    let mut spectators = Vec::new();
    lhs.retain(|left| {
        if let Some(j) = rhs
            .iter()
            .position(|right| right.atoms == left.atoms && right.charge == left.charge)
        {
            spectators.push(left.formula.clone());
            rhs.remove(j);
            false
        } else {
            true
        }
    });

    // Retirer solvant / milieu (H+, H2O, HO-, H3O+) de la recherche de couples principaux
    let is_medium = |sp: &Species| {
        sp.atoms
            .iter()
            .all(|(el, _)| matches!(el.as_str(), "H" | "O"))
            && matches!(
                (sp.count("H"), sp.count("O"), sp.charge),
                (1, 0, 1) | (2, 1, 0) | (1, 1, -1) | (3, 1, 1)
            )
    };
    lhs.retain(|sp| !is_medium(sp));
    rhs.retain(|sp| !is_medium(sp));

    let mut pairs = Vec::new();
    for left in &lhs {
        let key_el = main_element(left);
        if let Some(index) = rhs.iter().position(|right| main_element(right) == key_el) {
            let right = rhs.remove(index);
            pairs.push(balance_half_equation(left, &right, key_el));
        }
    }

    if balanced_equation.is_none() && pairs.is_empty() {
        return Err(Lang::current().t("redox.no_pair"));
    }

    Ok(AnalysisResult {
        balanced_equation,
        pairs,
        spectators,
    })
}

fn solve_universal_balance(lhs: &[Species], rhs: &[Species]) -> Option<String> {
    let n_lhs = lhs.len();
    let cols = n_lhs + rhs.len();
    if cols < 2 {
        return None;
    }

    let mut elements = Vec::new();
    for sp in lhs.iter().chain(rhs.iter()) {
        for (el, _) in &sp.atoms {
            if !elements.contains(&el) {
                elements.push(el);
            }
        }
    }

    let rows = elements.len() + 1;
    let mut mat = vec![vec![Frac::ZERO; cols]; rows];

    for (c, sp) in lhs.iter().chain(rhs).enumerate() {
        let sign = if c < n_lhs { 1 } else { -1 };
        for (r, el) in elements.iter().enumerate() {
            mat[r][c] = Frac::from_int(sign * sp.count(el) as i64);
        }
        mat[elements.len()][c] = Frac::from_int(sign * sp.charge as i64);
    }

    // Pivot de Gauss-Jordan
    let mut pivot_cols = Vec::new();
    for col in 0..cols {
        let pivot_row = pivot_cols.len();
        if pivot_row >= rows {
            break;
        }
        let Some(sel) = (pivot_row..rows).find(|&r| mat[r][col].num != 0) else {
            continue;
        };
        mat.swap(pivot_row, sel);
        let (before, rest) = mat.split_at_mut(pivot_row);
        let (pivot, after) = rest.split_first_mut().unwrap();
        let pivot_val = pivot[col];
        for value in &mut pivot[col..] {
            *value = value.div(pivot_val);
        }
        for row in before.iter_mut().chain(after) {
            if row[col].num != 0 {
                let factor = row[col];
                for (value, pivot_value) in row[col..].iter_mut().zip(&pivot[col..]) {
                    *value = value.sub(factor.mul(*pivot_value));
                }
            }
        }
        pivot_cols.push(col);
    }

    let mut free_cols = (0..cols).filter(|c| !pivot_cols.contains(c));
    let free = free_cols.next()?;
    if free_cols.next().is_some() {
        return None;
    }

    let mut sol = vec![Frac::ZERO; cols];
    sol[free] = Frac::ONE;
    for (r, &pcol) in pivot_cols.iter().enumerate() {
        sol[pcol] = Frac::ZERO.sub(mat[r][free]);
    }

    let mut common_den = 1i64;
    for f in &sol {
        if f.num <= 0 {
            return None;
        }
        common_den = if common_den == 0 || f.den == 0 {
            0
        } else {
            (common_den.abs() / gcd(common_den, f.den)) * f.den.abs()
        };
    }

    let mut ints: Vec<i64> = sol.iter().map(|f| f.num * (common_den / f.den)).collect();

    let overall_gcd = ints.iter().fold(0, |common, &value| {
        if common == 0 {
            value
        } else {
            gcd(common, value)
        }
    });
    if overall_gcd > 1 {
        for v in &mut ints {
            *v /= overall_gcd;
        }
    }

    let fmt_side = |species: &[Species], coeffs: &[i64]| -> String {
        format_side(
            species
                .iter()
                .zip(coeffs)
                .map(|(sp, &c)| (c, sp.formula.as_str())),
        )
    };
    Some(format!(
        "{} -> {}",
        fmt_side(lhs, &ints[..n_lhs]),
        fmt_side(rhs, &ints[n_lhs..])
    ))
}

fn format_side<'a>(terms: impl IntoIterator<Item = (i64, &'a str)>) -> String {
    let mut out = String::new();
    for (index, (coefficient, formula)) in terms.into_iter().enumerate() {
        if index > 0 {
            out.push_str(" + ");
        }
        if coefficient != 1 {
            let _ = write!(out, "{coefficient} ");
        }
        out.push_str(formula);
    }
    out
}

fn main_element(s: &Species) -> &str {
    for (el, _) in &s.atoms {
        if el != "H" && el != "O" {
            return el;
        }
    }
    if s.atoms.iter().any(|(el, _)| el == "O") {
        "O"
    } else {
        "H"
    }
}

fn balance_half_equation(left: &Species, right: &Species, key_el: &str) -> HalfEquation {
    let n_l = left.count(key_el).max(1);
    let n_r = right.count(key_el).max(1);
    let common = (n_l / gcd(i64::from(n_l), i64::from(n_r)) as u32) * n_r;
    let c_left = common / n_l;
    let c_right = common / n_r;

    // Equilibrage O avec H2O
    let o_l = left.count("O") as i32 * c_left as i32;
    let o_r = right.count("O") as i32 * c_right as i32;
    let delta_o = o_l - o_r;
    let h2o_l = if delta_o < 0 { (-delta_o) as u32 } else { 0 };
    let h2o_r = if delta_o > 0 { delta_o as u32 } else { 0 };

    // Equilibrage H avec H+
    let h_l = left.count("H") as i32 * c_left as i32 + (h2o_l as i32) * 2;
    let h_r = right.count("H") as i32 * c_right as i32 + (h2o_r as i32) * 2;
    let delta_h = h_l - h_r;
    let hp_l = if delta_h < 0 { (-delta_h) as u32 } else { 0 };
    let hp_r = if delta_h > 0 { delta_h as u32 } else { 0 };

    // Equilibrage des charges avec e-
    let q_l = left.charge * (c_left as i32) + (hp_l as i32);
    let q_r = right.charge * (c_right as i32) + (hp_r as i32);
    let delta_q = q_l - q_r;

    let (e_l, e_r, ox, red) = if delta_q >= 0 {
        (delta_q as u32, 0, &left.formula, &right.formula)
    } else {
        (0, (-delta_q) as u32, &right.formula, &left.formula)
    };

    let [lhs, rhs] = [
        (left, c_left, hp_l, h2o_l, e_l),
        (right, c_right, hp_r, h2o_r, e_r),
    ]
    .map(|(species, coefficient, hp, water, electrons)| {
        format_side(
            core::iter::once((coefficient as i64, species.formula.as_str())).chain(
                [
                    (hp as i64, "H+"),
                    (water as i64, "H2O"),
                    (electrons as i64, "e-"),
                ]
                .into_iter()
                .filter(|(count, _)| *count > 0),
            ),
        )
    });

    HalfEquation {
        ox: ox.clone(),
        red: red.clone(),
        equation: format!("{lhs} = {rhs}"),
    }
}

fn parse_side(side: &str) -> Result<Vec<Species>, &'static str> {
    let mut list = Vec::new();
    let bytes = side.as_bytes();
    let mut start = 0;

    for i in side.match_indices('+').map(|(i, _)| i).chain([side.len()]) {
        let prev = bytes[..i].last().copied().unwrap_or(b' ');
        let next = bytes.get(i + 1).copied().unwrap_or(b' ');
        if i < bytes.len()
            && (prev.is_ascii_alphabetic() || (prev.is_ascii_digit() && next == b' '))
        {
            continue;
        }
        let token = side[start..i].trim();
        if !token.is_empty() {
            list.push(parse_species(token)?);
        }
        start = i + 1;
    }
    Ok(list)
}

fn parse_species(raw: &str) -> Result<Species, &'static str> {
    let body = raw
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .trim_start_matches(' ');
    if body.is_empty() {
        return Err(Lang::current().t("redox.empty_species"));
    }

    let (formula_part, charge) = extract_charge(body);
    let atoms = parse_atoms(formula_part)?;
    if atoms.is_empty() {
        return Err(Lang::current().t("redox.invalid_formula"));
    }

    Ok(Species {
        formula: String::from(body),
        atoms,
        charge,
    })
}

fn extract_charge(s: &str) -> (&str, i32) {
    let sign = match s.as_bytes().last() {
        Some(b'+') => 1,
        Some(b'-') => -1,
        _ => return (s, 0),
    };
    let body = &s[..s.len() - 1];
    let head = body.trim_end_matches(|c: char| c.is_ascii_digit());
    if head.len() != body.len() {
        let magnitude = body[head.len()..].parse::<i32>().unwrap_or(0);
        if let Some(formula) = head.strip_suffix('^') {
            return (formula, sign * magnitude);
        }
        if head.ends_with(|c: char| c.is_ascii_lowercase()) {
            return (head, sign * magnitude);
        }
    }
    (body.strip_suffix('^').unwrap_or(body), sign)
}

fn parse_atoms(formula: &str) -> Result<Vec<(String, u32)>, &'static str> {
    let mut atoms: Vec<(String, u32)> = Vec::new();
    let b = formula.as_bytes();
    let mut i = 0;

    while i < b.len() {
        let grouped = b[i] == b'(';
        let part = if grouped {
            let mut depth = 1;
            let start = i + 1;
            i += 1;
            while i < b.len() && depth > 0 {
                if b[i] == b'(' {
                    depth += 1;
                } else if b[i] == b')' {
                    depth -= 1;
                }
                i += 1;
            }
            if depth != 0 {
                return Err(Lang::current().t("redox.unclosed"));
            }
            &formula[start..i - 1]
        } else if b[i].is_ascii_uppercase() {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_lowercase() {
                i += 1;
            }
            &formula[start..i]
        } else {
            return Err(Lang::current().t("redox.unknown_symbol"));
        };
        let mut count = 0u32;
        while i < b.len() && b[i].is_ascii_digit() {
            count = count * 10 + (b[i] - b'0') as u32;
            i += 1;
        }
        let count = count.max(1);
        if grouped {
            for (element, inner_count) in parse_atoms(part)? {
                add_atom(&mut atoms, &element, inner_count * count);
            }
        } else {
            add_atom(&mut atoms, part, count);
        }
    }
    Ok(atoms)
}

fn add_atom(atoms: &mut Vec<(String, u32)>, sym: &str, count: u32) {
    if let Some((_, existing)) = atoms.iter_mut().find(|(e, _)| e == sym) {
        *existing += count;
    } else {
        atoms.push((String::from(sym), count));
    }
}
