
pub struct ParsedDocument {
    pub tur: String,
    pub ad_soyad: String, 
    pub tarih: String,    
    pub hastane: Option<String>,
    pub bolum: Option<String>,
    pub baslik: Option<String>,
}

const LAB_NAME_LABELS: [&str; 3] = ["Adı/Soyadı:", "Adı Soyadı:", "Name/Nachname:"];
const LAB_DATE_LABELS: [&str; 2] = ["Tarih:", "Datum:"];
const LAB_PLACE_LABELS: [&str; 2] = ["Sağlık Tesisi:", "Krankenhaus:"];

const STOP_LABELS: [&str; 6] = [
    "Cinsiyet:",
    "Geschlecht:",
    "Doğum Tarihi:",
    "Geburtstag:",
    "Protokol Numarası",
    "Erişim Numarası",
];

pub fn parse(text: &str) -> Option<ParsedDocument> {
    if text.contains("Teleradyoloji") && text.contains("Radyoloji Sonuç Raporu") {
        return parse_radiology(text);
    }
    parse_lab(text)
}

fn parse_lab(text: &str) -> Option<ParsedDocument> {
    if !text.contains("Tahlil") && !text.contains("Testname") {
        return None;
    }

    let name = find_value(text, &LAB_NAME_LABELS)?;
    let date_text = find_value(text, &LAB_DATE_LABELS)?;
    let tarih = parse_date(&date_text)?;

    let mut hastane = None;
    if let Some(place) = find_value(text, &LAB_PLACE_LABELS) {
        hastane = Some(title_case(&place));
    }

    Some(ParsedDocument {
        tur: "tahlil".to_string(),
        ad_soyad: title_case(&name),
        tarih,
        hastane,
        bolum: None,
        baslik: None,
    })
}

fn parse_radiology(text: &str) -> Option<ParsedDocument> {
    let name = find_value(text, &["Hastanın Adı Soyadı"])?;
    let date_text = find_value(text, &["Çekim Tarihi"])?;
    let tarih = parse_date(&date_text)?;

    let mut hastane = None;
    if let Some(line) = line_after(text, "Teleradyoloji Sistemi") {
        hastane = Some(title_case(&line));
    }

    let mut bolum = None;
    if let Some(clinic) = find_value(text, &["Klinik"]) {
        bolum = Some(title_case(strip_code(&clinic)));
    }

    let mut baslik = None;
    if let Some(loinc) = find_value(text, &["LOINC Kodu"]) {
        baslik = Some(strip_code(&loinc).to_string());
    }

    Some(ParsedDocument {
        tur: "radyoloji".to_string(),
        ad_soyad: title_case(&name),
        tarih,
        hastane,
        bolum,
        baslik,
    })
}

fn find_value(text: &str, labels: &[&str]) -> Option<String> {
    for line in text.lines() {
        for label in labels {
            let Some(position) = line.find(label) else {
                continue;
            };
            let mut rest = &line[position + label.len()..];

            for stop in STOP_LABELS {
                if let Some(stop_position) = rest.find(stop) {
                    rest = &rest[..stop_position];
                }
            }

            let value = rest.trim();
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn line_after(text: &str, marker: &str) -> Option<String> {
    let mut found = false;
    for line in text.lines() {
        if found && !line.trim().is_empty() {
            return Some(line.trim().to_string());
        }
        if line.contains(marker) {
            found = true;
        }
    }
    None
}

fn parse_date(value: &str) -> Option<String> {
    let first_word = value.split_whitespace().next()?;
    let parts: Vec<&str> = first_word.split(['.', '/']).collect();
    if parts.len() != 3 {
        return None;
    }

    let day: u32 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let year: u32 = parts[2].parse().ok()?;
    if day < 1 || day > 31 || month < 1 || month > 12 || year < 1900 || year > 2100 {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

fn strip_code(value: &str) -> &str {
    value
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
        .trim()
}

pub fn title_case(text: &str) -> String {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        if word.contains('.') {
            words.push(word.to_string());
            continue;
        }
        let mut result = String::new();
        for (i, c) in word.chars().enumerate() {
            if i == 0 {
                result.push_str(&upper_tr(c));
            } else {
                result.push_str(&lower_tr(c));
            }
        }
        words.push(result);
    }
    words.join(" ")
}

fn lower_tr(c: char) -> String {
    match c {
        'I' => "ı".to_string(),
        'İ' => "i".to_string(),
        _ => c.to_lowercase().to_string(),
    }
}

fn upper_tr(c: char) -> String {
    match c {
        'i' => "İ".to_string(),
        'ı' => "I".to_string(),
        _ => c.to_uppercase().to_string(),
    }
}

pub fn name_matches(person_name: &str, pdf_name: &str) -> bool {
    let person_words = fold_words(person_name);
    let pdf_words = fold_words(pdf_name);
    if person_words.is_empty() {
        return false;
    }
    for word in &person_words {
        if !pdf_words.contains(word) {
            return false;
        }
    }
    true
}

pub fn fold_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for word in text.split_whitespace() {
        let mut folded = String::new();
        for c in word.chars() {
            match c {
                'İ' | 'I' | 'ı' | 'i' => folded.push('i'),
                'Ş' | 'ş' => folded.push('s'),
                'Ğ' | 'ğ' => folded.push('g'),
                'Ü' | 'ü' => folded.push('u'),
                'Ö' | 'ö' => folded.push('o'),
                'Ç' | 'ç' => folded.push('c'),
                _ => folded.push_str(&c.to_lowercase().to_string()),
            }
        }
        words.push(folded);
    }
    words
}

pub fn extract_text(bytes: &[u8]) -> Option<String> {
    without_panic(|| pdf_extract::extract_text_from_mem(bytes).ok())
}

pub fn without_panic<T>(work: impl FnOnce() -> Option<T> + std::panic::UnwindSafe) -> Option<T> {
    std::panic::catch_unwind(work).ok().flatten()
}

#[cfg(test)]
#[path = "pdf_test.rs"]
mod tests;
