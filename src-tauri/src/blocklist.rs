use std::sync::OnceLock;

const LISTS: [&str; 3] = [
    include_str!(concat!(env!("OUT_DIR"), "/blocklist_en.txt")),
    include_str!(concat!(env!("OUT_DIR"), "/blocklist_tr.txt")),
    include_str!(concat!(env!("OUT_DIR"), "/blocklist_ek.txt")),
];

const SUBSTRING_MIN_CHARS: usize = 5;

struct Entry {
    words: Vec<String>,
    joined: String,
}

fn entries() -> &'static Vec<Entry> {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let mut entries = Vec::new();
        for list in LISTS {
            for line in list.lines() {
                let words = normalized_words(line);
                if words.is_empty() {
                    continue;
                }
                let joined = words.concat();
                entries.push(Entry { words, joined });
            }
        }
        entries
    })
}

pub fn is_offensive(text: &str) -> bool {
    let words = normalized_words(text);
    if words.is_empty() {
        return false;
    }
    let joined = words.concat();

    for entry in entries() {
        if contains_sequence(&words, &entry.words) {
            return true;
        }
        if joined == entry.joined {
            return true;
        }
        if entry.joined.chars().count() >= SUBSTRING_MIN_CHARS && joined.contains(&entry.joined) {
            return true;
        }
    }
    false
}

fn contains_sequence(words: &[String], sequence: &[String]) -> bool {
    if sequence.len() > words.len() {
        return false;
    }
    words.windows(sequence.len()).any(|window| window == sequence)
}

pub fn normalized_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        let mapped = map_char(c);
        match mapped {
            Some(letter) => {
                if !current.ends_with(letter) {
                    current.push(letter);
                }
            }
            None => {
                if !current.is_empty() {
                    words.push(std::mem::take(&mut current));
                }
            }
        }
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

fn map_char(c: char) -> Option<char> {
    let letter = match c {
        'İ' | 'I' | 'ı' | 'i' | 'î' | 'Î' | '1' | '!' | '|' => 'i',
        'Ş' | 'ş' | '5' | '$' => 's',
        'Ğ' | 'ğ' => 'g',
        'Ü' | 'ü' | 'û' | 'Û' => 'u',
        'Ö' | 'ö' | '0' => 'o',
        'Ç' | 'ç' => 'c',
        'â' | 'Â' | '4' | '@' => 'a',
        '3' | '€' => 'e',
        '7' => 't',
        '8' => 'b',
        _ => {
            let lower = c.to_lowercase().next().unwrap_or(c);
            if lower.is_alphanumeric() {
                lower
            } else {
                return None;
            }
        }
    };
    Some(letter)
}

#[cfg(test)]
#[path = "blocklist_test.rs"]
mod tests;
