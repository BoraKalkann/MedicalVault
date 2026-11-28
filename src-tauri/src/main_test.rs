use super::*;

#[test]
fn only_app_pages_are_opened() {
    assert!(allowed_page(&"http://tauri.localhost/".parse().unwrap()));
    assert!(allowed_page(&"tauri://localhost/index.html".parse().unwrap()));
    assert!(!allowed_page(&"https://www.enabiz.gov.tr/".parse().unwrap()));
    assert!(!allowed_page(&"http://vault.localhost/doc/1".parse().unwrap()));
    assert!(!allowed_page(&"file:///C:/Windows/".parse().unwrap()));
}
