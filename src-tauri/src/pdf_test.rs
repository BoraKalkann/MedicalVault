use super::*;

#[test]
fn new_lab_format() {
    let text = "T.C.SAĞLIK BAKANLIĞI\nSağlık Bilgi Sistemleri Genel Müdürlüğü\n\
                Adı/Soyadı: AYŞE NUR YILMAZ Cinsiyet: Kadın\n\
                Tarih: 12.05.2025 Doğum Tarihi: 01.01.1970\n\
                Sağlık Tesisi: ÖRNEK MERKEZ 12 NOLU AİLE HEKİMLİĞİ BİRİMİ\n\
                Tarih Tahlil Sonuç Sonuç\n";
    let doc = parse(text).unwrap();
    assert_eq!(doc.tur, "tahlil");
    assert_eq!(doc.ad_soyad, "Ayşe Nur Yılmaz");
    assert_eq!(doc.tarih, "2025-05-12");
    assert_eq!(doc.hastane.unwrap(), "Örnek Merkez 12 Nolu Aile Hekimliği Birimi");
}

#[test]
fn old_lab_format_without_place_and_short_day() {
    let text = "Adı Soyadı: MEHMET YILMAZ\nTarih: 7.07.2025\nTarih Tahlil Sonuç Sonuç\n";
    let doc = parse(text).unwrap();
    assert_eq!(doc.ad_soyad, "Mehmet Yılmaz");
    assert_eq!(doc.tarih, "2025-07-07");
    assert!(doc.hastane.is_none());
}

#[test]
fn german_lab_format() {
    let text = "Name/Nachname: HASAN YILMAZ Geschlecht: Männlich\nDatum: 15.10.2025 Geburtstag:\n\
                Krankenhaus: T.C. SAĞLIK BAKANLIĞI ÖRNEK ŞEHİR HASTANESİ\nDatum Testname Ergebnis\n";
    let doc = parse(text).unwrap();
    assert_eq!(doc.ad_soyad, "Hasan Yılmaz");
    assert_eq!(doc.tarih, "2025-10-15");
    assert_eq!(doc.hastane.unwrap(), "T.C. Sağlık Bakanlığı Örnek Şehir Hastanesi");
}

#[test]
fn radiology_report() {
    let text = "T.C. Sağlık Bakanlığı Teleradyoloji Sistemi\nÖRNEK ÖZEL HASTANESİ\nRadyoloji Sonuç Raporu\n\
                Hastanın Adı Soyadı ALİ YILMAZ Protokol Numarası ABC123\n\
                Cinsiyeti Erkek Çekim Tarihi 03/02/2026 10:00:00\n\
                LOINC Kodu 30657-1-Beyin, MRG, kontrastsız Erişim Numarası ABC123\n\
                Doğum Tarihi 01/01/1990 Klinik 100-NÖROLOJİ\nBulgular\n";
    let doc = parse(text).unwrap();
    assert_eq!(doc.tur, "radyoloji");
    assert_eq!(doc.ad_soyad, "Ali Yılmaz");
    assert_eq!(doc.tarih, "2026-02-03");
    assert_eq!(doc.hastane.unwrap(), "Örnek Özel Hastanesi");
    assert_eq!(doc.bolum.unwrap(), "Nöroloji");
    assert_eq!(doc.baslik.unwrap(), "Beyin, MRG, kontrastsız");
}

#[test]
fn other_pdfs_are_not_recognized() {
    assert!(parse("TAKIM KAPTANI GERİ BİLDİRİM FORMU\nEkip Adı: Ekip 16\n").is_none());
    assert!(parse("Adı Soyadı: ALİ YILMAZ\nTarih: belirsiz\nTahlil\n").is_none());
}

#[test]
fn name_matching() {
    assert!(name_matches("Kerem Yılmaz", "KEREM YILMAZ"));
    assert!(name_matches("deniz arslan", "Deniz Arslan"));
    assert!(name_matches("Zeynep Demirtaş", "ZEYNEP ELA DEMİRTAŞ"));
    assert!(name_matches("Zeynep Demirtas", "Zeynep Ela Demirtaş"));
    assert!(!name_matches("Zeynep Arslan", "ZEYNEP ELA DEMİRTAŞ"));
    assert!(!name_matches("Kerem Yılmaz", "EMRE YILMAZ"));
}

#[test]
fn broken_pdf_gives_no_text() {
    assert_eq!(extract_text(b"%PDF-1.7 bozuk dosya"), None);
    assert_eq!(extract_text(&[]), None);
}

#[test]
fn panic_while_reading_is_caught() {
    let result: Option<String> = without_panic(|| panic!("kütüphane çöktü"));
    assert_eq!(result, None);
    assert_eq!(without_panic(|| Some(5)), Some(5));
}
