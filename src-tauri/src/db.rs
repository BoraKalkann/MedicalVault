

use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, MAIN_DB, OptionalExtension, params};
use serde::Serialize;

use crate::crypto::{self, KEY_LEN};
use crate::lab;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const DB_FILE: &str = "medvault.db";
const DB_TEMP_FILE: &str = "medvault.db.tmp";
const SCHEMA_VERSION: i32 = 2;

const SCHEMA_V2: &str = "
CREATE TABLE ayarlar (
    anahtar  TEXT PRIMARY KEY,
    deger    TEXT NOT NULL
);

CREATE TABLE sohbetler (
    id          INTEGER PRIMARY KEY,
    kisi_id     INTEGER NOT NULL REFERENCES kisiler(id),
    baslik      TEXT NOT NULL,
    mesajlar    TEXT NOT NULL,
    gorunum     TEXT NOT NULL,
    guncelleme  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
";

const SCHEMA: &str = "
CREATE TABLE kisiler (
    id       INTEGER PRIMARY KEY,
    ad       TEXT NOT NULL,
    soyad    TEXT NOT NULL,
    eklenme  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE belgeler (
    id            INTEGER PRIMARY KEY,
    kisi_id       INTEGER NOT NULL REFERENCES kisiler(id),
    tur           TEXT NOT NULL CHECK (tur IN ('tahlil', 'radyoloji')),
    baslik        TEXT,
    tarih         TEXT NOT NULL,
    hastane       TEXT,
    bolum         TEXT,
    notlar        TEXT,
    dosya_adi     TEXT NOT NULL,
    kasa_dosyasi  TEXT NOT NULL UNIQUE,
    ozet          TEXT NOT NULL UNIQUE,
    boyut         INTEGER NOT NULL,
    metin         TEXT,
    eklenme       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE VIRTUAL TABLE belgeler_ara USING fts5(
    baslik, hastane, bolum, notlar, dosya_adi, metin,
    content = 'belgeler', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Arama tablosunu belgeler tablosuyla eşit tutan tetikleyiciler
CREATE TRIGGER belgeler_eklendi AFTER INSERT ON belgeler BEGIN
    INSERT INTO belgeler_ara (rowid, baslik, hastane, bolum, notlar, dosya_adi, metin)
    VALUES (new.id, new.baslik, new.hastane, new.bolum, new.notlar, new.dosya_adi, new.metin);
END;

CREATE TRIGGER belgeler_silindi AFTER DELETE ON belgeler BEGIN
    INSERT INTO belgeler_ara (belgeler_ara, rowid, baslik, hastane, bolum, notlar, dosya_adi, metin)
    VALUES ('delete', old.id, old.baslik, old.hastane, old.bolum, old.notlar, old.dosya_adi, old.metin);
END;

CREATE TRIGGER belgeler_degisti AFTER UPDATE ON belgeler BEGIN
    INSERT INTO belgeler_ara (belgeler_ara, rowid, baslik, hastane, bolum, notlar, dosya_adi, metin)
    VALUES ('delete', old.id, old.baslik, old.hastane, old.bolum, old.notlar, old.dosya_adi, old.metin);
    INSERT INTO belgeler_ara (rowid, baslik, hastane, bolum, notlar, dosya_adi, metin)
    VALUES (new.id, new.baslik, new.hastane, new.bolum, new.notlar, new.dosya_adi, new.metin);
END;
";

#[derive(Serialize)]
pub struct Person {
    pub id: i64,
    pub ad: String,
    pub soyad: String,
    pub tahlil_sayisi: i64,
    pub radyoloji_sayisi: i64,
}

#[derive(Serialize)]
pub struct DocumentRow {
    pub id: i64,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub bolum: Option<String>,
}

#[derive(Serialize)]
pub struct DocumentDetail {
    pub id: i64,
    pub kisi_id: i64,
    pub kisi_adi: String,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub bolum: Option<String>,
    pub dosya_adi: String,
    pub eklenme: String,
}

pub struct DocumentUpdate {
    pub kisi_id: i64,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub bolum: Option<String>,
}

#[derive(Serialize)]
pub struct SearchHit {
    pub id: i64,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub bolum: Option<String>,
    pub parca: String,
}

#[derive(Serialize)]
pub struct LabHit {
    pub belge_id: i64,
    pub tarih: String,
    pub hastane: Option<String>,
    pub ad: Option<String>,
    pub deger: Option<String>,
    pub birim: Option<String>,
    pub grup: Option<String>,
    pub grup_ad: Option<String>,
}

#[derive(Serialize)]
pub struct ChatSummary {
    pub id: i64,
    pub baslik: String,
    pub guncelleme: String,
}

pub struct StoredChat {
    pub id: i64,
    pub kisi_id: i64,
    pub mesajlar: String,
    pub gorunum: String,
}

pub struct DocumentText {
    pub kisi_id: i64,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub metin: Option<String>,
}

pub const MARK_START: char = '\u{2}';
pub const MARK_END: char = '\u{3}';

pub struct NewDocument {
    pub kisi_id: i64,
    pub tur: String,
    pub baslik: Option<String>,
    pub tarih: String,
    pub hastane: Option<String>,
    pub bolum: Option<String>,
    pub notlar: Option<String>,
    pub dosya_adi: String,
    pub kasa_dosyasi: String,
    pub ozet: String,
    pub boyut: i64,
    pub metin: Option<String>,
}

pub struct Vault {
    conn: Connection,
    data_dir: PathBuf,
    key: [u8; KEY_LEN],
}

impl Vault {
    pub fn open(data_dir: &Path, key: [u8; KEY_LEN]) -> Result<Vault> {
        fs::create_dir_all(data_dir.join("files"))?;

        let mut conn = Connection::open_in_memory()?;

        
        let db_path = data_dir.join(DB_FILE);
        if db_path.exists() {
            let encrypted = fs::read(&db_path)?;
            let bytes = crypto::decrypt(&key, &encrypted)?;
            conn.deserialize_read_exact(MAIN_DB, &bytes[..], bytes.len(), false)?;
        }

        conn.execute_batch("PRAGMA foreign_keys = ON;")?;

        let mut vault = Vault {
            conn,
            data_dir: data_dir.to_path_buf(),
            key,
        };

      
        let version: i32 = vault.conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < SCHEMA_VERSION {
            if version == 0 {
                vault.conn.execute_batch(SCHEMA)?;
            }
            if version < 2 {
                vault.conn.execute_batch(SCHEMA_V2)?;
            }
            vault.conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
            vault.save()?;
        }

        Ok(vault)
    }

    
    pub fn save(&mut self) -> Result<()> {
        let data = self.conn.serialize(MAIN_DB)?;
        let encrypted = crypto::encrypt(&self.key, &data)?;

        let temp_path = self.data_dir.join(DB_TEMP_FILE);
        let final_path = self.data_dir.join(DB_FILE);

        let file = fs::File::create(&temp_path)?;
        std::io::Write::write_all(&mut &file, &encrypted)?;
        file.sync_all()?;
        drop(file);

        fs::rename(&temp_path, &final_path)?;
        Ok(())
    }

    pub fn add_person(&mut self, ad: &str, soyad: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO kisiler (ad, soyad) VALUES (?1, ?2)",
            params![ad, soyad],
        )?;
        let id = self.conn.last_insert_rowid();
        self.save()?;
        Ok(id)
    }

    pub fn update_person(&mut self, id: i64, ad: &str, soyad: &str) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE kisiler SET ad = ?1, soyad = ?2 WHERE id = ?3",
            params![ad, soyad, id],
        )?;
        if changed == 0 {
            return Err("Kişi bulunamadı.".into());
        }
        self.save()
    }

    pub fn delete_person(&mut self, id: i64) -> Result<()> {
        let exists: i64 = self.conn.query_row("SELECT COUNT(*) FROM kisiler WHERE id = ?1", params![id], |row| row.get(0))?;
        if exists == 0 {
            return Err("Kişi bulunamadı.".into());
        }

        let mut files = Vec::new();
        {
            let mut statement = self.conn.prepare("SELECT kasa_dosyasi FROM belgeler WHERE kisi_id = ?1")?;
            let rows = statement.query_map(params![id], |row| row.get::<_, String>(0))?;
            for row in rows {
                files.push(row?);
            }
        }

        let transaction = self.conn.transaction()?;
        transaction.execute("DELETE FROM sohbetler WHERE kisi_id = ?1", params![id])?;
        transaction.execute("DELETE FROM belgeler WHERE kisi_id = ?1", params![id])?;
        transaction.execute("DELETE FROM kisiler WHERE id = ?1", params![id])?;
        transaction.commit()?;
        self.save()?;

        for name in &files {
            self.remove_file(name);
        }
        Ok(())
    }

    pub fn list_people(&self) -> Result<Vec<Person>> {
        let mut statement = self.conn.prepare(
            "SELECT k.id, k.ad, k.soyad,
                    (SELECT COUNT(*) FROM belgeler b WHERE b.kisi_id = k.id AND b.tur = 'tahlil'),
                    (SELECT COUNT(*) FROM belgeler b WHERE b.kisi_id = k.id AND b.tur = 'radyoloji')
             FROM kisiler k
             ORDER BY k.ad, k.soyad",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(Person {
                id: row.get(0)?,
                ad: row.get(1)?,
                soyad: row.get(2)?,
                tahlil_sayisi: row.get(3)?,
                radyoloji_sayisi: row.get(4)?,
            })
        })?;

        let mut people = Vec::new();
        for row in rows {
            people.push(row?);
        }
        Ok(people)
    }

    pub fn list_documents(&self, kisi_id: i64, tur: &str) -> Result<Vec<DocumentRow>> {
        let mut statement = self.conn.prepare(
            "SELECT id, tur, baslik, tarih, hastane, bolum FROM belgeler
             WHERE kisi_id = ?1 AND tur = ?2
             ORDER BY tarih DESC, id DESC",
        )?;
        let rows = statement.query_map(params![kisi_id, tur], |row| {
            Ok(DocumentRow {
                id: row.get(0)?,
                tur: row.get(1)?,
                baslik: row.get(2)?,
                tarih: row.get(3)?,
                hastane: row.get(4)?,
                bolum: row.get(5)?,
            })
        })?;

        let mut documents = Vec::new();
        for row in rows {
            documents.push(row?);
        }
        Ok(documents)
    }

    pub fn find_by_hash(&self, ozet: &str) -> Result<Option<(String, String, String)>> {
        let found = self
            .conn
            .query_row(
                "SELECT k.ad || ' ' || k.soyad, b.tur, b.tarih
                 FROM belgeler b JOIN kisiler k ON k.id = b.kisi_id
                 WHERE b.ozet = ?1",
                params![ozet],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        Ok(found)
    }

    pub fn store_file(&self, bytes: &[u8]) -> Result<String> {
        let random: [u8; 16] = crypto::random_bytes()?;
        let name = format!("{}.bin", hex::encode(random));
        let encrypted = crypto::encrypt(&self.key, bytes)?;

        let files_dir = self.data_dir.join("files");
        let temp_path = files_dir.join(format!("{name}.tmp"));
        let file = fs::File::create(&temp_path)?;
        std::io::Write::write_all(&mut &file, &encrypted)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp_path, files_dir.join(&name))?;
        Ok(name)
    }

    pub fn remove_file(&self, name: &str) {
        let _ = fs::remove_file(self.data_dir.join("files").join(name));
    }

    pub fn document_exists(&self, ozet: &str) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM belgeler WHERE ozet = ?1",
            params![ozet],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn add_document(&mut self, doc: &NewDocument) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO belgeler
                (kisi_id, tur, baslik, tarih, hastane, bolum, notlar,
                 dosya_adi, kasa_dosyasi, ozet, boyut, metin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                doc.kisi_id,
                doc.tur,
                doc.baslik,
                doc.tarih,
                doc.hastane,
                doc.bolum,
                doc.notlar,
                doc.dosya_adi,
                doc.kasa_dosyasi,
                doc.ozet,
                doc.boyut,
                doc.metin,
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        self.save()?;
        Ok(id)
    }

    pub fn get_document(&self, id: i64) -> Result<Option<DocumentDetail>> {
        let found = self
            .conn
            .query_row(
                "SELECT b.id, b.kisi_id, k.ad || ' ' || k.soyad, b.tur, b.baslik, b.tarih,
                        b.hastane, b.bolum, b.dosya_adi, b.eklenme
                 FROM belgeler b JOIN kisiler k ON k.id = b.kisi_id
                 WHERE b.id = ?1",
                params![id],
                |row| {
                    Ok(DocumentDetail {
                        id: row.get(0)?,
                        kisi_id: row.get(1)?,
                        kisi_adi: row.get(2)?,
                        tur: row.get(3)?,
                        baslik: row.get(4)?,
                        tarih: row.get(5)?,
                        hastane: row.get(6)?,
                        bolum: row.get(7)?,
                        dosya_adi: row.get(8)?,
                        eklenme: row.get(9)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }

    pub fn read_document_pdf(&self, id: i64) -> Result<Vec<u8>> {
        let name: String = self.conn.query_row(
            "SELECT kasa_dosyasi FROM belgeler WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )?;
        let encrypted = fs::read(self.data_dir.join("files").join(name))?;
        Ok(crypto::decrypt(&self.key, &encrypted)?)
    }

    pub fn update_document(&mut self, id: i64, update: &DocumentUpdate) -> Result<()> {
        let changed = self.conn.execute(
            "UPDATE belgeler
             SET kisi_id = ?1, tur = ?2, baslik = ?3, tarih = ?4, hastane = ?5, bolum = ?6
             WHERE id = ?7",
            params![
                update.kisi_id,
                update.tur,
                update.baslik,
                update.tarih,
                update.hastane,
                update.bolum,
                id
            ],
        )?;
        if changed == 0 {
            return Err("Belge bulunamadı.".into());
        }
        self.save()
    }

    pub fn delete_document(&mut self, id: i64) -> Result<()> {
        let name: Option<String> = self
            .conn
            .query_row(
                "SELECT kasa_dosyasi FROM belgeler WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(name) = name else {
            return Err("Belge bulunamadı.".into());
        };

        self.conn.execute("DELETE FROM belgeler WHERE id = ?1", params![id])?;
        self.save()?;
        self.remove_file(&name);
        Ok(())
    }

    pub fn search(&self, kisi_id: i64, tur: &str, text: &str) -> Result<Vec<SearchHit>> {
        let Some(query) = fts_query(text) else {
            return Ok(Vec::new());
        };

        let mut statement = self.conn.prepare(
            "SELECT b.id, b.tur, b.baslik, b.tarih, b.hastane, b.bolum,
                    snippet(belgeler_ara, -1, ?4, ?5, '…', 10)
             FROM belgeler_ara
             JOIN belgeler b ON b.id = belgeler_ara.rowid
             WHERE belgeler_ara MATCH ?1 AND b.kisi_id = ?2 AND b.tur = ?3
             ORDER BY b.tarih DESC, b.id DESC",
        )?;
        let rows = statement.query_map(
            params![query, kisi_id, tur, MARK_START.to_string(), MARK_END.to_string()],
            |row| {
                Ok(SearchHit {
                    id: row.get(0)?,
                    tur: row.get(1)?,
                    baslik: row.get(2)?,
                    tarih: row.get(3)?,
                    hastane: row.get(4)?,
                    bolum: row.get(5)?,
                    parca: row.get(6)?,
                })
            },
        )?;

        let mut hits = Vec::new();
        for row in rows {
            hits.push(row?);
        }
        Ok(hits)
    }
}

impl Vault {
    pub fn search_lab_values(&self, kisi_id: i64, text: &str) -> Result<Vec<LabHit>> {
        let Some(query) = fts_query(text) else {
            return Ok(Vec::new());
        };

        let mut statement = self.conn.prepare(
            "SELECT id, tarih, hastane, metin FROM belgeler
             WHERE kisi_id = ?1 AND tur = 'tahlil'
             ORDER BY tarih DESC, id DESC",
        )?;
        let rows = statement.query_map(params![kisi_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut reports = Vec::new();
        for row in rows {
            let (belge_id, tarih, hastane, metin) = row?;
            let values = lab::lab_values(metin.as_deref().unwrap_or(""));
            reports.push((belge_id, tarih, hastane, values));
        }
        let names = lab::LabNames::learn(reports.iter().flat_map(|report| report.3.iter()));
        let search = names.search(text);

        let mut statement = self.conn.prepare("SELECT rowid FROM belgeler_ara WHERE belgeler_ara MATCH ?1")?;
        let mentioned = statement
            .query_map(params![query], |row| row.get::<_, i64>(0))?
            .collect::<rusqlite::Result<HashSet<i64>>>()?;

        let mut exact = Vec::new();
        let mut related = Vec::new();
        let mut unread = Vec::new();
        for (belge_id, tarih, hastane, values) in reports {
            let mut seen: Vec<(String, String)> = Vec::new();
            let mut named = false;
            for value in values {
                named |= names.mentions(&search, &value);
                if !names.matches(&search, &value) {
                    continue;
                }
                let grup = names.key(&value);
                let same = (grup.clone(), lab::value_key(&value.deger));
                if seen.contains(&same) {
                    continue;
                }
                seen.push(same);
                let hit = LabHit {
                    belge_id,
                    tarih: tarih.clone(),
                    hastane: hastane.clone(),
                    ad: Some(value.display_name()),
                    deger: Some(value.deger.clone()),
                    birim: value.birim.clone(),
                    grup: Some(grup),
                    grup_ad: None,
                };
                if names.is_exact(&search, &value) {
                    exact.push(hit);
                } else {
                    related.push(hit);
                }
            }
            if !named && seen.is_empty() && mentioned.contains(&belge_id) {
                unread.push(LabHit {
                    belge_id,
                    tarih,
                    hastane,
                    ad: None,
                    deger: None,
                    birim: None,
                    grup: None,
                    grup_ad: None,
                });
            }
        }

        let mut titles: HashMap<String, String> = HashMap::new();
        for hit in exact.iter().chain(&related) {
            if let (Some(grup), Some(ad)) = (&hit.grup, &hit.ad) {
                let title = titles.entry(grup.clone()).or_insert_with(|| ad.clone());
                if lab::better_title(ad, title) {
                    *title = ad.clone();
                }
            }
        }
        let mut hits: Vec<LabHit> = exact.into_iter().chain(related).collect();
        for hit in &mut hits {
            hit.grup_ad = hit.grup.as_ref().and_then(|grup| titles.get(grup).cloned());
        }
        hits.extend(unread);
        Ok(hits)
    }
}

impl Vault {
    pub fn today(&self) -> Result<String> {
        Ok(self.conn.query_row("SELECT date('now', 'localtime')", [], |row| row.get(0))?)
    }

    pub fn person(&self, id: i64) -> Result<Option<(String, String)>> {
        let found = self
            .conn
            .query_row("SELECT ad, soyad FROM kisiler WHERE id = ?1", params![id], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .optional()?;
        Ok(found)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        let found = self
            .conn
            .query_row("SELECT deger FROM ayarlar WHERE anahtar = ?1", params![key], |row| row.get(0))
            .optional()?;
        Ok(found)
    }

    pub fn set_setting(&mut self, key: &str, value: Option<&str>) -> Result<()> {
        match value {
            Some(value) => self.conn.execute(
                "INSERT INTO ayarlar (anahtar, deger) VALUES (?1, ?2)
                 ON CONFLICT(anahtar) DO UPDATE SET deger = excluded.deger",
                params![key, value],
            )?,
            None => self.conn.execute("DELETE FROM ayarlar WHERE anahtar = ?1", params![key])?,
        };
        self.save()
    }

    pub fn document_text(&self, id: i64) -> Result<Option<DocumentText>> {
        let found = self
            .conn
            .query_row(
                "SELECT kisi_id, tur, baslik, tarih, hastane, metin FROM belgeler WHERE id = ?1",
                params![id],
                |row| {
                    Ok(DocumentText {
                        kisi_id: row.get(0)?,
                        tur: row.get(1)?,
                        baslik: row.get(2)?,
                        tarih: row.get(3)?,
                        hastane: row.get(4)?,
                        metin: row.get(5)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }

    pub fn list_chats(&self, kisi_id: i64) -> Result<Vec<ChatSummary>> {
        let mut statement = self.conn.prepare(
            "SELECT id, baslik, guncelleme FROM sohbetler
             WHERE kisi_id = ?1
             ORDER BY guncelleme DESC, id DESC",
        )?;
        let rows = statement.query_map(params![kisi_id], |row| {
            Ok(ChatSummary {
                id: row.get(0)?,
                baslik: row.get(1)?,
                guncelleme: row.get(2)?,
            })
        })?;
        let mut chats = Vec::new();
        for row in rows {
            chats.push(row?);
        }
        Ok(chats)
    }

    pub fn chat(&self, id: i64) -> Result<Option<StoredChat>> {
        let found = self
            .conn
            .query_row(
                "SELECT id, kisi_id, mesajlar, gorunum FROM sohbetler WHERE id = ?1",
                params![id],
                |row| {
                    Ok(StoredChat {
                        id: row.get(0)?,
                        kisi_id: row.get(1)?,
                        mesajlar: row.get(2)?,
                        gorunum: row.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(found)
    }

    pub fn save_chat(&mut self, id: Option<i64>, kisi_id: i64, baslik: &str, mesajlar: &str, gorunum: &str) -> Result<i64> {
        let id = match id {
            Some(id) => {
                let changed = self.conn.execute(
                    "UPDATE sohbetler
                     SET mesajlar = ?1, gorunum = ?2,
                         guncelleme = strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')
                     WHERE id = ?3 AND kisi_id = ?4",
                    params![mesajlar, gorunum, id, kisi_id],
                )?;
                if changed == 0 {
                    return Err("Sohbet bulunamadı.".into());
                }
                id
            }
            None => {
                self.conn.execute(
                    "INSERT INTO sohbetler (kisi_id, baslik, mesajlar, gorunum) VALUES (?1, ?2, ?3, ?4)",
                    params![kisi_id, baslik, mesajlar, gorunum],
                )?;
                self.conn.last_insert_rowid()
            }
        };
        self.save()?;
        Ok(id)
    }

    pub fn delete_all_chats(&mut self) -> Result<()> {
        self.conn.execute("DELETE FROM sohbetler", [])?;
        self.save()
    }
}

fn fts_query(text: &str) -> Option<String> {
    let mut terms = Vec::new();
    for word in text.split_whitespace() {
        let escaped = word.replace('"', "\"\"");
        terms.push(format!("\"{escaped}\"*"));
    }
    if terms.is_empty() {
        return None;
    }
    Some(terms.join(" "))
}

#[cfg(test)]
#[path = "db_test.rs"]
mod tests;
