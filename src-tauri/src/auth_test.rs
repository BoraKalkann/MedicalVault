use super::*;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("medvault-auth-test-{name}"));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn pin_rules() {
    assert!(is_valid_pin("123456"));
    assert!(!is_valid_pin("12345"));
    assert!(!is_valid_pin("1234567"));
    assert!(!is_valid_pin("12a456"));
    assert!(!is_valid_pin("١٢٣٤٥٦"));
}

#[test]
fn right_pin_opens_wrong_pin_counts() {
    let dir = temp_dir("pin");
    let (key_file, master, _code) = create("123456").unwrap();
    key_file.save(&dir).unwrap();

    let mut loaded = KeyFile::load(&dir).unwrap();
    let error = loaded.unlock_with_pin(&dir, "000000").unwrap_err();
    assert!(error.contains("Kalan deneme hakkı: 4"));

    assert_eq!(KeyFile::load(&dir).unwrap().failed_attempts, 1);

    assert_eq!(loaded.unlock_with_pin(&dir, "123456").unwrap(), master);
    assert_eq!(KeyFile::load(&dir).unwrap().failed_attempts, 0);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn five_wrong_pins_lock_even_after_restart() {
    let dir = temp_dir("lock");
    let (key_file, _master, _code) = create("123456").unwrap();
    key_file.save(&dir).unwrap();

    let mut loaded = KeyFile::load(&dir).unwrap();
    for _ in 0..5 {
        let _ = loaded.unlock_with_pin(&dir, "000000");
    }

    let mut reloaded = KeyFile::load(&dir).unwrap();
    let error = reloaded.unlock_with_pin(&dir, "123456").unwrap_err();
    assert!(error.contains("saniye sonra"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn recovery_code_sets_new_pin() {
    let dir = temp_dir("recovery");
    let (mut key_file, master, code) = create("123456").unwrap();

    assert!(key_file.unlock_with_recovery("AAAA-BBBB-CCCC-DDDD-EEEE").is_err());

    let typed = code.to_lowercase().replace('-', " ");
    let recovered = key_file.unlock_with_recovery(&typed).unwrap();
    assert_eq!(recovered, master);

    key_file.set_pin(&recovered, "654321").unwrap();
    key_file.save(&dir).unwrap();

    let mut loaded = KeyFile::load(&dir).unwrap();
    assert!(loaded.unlock_with_pin(&dir, "123456").is_err());
    assert_eq!(loaded.unlock_with_pin(&dir, "654321").unwrap(), master);
    assert_eq!(loaded.unlock_with_recovery(&code).unwrap(), master);
    fs::remove_dir_all(&dir).unwrap();
}
