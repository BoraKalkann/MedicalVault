use super::*;

const TEST_WORDS: &str = include_str!(concat!(env!("OUT_DIR"), "/blocklist_test.txt"));

fn lists_missing() -> bool {
    if entries().is_empty() {
        eprintln!("küfür listeleri yok, test atlandı");
        return true;
    }
    false
}

#[test]
fn lists_are_loaded() {
    if lists_missing() {
        return;
    }
    assert!(entries().len() > 500);
}

#[test]
fn bad_words_are_caught() {
    if lists_missing() {
        return;
    }
    for word in TEST_WORDS.lines().map(str::trim).filter(|line| !line.is_empty()) {
        assert!(is_offensive(word), "{word}");
    }
}

#[test]
fn ordinary_names_are_allowed() {
    for name in [
        "Şifa", "Işık", "Kamuran", "Sıla", "Ayşe", "Doktor Can", "Hekim", "Sağlık", "Umut", "Gülsüm", "Asım", "Siham",
        "Pamuk", "Tarçın", "Boncuk", "Lokman", "Hekimbaşı", "Dost", "Yardımcı", "Can Dost", "Maxi", "Şefkat", "Derman",
        "Asistan", "Sema", "Ahmet", "Mehmet", "Fatma", "Hasan", "Hüseyin", "Kemal", "Selim", "Sinem", "Damla", "Ilık",
        "Samet", "Gamze", "Hamza", "Emine", "Amine", "Tamer", "Gökhan", "Taşkın", "Sıtkı", "Anadolu", "Başak", "Cumali",
        "Dicle", "Ilgın", "Kaan", "Oğuz", "Şifa Hanım", "Sağlık Dostu", "Bilge", "Arkadaş",
    ] {
        assert!(!is_offensive(name), "{name}");
    }
}

#[test]
fn words_are_normalized() {
    assert_eq!(normalized_words("  Şİfa--HANIM  "), vec!["sifa", "hanim"]);
    assert_eq!(normalized_words("çiiiiçek"), vec!["cicek"]);
    assert_eq!(normalized_words("4l1"), vec!["ali"]);
    assert!(normalized_words(" .,- ").is_empty());
}
