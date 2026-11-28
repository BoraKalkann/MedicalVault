use super::*;

#[test]
fn zip_opened_from_temp_is_detected() {
    let temp = Path::new(r"C:\Users\Ali\AppData\Local\Temp");
    assert!(is_inside(Path::new(r"C:\Users\Ali\AppData\Local\Temp\Temp1_MedVault.zip\MedVault"), temp));
    assert!(is_inside(Path::new(r"c:\users\ali\appdata\local\temp\7zO1A2B"), Path::new(r"C:\Users\Ali\AppData\Local\Temp\")));
    assert!(!is_inside(Path::new(r"C:\Users\Ali\Documents\MedVault"), temp));
    assert!(!is_inside(Path::new(r"C:\Users\Ali\AppData\Local\Temporary"), temp));
}

#[test]
fn writable_folder_is_accepted() {
    let dir = std::env::temp_dir().join(format!("medvault-yazma-{}", std::process::id()));
    assert!(can_write(&dir.join("MedVault-Data")));
    assert!(!dir.join("MedVault-Data").join(".yazma-denemesi").exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn webview2_is_found_on_this_machine() {
    assert!(webview2_installed());
}
