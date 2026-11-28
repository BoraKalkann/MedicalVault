use std::fs;
use std::path::Path;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

const WEBVIEW2_DOWNLOAD: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

const WEBVIEW2_MISSING: &str = "MedVault'un çalışması için Microsoft Edge WebView2 bileşeni gerekiyor ve bu bilgisayarda yüklü değil.

\"Evet\"e basınca Microsoft'un sitesinden kurulum dosyası iner. İnen dosyayı açıp kurun, sonra MedVault'u yeniden açın.

İndirme başlasın mı?";

const OPENED_FROM_ZIP: &str = "MedVault zip dosyasının içinden açılmış.

Böyle açılınca eklediğiniz belgeler kaybolur. Önce zip dosyasına sağ tıklayıp \"Tümünü ayıkla\"yı seçin, çıkan MedVault klasörünü Belgeler'e taşıyın ve MedVault'u oradan açın.";

pub fn can_start(exe_dir: &Path, data_dir: &Path) -> bool {
    if !webview2_installed() {
        let answer = warn(WEBVIEW2_MISSING, MessageButtons::YesNo);
        if answer == MessageDialogResult::Yes {
            let _ = std::process::Command::new("explorer").arg(WEBVIEW2_DOWNLOAD).spawn();
        }
        return false;
    }
    if is_inside(exe_dir, &std::env::temp_dir()) {
        warn(OPENED_FROM_ZIP, MessageButtons::Ok);
        return false;
    }
    if !can_write(data_dir) {
        let text = format!(
            "MedVault bu klasöre veri yazamıyor:\n{}\n\nMedVault klasörünü Belgeler'e taşıyıp oradan açın.",
            exe_dir.display()
        );
        warn(&text, MessageButtons::Ok);
        return false;
    }
    true
}

pub fn is_inside(path: &Path, folder: &Path) -> bool {
    let path = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut folder = folder.to_string_lossy().replace('/', "\\").to_lowercase();
    if !folder.ends_with('\\') {
        folder.push('\\');
    }
    format!("{path}\\").starts_with(&folder)
}

pub fn can_write(data_dir: &Path) -> bool {
    let probe = data_dir.join(".yazma-denemesi");
    fs::create_dir_all(data_dir).is_ok() && fs::write(&probe, b"").is_ok() && fs::remove_file(&probe).is_ok()
}

fn webview2_installed() -> bool {
    let mut version = windows_core::PWSTR::null();
    let found = unsafe {
        webview2_com::Microsoft::Web::WebView2::Win32::GetAvailableCoreWebView2BrowserVersionString(
            windows_core::PCWSTR::null(),
            &mut version,
        )
    };
    if found.is_err() || version.is_null() {
        return false;
    }
    !webview2_com::take_pwstr(version).is_empty()
}

fn warn(text: &str, buttons: MessageButtons) -> MessageDialogResult {
    MessageDialog::new()
        .set_title("MedVault")
        .set_description(text)
        .set_level(MessageLevel::Warning)
        .set_buttons(buttons)
        .show()
}

#[cfg(test)]
#[path = "startup_test.rs"]
mod tests;
