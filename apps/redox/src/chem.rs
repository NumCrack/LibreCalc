use alloc::{format, string::String, vec, vec::Vec};
use librecalc_i18n::Lang;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Species {
    pub coeff: u32,
    pub formula: String,
    pub atoms: Vec<(String, u32)>,
    pub charge: i32,
}

#[derive(Clone, Debug)]
pub struct HalfEquation {
    pub ox: String,
    pub red: String,
    pub equation: String,
}

#[derive(Clone, Debug)]
pub struct AnalysisResult {
    pub pairs: Vec<HalfEquation>,
    pub spectators: Vec<String>,
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    a.max(1)
}

fn lcm(a: u32, b: u32) -> u32 {
    (a / gcd(a, b)) * b
}

pub fn analyze_equation(input: &str) -> Result<AnalysisResult, &'static str> {
    let (lhs_str, rhs_str) = if let Some(pos) = input.find("->") {
        (&input[..pos], &input[pos + 2..])
    } else if let Some(pos) = input.find('=') {
        (&input[..pos], &input[pos + 1..])
    } else {
        return Err(Lang::current().t("redox.missing_arrow"));
    };

    let mut lhs = parse_side(lhs_str)?;
    let mut rhs = parse_side(rhs_str)?;
    if lhs.is_empty() || rhs.is_empty() {
        return Err(Lang::current().t("redox.empty_sides"));
    }

    // 1. Detection des especes spectatrices
    let mut spectators = Vec::new();
    let mut i = 0;
    while i < lhs.len() {
        if let Some(j) = rhs
            .iter()
            .position(|r| r.atoms == lhs[i].atoms && r.charge == lhs[i].charge)
        {
            spectators.push(lhs[i].formula.clone());
            lhs.remove(i);
            rhs.remove(j);
        } else {
            i += 1;
        }
    }

    // Retirer solvant / milieu (H+, H2O, HO-, H3O+) de la recherche de couples principaux
    let is_medium = |s: &Species| -> bool {
        let mut h = 0;
        let mut o = 0;
        for (el, cnt) in &s.atoms {
            if el == "H" {
                h += *cnt;
            } else if el == "O" {
                o += *cnt;
            } else {
                return false;
            }
        }
        (h == 1 && o == 0 && s.charge == 1)       // H+
        || (h == 2 && o == 1 && s.charge == 0)  // H2O
        || (h == 1 && o == 1 && s.charge == -1) // HO-
        || (h == 3 && o == 1 && s.charge == 1) // H3O+
    };

    let active_lhs: Vec<Species> = lhs.into_iter().filter(|s| !is_medium(s)).collect();
    let active_rhs: Vec<Species> = rhs.into_iter().filter(|s| !is_medium(s)).collect();

    // 2. Association par element caracteristique
    let mut pairs = Vec::new();
    let mut used_rhs = vec![false; active_rhs.len()];

    for left in &active_lhs {
        let key_el = main_element(left);
        if let Some((idx, right)) = active_rhs
            .iter()
            .enumerate()
            .find(|(idx, r)| !used_rhs[*idx] && main_element(r) == key_el)
        {
            used_rhs[idx] = true;
            pairs.push(balance_half_equation(left, right, &key_el)?);
        }
    }

    if pairs.is_empty() {
        return Err(Lang::current().t("redox.no_pair"));
    }

    Ok(AnalysisResult { pairs, spectators })
}

fn main_element(s: &Species) -> String {
    for (el, _) in &s.atoms {
        if el != "H" && el != "O" {
            return el.clone();
        }
    }
    if s.atoms.iter().any(|(el, _)| el == "O") {
        String::from("O")
    } else {
        String::from("H")
    }
}

fn balance_half_equation(
    left: &Species,
    right: &Species,
    key_el: &str,
) -> Result<HalfEquation, &'static str> {
    let count_el = |s: &Species, target: &str| -> u32 {
        s.atoms
            .iter()
            .filter(|(e, _)| e == target)
            .map(|(_, c)| *c)
            .sum()
    };

    let n_l = count_el(left, key_el).max(1);
    let n_r = count_el(right, key_el).max(1);
    let common = lcm(n_l, n_r);
    let c_left = common / n_l;
    let c_right = common / n_r;

    // Equilibrage O avec H2O
    let o_l = count_el(left, "O") as i32 * c_left as i32;
    let o_r = count_el(right, "O") as i32 * c_right as i32;
    let delta_o = o_l - o_r; // > 0 => ajouter H2O a droite
    let h2o_l = if delta_o < 0 { (-delta_o) as u32 } else { 0 };
    let h2o_r = if delta_o > 0 { delta_o as u32 } else { 0 };

    // Equilibrage H avec H+
    let h_l = count_el(left, "H") as i32 * c_left as i32 + (h2o_l as i32) * 2;
    let h_r = count_el(right, "H") as i32 * c_right as i32 + (h2o_r as i32) * 2;
    let delta_h = h_l - h_r; // > 0 => ajouter H+ a droite
    let hp_l = if delta_h < 0 { (-delta_h) as u32 } else { 0 };
    let hp_r = if delta_h > 0 { delta_h as u32 } else { 0 };

    // Equilibrage des charges avec e-
    let q_l = left.charge * (c_left as i32) + (hp_l as i32);
    let q_r = right.charge * (c_right as i32) + (hp_r as i32);
    let delta_q = q_l - q_r; // > 0 => ajouter e- a gauche (left est l'oxydant)

    let (e_l, e_r, ox, red) = if delta_q >= 0 {
        (
            delta_q as u32,
            0,
            left.formula.clone(),
            right.formula.clone(),
        )
    } else {
        (
            0,
            (-delta_q) as u32,
            right.formula.clone(),
            left.formula.clone(),
        )
    };

    let fmt_term = |coeff: u32, name: &str| -> String {
        if coeff == 1 {
            String::from(name)
        } else {
            format!("{} {}", coeff, name)
        }
    };

    let mut lhs_terms = Vec::new();
    lhs_terms.push(fmt_term(c_left, &left.formula));
    if hp_l > 0 {
        lhs_terms.push(fmt_term(hp_l, "H+"));
    }
    if h2o_l > 0 {
        lhs_terms.push(fmt_term(h2o_l, "H2O"));
    }
    if e_l > 0 {
        lhs_terms.push(fmt_term(e_l, "e-"));
    }

    let mut rhs_terms = Vec::new();
    rhs_terms.push(fmt_term(c_right, &right.formula));
    if hp_r > 0 {
        rhs_terms.push(fmt_term(hp_r, "H+"));
    }
    if h2o_r > 0 {
        rhs_terms.push(fmt_term(h2o_r, "H2O"));
    }
    if e_r > 0 {
        rhs_terms.push(fmt_term(e_r, "e-"));
    }

    Ok(HalfEquation {
        ox,
        red,
        equation: format!("{} = {}", lhs_terms.join(" + "), rhs_terms.join(" + ")),
    })
}

fn parse_side(side: &str) -> Result<Vec<Species>, &'static str> {
    let mut list = Vec::new();
    let bytes = side.as_bytes();
    let mut start = 0;

    // Decoupe sur '+' uniquement lorsqu'il est suivi d'un espace ou d'une nouvelle espece (pas une charge comme Fe2+)
    for i in 0..bytes.len() {
        if bytes[i] == b'+' {
            let prev = if i > 0 { bytes[i - 1] } else { b' ' };
            let next = if i + 1 < bytes.len() {
                bytes[i + 1]
            } else {
                b' '
            };
            let is_charge = prev.is_ascii_alphabetic() || (prev.is_ascii_digit() && next == b' ');
            if !is_charge {
                let token = side[start..i].trim();
                if !token.is_empty() {
                    list.push(parse_species(token)?);
                }
                start = i + 1;
            }
        }
    }
    let last = side[start..].trim();
    if !last.is_empty() {
        list.push(parse_species(last)?);
    }
    Ok(list)
}

fn parse_species(raw: &str) -> Result<Species, &'static str> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    let mut idx = 0;

    // Coefficient initial eventuel (ex: "5 Fe2+" ou "5Fe2+")
    let mut coeff = 0u32;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        coeff = coeff * 10 + (bytes[idx] - b'0') as u32;
        idx += 1;
    }
    if coeff == 0 {
        coeff = 1;
    }
    while idx < bytes.len() && bytes[idx] == b' ' {
        idx += 1;
    }

    let body = &s[idx..];
    if body.is_empty() {
        return Err(Lang::current().t("redox.empty_species"));
    }

    // Extraction de la charge en fin de formule (ex: ^2+, 2+, +, 2-, -)
    let (formula_part, charge) = extract_charge(body);
    let atoms = parse_atoms(formula_part)?;
    if atoms.is_empty() {
        return Err(Lang::current().t("redox.invalid_formula"));
    }

    Ok(Species {
        coeff,
        formula: String::from(body),
        atoms,
        charge,
    })
}

fn extract_charge(s: &str) -> (&str, i32) {
    let b = s.as_bytes();
    let len = b.len();
    if len == 0 {
        return (s, 0);
    }
    let sign = match b[len - 1] {
        b'+' => 1,
        b'-' => -1,
        _ => return (s, 0),
    };
    let mut i = len - 1;
    let mut mag = 0i32;
    let mut has_digits = false;
    while i > 0 && b[i - 1].is_ascii_digit() {
        i -= 1;
        has_digits = true;
    }
    if has_digits {
        if let Ok(val) = s[i..len - 1].parse::<i32>() {
            mag = val;
        }
        if i > 0 && b[i - 1] == b'^' {
            return (&s[..i - 1], sign * mag);
        }
        // Verifier si le chiffre etait une charge (ex: Fe2+) ou un indice (ex: MnO4-)
        if i > 0 && b[i - 1].is_ascii_lowercase() {
            return (&s[..i], sign * mag);
        }
        return (&s[..len - 1], sign);
    }
    if i > 0 && b[i - 1] == b'^' {
        return (&s[..i - 1], sign);
    }
    (&s[..len - 1], sign)
}

fn parse_atoms(formula: &str) -> Result<Vec<(String, u32)>, &'static str> {
    let mut atoms: Vec<(String, u32)> = Vec::new();
    let b = formula.as_bytes();
    let mut i = 0;

    while i < b.len() {
        if b[i] == b'(' {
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
            let inner = &formula[start..i - 1];
            let mut mult = 0u32;
            while i < b.len() && b[i].is_ascii_digit() {
                mult = mult * 10 + (b[i] - b'0') as u32;
                i += 1;
            }
            let mult = mult.max(1);
            for (el, cnt) in parse_atoms(inner)? {
                add_atom(&mut atoms, &el, cnt * mult);
            }
        } else if b[i].is_ascii_uppercase() {
            let start = i;
            i += 1;
            while i < b.len() && b[i].is_ascii_lowercase() {
                i += 1;
            }
            let sym = &formula[start..i];
            let mut cnt = 0u32;
            while i < b.len() && b[i].is_ascii_digit() {
                cnt = cnt * 10 + (b[i] - b'0') as u32;
                i += 1;
            }
            add_atom(&mut atoms, sym, cnt.max(1));
        } else {
            return Err(Lang::current().t("redox.unknown_symbol"));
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
