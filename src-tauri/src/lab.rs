use std::collections::HashMap;

use crate::pdf::fold_words;

#[derive(Debug, PartialEq)]
pub struct LabValue {
    pub ad: String,
    pub deger: String,
    pub birim: Option<String>,
    pub idrar: bool,
}

impl LabValue {
    pub fn display_name(&self) -> String {
        if self.idrar && !mentions_urine(&self.ad) {
            format!("{} (idrar)", self.ad)
        } else {
            self.ad.clone()
        }
    }
}

const WORD_VALUES: [&str; 5] = ["negatif", "pozitif", "normal", "neg", "pos"];

const NOT_TESTS: [&str; 2] = ["sayfa", "seite"];

const SAMPLES: [&str; 8] = ["serum", "plazma", "plasma", "serum plazma", "serum plasma", "kan", "tam kan", "venoz kan"];

const KEEP_WORDS: [&str; 9] = ["direkt", "indirekt", "total", "idrar", "urin", "serbest", "aclik", "tokluk", "spot"];

const KNOWN_CODES: [(&str, &str); 9] = [
    ("hgb", "hemoglobin"),
    ("hb", "hemoglobin"),
    ("hct", "hematokrit"),
    ("wbc", "lokosit"),
    ("rbc", "eritrosit"),
    ("plt", "trombosit"),
    ("ferr", "ferritin"),
    ("glu", "glukoz"),
    ("chol", "kolesterol"),
];

const MAX_NAME_LINES: usize = 4;

pub fn lab_values(text: &str) -> Vec<LabValue> {
    let mut values = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut pending_is_sub_test = false;
    let mut in_urine_panel = false;
    let mut header_open = false;

    for raw in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let first_word = raw.split_whitespace().next().unwrap_or("");
        let starts_with_time = is_time(first_word);
        let starts_new_entry = raw.starts_with('-') || starts_with_time;
        let line = strip_line_start(raw);
        if is_date(&line) {
            in_urine_panel = false;
            header_open = false;
        }
        if starts_with_time {
            in_urine_panel = mentions_urine(&line);
            header_open = true;
        } else if header_open && mentions_urine(&line) {
            in_urine_panel = true;
        }
        if line.is_empty() || is_date(&line) || line.contains("enabiz.gov.tr") {
            pending.clear();
            continue;
        }

        let continues_name = !pending.is_empty()
            && (line.starts_with('(') || is_value_first(&line) || (pending_is_sub_test && !starts_new_entry));
        let value = if continues_name {
            parse_line(&format!("{} {line}", pending.join(" ")))
        } else {
            parse_line(&line)
        };

        if let Some(mut value) = value {
            value.idrar = in_urine_panel;
            values.push(value);
            pending.clear();
            header_open = false;
            continue;
        }

        if starts_new_entry {
            pending.clear();
        }
        if pending.is_empty() {
            pending_is_sub_test = raw.starts_with("- ");
        }
        pending.push(line);
        if pending.len() > MAX_NAME_LINES {
            pending.remove(0);
        }
    }
    values
}

pub struct LabNames {
    codes: HashMap<String, Option<String>>,
}

pub struct LabSearch {
    words: Vec<String>,
    key: String,
    code: bool,
}

impl LabNames {
    pub fn learn<'a>(values: impl IntoIterator<Item = &'a LabValue>) -> Self {
        let mut codes: HashMap<String, Option<String>> = HashMap::new();
        for value in values {
            let (base, code) = name_parts(&value.ad);
            let Some(code) = code else { continue };
            if base.is_empty() || base == code {
                continue;
            }
            codes
                .entry(code)
                .and_modify(|known| {
                    if known.as_ref() != Some(&base) {
                        *known = None;
                    }
                })
                .or_insert(Some(base));
        }
        LabNames { codes }
    }

    pub fn key(&self, value: &LabValue) -> String {
        let key = self.name_key(&value.ad);
        if value.idrar && !mentions_urine(&value.ad) {
            format!("{key} idrar")
        } else {
            key
        }
    }

    pub fn search(&self, query: &str) -> LabSearch {
        let trimmed = query.trim();
        LabSearch {
            words: search_words(query),
            key: self.name_key(query),
            code: !trimmed.contains(char::is_whitespace) && self.code_target(trimmed).is_some(),
        }
    }

    pub fn matches(&self, search: &LabSearch, value: &LabValue) -> bool {
        if search.words.is_empty() {
            return false;
        }
        if search.code {
            return self.is_exact(search, value);
        }
        self.is_exact(search, value) || self.mentions(search, value)
    }

    pub fn is_exact(&self, search: &LabSearch, value: &LabValue) -> bool {
        let key = self.key(value);
        !search.key.is_empty() && (key == search.key || key.strip_suffix(" idrar") == Some(search.key.as_str()))
    }

    pub fn mentions(&self, search: &LabSearch, value: &LabValue) -> bool {
        if search.words.is_empty() {
            return false;
        }
        let mut words = search_words(&value.display_name());
        words.extend(self.key(value).split(' ').map(str::to_string));
        search
            .words
            .iter()
            .all(|query_word| words.iter().any(|word| word.starts_with(query_word.as_str())))
    }

    fn name_key(&self, name: &str) -> String {
        let trimmed = name.trim();
        if !trimmed.contains(char::is_whitespace)
            && let Some(target) = self.code_target(trimmed)
        {
            return target + count_or_percent(&normalize_code(trimmed));
        }
        let (base, code) = name_parts(name);
        base + code.as_deref().map_or("", count_or_percent)
    }

    fn code_target(&self, word: &str) -> Option<String> {
        let code = normalize_code(word);
        match self.codes.get(&code) {
            Some(target) => target.clone(),
            None => KNOWN_CODES.iter().find(|(known, _)| *known == code).map(|(_, target)| target.to_string()),
        }
    }
}

pub fn value_key(deger: &str) -> String {
    match deger.replace(',', ".").parse::<f64>() {
        Ok(number) => number.to_string(),
        Err(_) => fold_words(deger).join(" "),
    }
}

pub fn better_title(candidate: &str, current: &str) -> bool {
    let score = |name: &str| {
        let (base, code) = name_parts(name);
        (code.is_some(), base.chars().count())
    };
    score(candidate) > score(current)
}

pub fn group_key(name: &str) -> String {
    search_words(name).join(" ")
}

fn name_parts(name: &str) -> (String, Option<String>) {
    let mut base = String::new();
    let mut code = None;
    let mut rest = name;
    while let Some(open) = rest.find('(') {
        let Some(length) = rest[open..].find(')') else { break };
        let inner = &rest[open + 1..open + length];
        base.push_str(&rest[..open]);
        base.push(' ');
        if SAMPLES.contains(&search_words(inner).join(" ").as_str()) {
        } else if let Some(found) = as_code(inner) {
            code.get_or_insert(found);
        } else {
            base.push_str(inner);
            base.push(' ');
        }
        rest = &rest[open + length + 1..];
    }
    base.push_str(rest);
    (search_words(&base).join(" "), code)
}

fn as_code(inner: &str) -> Option<String> {
    let inner = inner.trim();
    if inner.is_empty() || inner.contains(char::is_whitespace) {
        return None;
    }
    let letters: Vec<char> = inner.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.is_empty() {
        return None;
    }
    let code = normalize_code(inner);
    if code.chars().count() > 6 || KEEP_WORDS.contains(&code.as_str()) {
        return None;
    }
    let upper = letters.iter().filter(|c| c.is_uppercase()).count();
    let title_word = upper == 1 && letters[0].is_uppercase();
    if letters.len() <= 3 || (upper > 0 && !title_word) {
        Some(code)
    } else {
        None
    }
}

fn count_or_percent(code: &str) -> &'static str {
    if code.ends_with('#') {
        " #"
    } else if code.ends_with('%') {
        " %"
    } else {
        ""
    }
}

fn normalize_code(word: &str) -> String {
    fold_words(word)
        .concat()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '#' || *c == '%')
        .collect()
}

fn mentions_urine(text: &str) -> bool {
    search_words(text).iter().any(|word| word.starts_with("idrar") || word.starts_with("urin"))
}

fn search_words(text: &str) -> Vec<String> {
    let spaced: String = text.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    fold_words(&spaced)
}

fn strip_line_start(line: &str) -> String {
    let mut words: Vec<&str> = line.split_whitespace().collect();
    while let Some(first) = words.first() {
        if is_time(first) || *first == "-" {
            words.remove(0);
        } else {
            break;
        }
    }
    words.join(" ")
}

fn parse_line(line: &str) -> Option<LabValue> {
    let words: Vec<&str> = line.split_whitespace().collect();

    for index in 1..words.len() {
        let word = words[index];
        if is_number(word) {
            let next_is_number = words.get(index + 1).is_some_and(|next| is_number(next));
            let then_dash = words.get(index + 2) == Some(&"-");
            if next_is_number && !then_dash {
                continue;
            }
        } else if !is_plus_value(word) && !is_word_value(word) {
            continue;
        }

        let name = words[..index].join(" ").trim_end_matches([' ', '-', ':']).to_string();
        if !words[0].chars().any(char::is_alphabetic) {
            return None;
        }
        if NOT_TESTS.contains(&group_key(&name).as_str()) {
            return None;
        }
        let unit = words.get(index + 1).filter(|next| is_unit(next)).map(|unit| unit.to_string());
        return Some(LabValue {
            ad: name,
            deger: word.to_string(),
            birim: unit,
            idrar: false,
        });
    }
    None
}

fn is_number(word: &str) -> bool {
    let digits = word.trim_start_matches(['<', '>']);
    let mut parts = digits.split(['.', ',']);
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    if parts.next().is_some() || whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) {
        return false;
    }
    match fraction {
        None => true,
        Some(fraction) => !fraction.is_empty() && fraction.chars().all(|c| c.is_ascii_digit()),
    }
}

fn is_plus_value(word: &str) -> bool {
    word.len() >= 2 && word.ends_with('+') && word[..word.len() - 1].chars().all(|c| c.is_ascii_digit())
}

fn is_word_value(word: &str) -> bool {
    fold_words(word).first().is_some_and(|folded| WORD_VALUES.contains(&folded.as_str()))
}

fn is_unit(word: &str) -> bool {
    if word == "-" || word == "." || word.eq_ignore_ascii_case("null") {
        return false;
    }
    if word.starts_with(['<', '>']) || is_number(word) || is_word_value(word) || is_plus_value(word) {
        return false;
    }
    word.chars().any(|c| c.is_alphabetic() || c == '%')
}

fn is_value_first(line: &str) -> bool {
    let mut words = line.split_whitespace();
    words.next().is_some_and(is_number) && words.next().is_some_and(is_unit)
}

fn is_date(line: &str) -> bool {
    let parts: Vec<&str> = line.split('.').collect();
    parts.len() == 3 && parts.iter().all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

fn is_time(word: &str) -> bool {
    let parts: Vec<&str> = word.split(':').collect();
    (parts.len() == 2 || parts.len() == 3)
        && parts.iter().all(|part| part.len() == 2 && part.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
#[path = "lab_test.rs"]
mod tests;
