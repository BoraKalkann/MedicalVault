use super::*;

const TEST_KEY: [u8; KEY_LEN] = [7u8; KEY_LEN];

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("medvault-test-{name}"));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn sample_document(kisi_id: i64, ozet: &str) -> NewDocument {
    NewDocument {
        kisi_id,
        tur: "tahlil".to_string(),
        baslik: None,
        tarih: "2025-05-20".to_string(),
        hastane: Some("Örnek Aile Hekimliği".to_string()),
        bolum: None,
        notlar: None,
        dosya_adi: "Tahliller.pdf".to_string(),
        kasa_dosyasi: format!("{ozet}.bin"),
        ozet: ozet.to_string(),
        boyut: 1000,
        metin: Some("Kolesterol 199 mg/dL Üre 25 mg/dL".to_string()),
    }
}

#[test]
fn creates_data_folder_and_database() {
    let dir = temp_dir("create");
    Vault::open(&dir, TEST_KEY).unwrap();

    assert!(dir.join("files").is_dir());
    assert!(dir.join(DB_FILE).is_file());
    assert!(!dir.join(DB_TEMP_FILE).exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn data_survives_reopen() {
    let dir = temp_dir("reopen");
    {
        let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
        let id = vault.add_person("Ahmet", "Yılmaz").unwrap();
        vault.add_document(&sample_document(id, "aaa")).unwrap();
    }

    let vault = Vault::open(&dir, TEST_KEY).unwrap();
    let people = vault.list_people().unwrap();
    assert_eq!(people.len(), 1);
    assert_eq!(people[0].ad, "Ahmet");
    assert_eq!(people[0].soyad, "Yılmaz");
    assert!(vault.document_exists("aaa").unwrap());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn search_finds_text_without_turkish_characters() {
    let dir = temp_dir("search");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    let mut mri = sample_document(id, "bbb");
    mri.tur = "radyoloji".to_string();
    mri.tarih = "2026-07-07".to_string();
    mri.baslik = Some("Beyin, MRG, kontrastsız".to_string());
    mri.metin = Some("BEYİN MRG İNCELEMESİ".to_string());

    let lab_id = vault.add_document(&sample_document(id, "aaa")).unwrap();
    let mri_id = vault.add_document(&mri).unwrap();

    let ids = |tur: &str, text: &str| -> Vec<i64> {
        vault.search(id, tur, text).unwrap().iter().map(|hit| hit.id).collect()
    };
    assert_eq!(ids("tahlil", "kolesterol"), vec![lab_id]);
    assert_eq!(ids("tahlil", "koles"), vec![lab_id]);
    assert_eq!(ids("tahlil", "ure"), vec![lab_id]);
    assert_eq!(ids("radyoloji", "beyin"), vec![mri_id]);
    assert_eq!(ids("tahlil", "mg/dL ("), vec![lab_id]);
    assert!(ids("tahlil", "   ").is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn search_stays_in_one_person_and_one_type() {
    let dir = temp_dir("search-scope");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let ahmet = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let ayse = vault.add_person("Ayşe", "Yılmaz").unwrap();

    let ahmet_lab = vault.add_document(&sample_document(ahmet, "a")).unwrap();
    vault.add_document(&sample_document(ayse, "b")).unwrap();
    let mut mri = sample_document(ahmet, "c");
    mri.tur = "radyoloji".to_string();
    vault.add_document(&mri).unwrap();

    let hits = vault.search(ahmet, "tahlil", "kolesterol").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, ahmet_lab);

    let marked = format!("{MARK_START}Kolesterol{MARK_END}");
    assert!(hits[0].parca.contains(&marked), "parça: {:?}", hits[0].parca);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn document_can_be_edited_and_moved_to_another_person() {
    let dir = temp_dir("edit");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let ahmet = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let ayse = vault.add_person("Ayşe", "Yılmaz").unwrap();
    let doc_id = vault.add_document(&sample_document(ahmet, "a")).unwrap();

    let update = DocumentUpdate {
        kisi_id: ayse,
        tur: "radyoloji".to_string(),
        baslik: Some("Akciğer grafisi".to_string()),
        tarih: "2024-09-11".to_string(),
        hastane: Some("Örnek Devlet Hastanesi".to_string()),
        bolum: Some("Göğüs Hastalıkları".to_string()),
    };
    vault.update_document(doc_id, &update).unwrap();

    let doc = vault.get_document(doc_id).unwrap().unwrap();
    assert_eq!(doc.kisi_adi, "Ayşe Yılmaz");
    assert_eq!(doc.tur, "radyoloji");
    assert_eq!(doc.tarih, "2024-09-11");
    assert_eq!(doc.baslik.as_deref(), Some("Akciğer grafisi"));
    assert!(vault.list_documents(ahmet, "tahlil").unwrap().is_empty());
    assert_eq!(vault.list_documents(ayse, "radyoloji").unwrap().len(), 1);

    assert_eq!(vault.search(ayse, "radyoloji", "akciger").unwrap().len(), 1);
    assert!(vault.search(ahmet, "tahlil", "kolesterol").unwrap().is_empty());

    let mut wrong = update;
    wrong.tur = "recete".to_string();
    assert!(vault.update_document(doc_id, &wrong).is_err());
    wrong.tur = "tahlil".to_string();
    wrong.kisi_id = 999;
    assert!(vault.update_document(doc_id, &wrong).is_err());
    wrong.kisi_id = ahmet;
    assert!(vault.update_document(12345, &wrong).is_err());

    drop(vault);
    let vault = Vault::open(&dir, TEST_KEY).unwrap();
    assert_eq!(vault.get_document(doc_id).unwrap().unwrap().kisi_id, ayse);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn pdf_is_read_back_and_deleted_with_its_file() {
    let dir = temp_dir("delete");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let pdf = b"%PDF-1.4 Kolesterol 199";

    let mut doc = sample_document(id, "a");
    doc.kasa_dosyasi = vault.store_file(pdf).unwrap();
    let file_path = dir.join("files").join(&doc.kasa_dosyasi);
    let doc_id = vault.add_document(&doc).unwrap();

    assert_eq!(vault.read_document_pdf(doc_id).unwrap(), pdf);

    vault.delete_document(doc_id).unwrap();
    assert!(vault.get_document(doc_id).unwrap().is_none());
    assert!(!file_path.exists());
    assert!(vault.search(id, "tahlil", "kolesterol").unwrap().is_empty());
    assert_eq!(vault.list_people().unwrap()[0].tahlil_sayisi, 0);
    assert!(vault.delete_document(doc_id).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn same_pdf_cannot_be_added_twice() {
    let dir = temp_dir("duplicate");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    vault.add_document(&sample_document(id, "aaa")).unwrap();
    let mut copy = sample_document(id, "aaa");
    copy.kasa_dosyasi = "baska.bin".to_string();

    assert!(vault.add_document(&copy).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn rejects_unknown_type_and_unknown_person() {
    let dir = temp_dir("reject");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    let mut wrong_type = sample_document(id, "aaa");
    wrong_type.tur = "recete".to_string();
    assert!(vault.add_document(&wrong_type).is_err());

    let no_person = sample_document(999, "bbb");
    assert!(vault.add_document(&no_person).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn database_on_disk_is_encrypted() {
    let dir = temp_dir("encrypted");
    {
        let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
        let id = vault.add_person("Ahmet", "Yılmaz").unwrap();
        vault.add_document(&sample_document(id, "aaa")).unwrap();
    }

    let bytes = fs::read(dir.join(DB_FILE)).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3"));
    assert!(!bytes.windows(10).any(|w| w == b"Kolesterol"));

    assert!(Vault::open(&dir, [8u8; KEY_LEN]).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn documents_sorted_by_document_date_not_insert_order() {
    let dir = temp_dir("order");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    let mut a = sample_document(id, "a");
    a.tarih = "2025-05-20".to_string();
    let mut b = sample_document(id, "b");
    b.tarih = "2026-03-14".to_string();
    let mut c = sample_document(id, "c");
    c.tarih = "2024-09-11".to_string();
    let mut mri = sample_document(id, "d");
    mri.tur = "radyoloji".to_string();
    for doc in [&a, &b, &c, &mri] {
        vault.add_document(doc).unwrap();
    }

    let labs = vault.list_documents(id, "tahlil").unwrap();
    let dates: Vec<&str> = labs.iter().map(|d| d.tarih.as_str()).collect();
    assert_eq!(dates, vec!["2026-03-14", "2025-05-20", "2024-09-11"]);
    assert_eq!(vault.list_documents(id, "radyoloji").unwrap().len(), 1);

    let people = vault.list_people().unwrap();
    assert_eq!(people[0].tahlil_sayisi, 3);
    assert_eq!(people[0].radyoloji_sayisi, 1);

    let owner = vault.find_by_hash("a").unwrap().unwrap();
    assert_eq!(owner, ("Ahmet Yılmaz".to_string(), "tahlil".to_string(), "2025-05-20".to_string()));
    assert!(vault.find_by_hash("yok").unwrap().is_none());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn stored_pdf_is_encrypted() {
    let dir = temp_dir("store");
    let vault = Vault::open(&dir, TEST_KEY).unwrap();
    let pdf = b"%PDF-1.4 Kolesterol 199";

    let name = vault.store_file(pdf).unwrap();
    let on_disk = fs::read(dir.join("files").join(&name)).unwrap();
    assert!(!on_disk.windows(4).any(|w| w == b"%PDF"));
    assert_eq!(crypto::decrypt(&TEST_KEY, &on_disk).unwrap(), pdf);

    vault.remove_file(&name);
    assert!(!dir.join("files").join(&name).exists());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lab_search_returns_values_with_date_and_place() {
    let dir = temp_dir("lab-search");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    let mut old = sample_document(id, "a");
    old.tarih = "2025-05-20".to_string();
    old.metin = Some("HDL Kolesterol 44 mg/dL 40 - 60\nLDL Kolesterol 120 mg/dL 0 - 130\n".to_string());
    let mut new = sample_document(id, "b");
    new.tarih = "2026-03-14".to_string();
    new.hastane = Some("Örnek Devlet Hastanesi".to_string());
    new.metin = Some("09:50:00 Hdl Kolesterol 48 mg/dL 40 - 60\n".to_string());
    let mut note_only = sample_document(id, "c");
    note_only.tarih = "2024-01-02".to_string();
    note_only.metin = Some("Not: HDL düşüklüğü takip edilmeli.".to_string());
    let old_id = vault.add_document(&old).unwrap();
    let new_id = vault.add_document(&new).unwrap();
    let note_id = vault.add_document(&note_only).unwrap();

    let hits = vault.search_lab_values(id, "hdl").unwrap();
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].belge_id, new_id);
    assert_eq!(hits[0].deger.as_deref(), Some("48"));
    assert_eq!(hits[0].birim.as_deref(), Some("mg/dL"));
    assert_eq!(hits[0].hastane.as_deref(), Some("Örnek Devlet Hastanesi"));
    assert_eq!(hits[1].belge_id, old_id);
    assert_eq!(hits[1].deger.as_deref(), Some("44"));
    assert_eq!(hits[0].grup, hits[1].grup);
    assert_eq!(hits[2].belge_id, note_id);
    assert!(hits[2].deger.is_none());

    assert_eq!(vault.search_lab_values(id, "kolesterol").unwrap().len(), 3);
    assert!(vault.search_lab_values(id, "  ").unwrap().is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lab_search_merges_spellings_across_reports() {
    let dir = temp_dir("lab-spellings");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();

    let texts = [
        ("2026-03-14", "HGB 12.5 g/dL 12 - 16\nOrt.eritrosit hgb. kons.(MCHC) 33 g/dL 32 - 36\n"),
        ("2025-09-01", "Hemoglobin 13 g/dL 12 - 16\nHemoglobin A1c 5.4 % 4 - 6\n"),
        ("2025-01-10", "Hemoglobin (HGB) 14 g/dL 12 - 16\nHemoglobin (HGB) 14 g/dL 12 - 16\n"),
    ];
    let mut ids = Vec::new();
    for (index, (tarih, metin)) in texts.iter().enumerate() {
        let mut document = sample_document(id, &index.to_string());
        document.tarih = tarih.to_string();
        document.metin = Some(metin.to_string());
        ids.push(vault.add_document(&document).unwrap());
    }

    let hits = vault.search_lab_values(id, "HGB").unwrap();
    let values: Vec<_> = hits.iter().map(|hit| hit.deger.as_deref()).collect();
    assert_eq!(values, vec![Some("12.5"), Some("13"), Some("14")]);
    assert!(hits.iter().all(|hit| hit.grup.as_deref() == Some("hemoglobin")));
    assert!(hits.iter().all(|hit| hit.grup_ad.as_deref() == Some("Hemoglobin (HGB)")));
    assert_eq!(hits[1].belge_id, ids[1]);

    let hits = vault.search_lab_values(id, "hemoglobin").unwrap();
    let groups: Vec<_> = hits.iter().map(|hit| hit.grup.clone().unwrap()).collect();
    assert_eq!(groups[..3], ["hemoglobin", "hemoglobin", "hemoglobin"]);
    assert_eq!(groups[3], "hemoglobin a1c");
    assert_eq!(hits.len(), 4);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn lab_search_counts_a_repeated_result_once_per_report() {
    let dir = temp_dir("lab-repeat");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let mut document = sample_document(id, "a");
    document.metin = Some("TSH 1,52 mIU/L 0.27 - 4.2\nTSH (serum/plazma) 1.520 µIU/mL 0.27 - 4.2\n".to_string());
    vault.add_document(&document).unwrap();

    let hits = vault.search_lab_values(id, "tsh").unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].deger.as_deref(), Some("1,52"));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn person_can_be_renamed() {
    let dir = temp_dir("rename");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yilmaz").unwrap();

    vault.update_person(id, "Ahmet", "Yılmaz").unwrap();
    let people = vault.list_people().unwrap();
    assert_eq!(people[0].soyad, "Yılmaz");
    assert!(vault.update_person(999, "Yok", "Kişi").is_err());

    drop(vault);
    let vault = Vault::open(&dir, TEST_KEY).unwrap();
    assert_eq!(vault.list_people().unwrap()[0].soyad, "Yılmaz");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn deleting_person_removes_their_documents_and_files_only() {
    let dir = temp_dir("delete-person");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let ahmet = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let ayse = vault.add_person("Ayşe", "Yılmaz").unwrap();

    let mut add = |kisi_id: i64, ozet: &str, tur: &str| -> PathBuf {
        let mut doc = sample_document(kisi_id, ozet);
        doc.tur = tur.to_string();
        doc.kasa_dosyasi = vault.store_file(b"%PDF-1.4 ornek").unwrap();
        let path = dir.join("files").join(&doc.kasa_dosyasi);
        vault.add_document(&doc).unwrap();
        path
    };
    let ahmet_lab = add(ahmet, "a", "tahlil");
    let ahmet_mri = add(ahmet, "b", "radyoloji");
    let ayse_lab = add(ayse, "c", "tahlil");

    vault.delete_person(ahmet).unwrap();

    let people = vault.list_people().unwrap();
    assert_eq!(people.len(), 1);
    assert_eq!(people[0].ad, "Ayşe");
    assert!(!ahmet_lab.exists());
    assert!(!ahmet_mri.exists());
    assert!(ayse_lab.exists());
    assert_eq!(vault.list_documents(ayse, "tahlil").unwrap().len(), 1);
    assert!(vault.search(ahmet, "tahlil", "kolesterol").unwrap().is_empty());
    assert!(vault.delete_person(ahmet).is_err());

    drop(vault);
    let vault = Vault::open(&dir, TEST_KEY).unwrap();
    assert_eq!(vault.list_people().unwrap().len(), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn settings_are_saved_and_removed() {
    let dir = temp_dir("settings");
    {
        let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
        assert_eq!(vault.setting("asistan_anahtar").unwrap(), None);
        vault.set_setting("asistan_anahtar", Some("sk-ant-eski")).unwrap();
        vault.set_setting("asistan_anahtar", Some("sk-ant-yeni")).unwrap();
    }
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    assert_eq!(vault.setting("asistan_anahtar").unwrap().as_deref(), Some("sk-ant-yeni"));
    vault.set_setting("asistan_anahtar", None).unwrap();
    assert_eq!(vault.setting("asistan_anahtar").unwrap(), None);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn settings_are_not_readable_without_key() {
    let dir = temp_dir("settings-encrypted");
    {
        let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
        vault.set_setting("asistan_anahtar", Some("sk-ant-gizli-anahtar")).unwrap();
    }
    let raw = fs::read(dir.join(DB_FILE)).unwrap();
    let needle = b"sk-ant-gizli-anahtar";
    assert!(!raw.windows(needle.len()).any(|window| window == needle));
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn chats_are_saved_listed_and_updated() {
    let dir = temp_dir("chats");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let ahmet = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let ayse = vault.add_person("Ayşe", "Yılmaz").unwrap();

    let id = vault.save_chat(None, ahmet, "TSH nasıl düşer?", "[1]", "[2]").unwrap();
    vault.save_chat(Some(id), ahmet, "yok sayılır", "[1,3]", "[2,4]").unwrap();

    let chats = vault.list_chats(ahmet).unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].baslik, "TSH nasıl düşer?");
    assert!(vault.list_chats(ayse).unwrap().is_empty());

    let chat = vault.chat(id).unwrap().unwrap();
    assert_eq!(chat.kisi_id, ahmet);
    assert_eq!(chat.mesajlar, "[1,3]");
    assert_eq!(chat.gorunum, "[2,4]");

    assert!(vault.save_chat(Some(id), ayse, "x", "[]", "[]").is_err());

    vault.delete_all_chats().unwrap();
    assert!(vault.list_chats(ahmet).unwrap().is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn deleting_person_deletes_their_chats() {
    let dir = temp_dir("chats-person");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let ahmet = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let ayse = vault.add_person("Ayşe", "Yılmaz").unwrap();
    vault.save_chat(None, ahmet, "a", "[]", "[]").unwrap();
    let kept = vault.save_chat(None, ayse, "b", "[]", "[]").unwrap();

    vault.delete_person(ahmet).unwrap();
    assert!(vault.list_chats(ahmet).unwrap().is_empty());
    assert!(vault.chat(kept).unwrap().is_some());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn version_one_vault_gets_assistant_tables() {
    let dir = temp_dir("migrate-v1");
    fs::create_dir_all(dir.join("files")).unwrap();
    {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA).unwrap();
        conn.execute_batch("PRAGMA user_version = 1;").unwrap();
        conn.execute("INSERT INTO kisiler (ad, soyad) VALUES ('Ahmet', 'Yılmaz')", []).unwrap();
        let data = conn.serialize(MAIN_DB).unwrap();
        let encrypted = crypto::encrypt(&TEST_KEY, &data).unwrap();
        fs::write(dir.join(DB_FILE), encrypted).unwrap();
    }

    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    assert_eq!(vault.list_people().unwrap().len(), 1);
    let version: i32 = vault.conn.query_row("PRAGMA user_version", [], |row| row.get(0)).unwrap();
    assert_eq!(version, SCHEMA_VERSION);
    vault.set_setting("asistan_acik", Some("1")).unwrap();
    let id = vault.list_people().unwrap()[0].id;
    vault.save_chat(None, id, "a", "[]", "[]").unwrap();
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn document_text_and_person_lookup() {
    let dir = temp_dir("document-text");
    let mut vault = Vault::open(&dir, TEST_KEY).unwrap();
    let id = vault.add_person("Ahmet", "Yılmaz").unwrap();
    let doc = vault.add_document(&sample_document(id, "aaa")).unwrap();

    let text = vault.document_text(doc).unwrap().unwrap();
    assert_eq!(text.kisi_id, id);
    assert_eq!(text.tarih, "2025-05-20");
    assert!(text.metin.unwrap().contains("Kolesterol"));
    assert!(vault.document_text(doc + 100).unwrap().is_none());

    assert_eq!(vault.person(id).unwrap(), Some(("Ahmet".to_string(), "Yılmaz".to_string())));
    assert_eq!(vault.person(id + 100).unwrap(), None);
    assert_eq!(vault.today().unwrap().len(), 10);
    fs::remove_dir_all(&dir).unwrap();
}
