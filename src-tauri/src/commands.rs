use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::http::{Request, Response, StatusCode};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State};

use crate::assistant::{self, ShownMessage};
use crate::auth::{self, KeyFile};
use crate::crypto::KEY_LEN;
use crate::db::{ChatSummary, DocumentDetail, DocumentRow, DocumentUpdate, LabHit, NewDocument, Person, SearchHit, Vault};
use crate::pdf;

pub struct AppState {
    pub data_dir: PathBuf,
    pub vault: Mutex<Option<Vault>>,
    pub pending_setup: Mutex<Option<PendingSetup>>,
}

pub struct PendingSetup {
    key_file: KeyFile,
    master_key: [u8; KEY_LEN],
}

#[tauri::command]
pub fn status(state: State<'_, AppState>) -> String {
    if state.vault.lock().unwrap().is_some() {
        return "unlocked".to_string();
    }
    if auth::exists(&state.data_dir) {
        return "locked".to_string();
    }
    "setup".to_string()
}

#[tauri::command]
pub async fn setup_begin(state: State<'_, AppState>, pin: String) -> Result<String, String> {
    if auth::exists(&state.data_dir) {
        return Err("Kurulum zaten yapılmış.".to_string());
    }
    let (key_file, master_key, recovery_code) = auth::create(&pin)?;
    *state.pending_setup.lock().unwrap() = Some(PendingSetup { key_file, master_key });
    Ok(recovery_code)
}

#[tauri::command]
pub fn setup_finish(state: State<'_, AppState>) -> Result<(), String> {
    let pending = state.pending_setup.lock().unwrap().take();
    let Some(pending) = pending else {
        return Err("Önce PIN belirlenmeli.".to_string());
    };

    pending.key_file.save(&state.data_dir)?;
    let vault = Vault::open(&state.data_dir, pending.master_key).map_err(|e| e.to_string())?;
    *state.vault.lock().unwrap() = Some(vault);
    Ok(())
}

#[tauri::command]
pub async fn unlock(state: State<'_, AppState>, pin: String) -> Result<(), String> {
    let mut key_file = KeyFile::load(&state.data_dir)?;
    let master_key = key_file.unlock_with_pin(&state.data_dir, &pin)?;

    let vault = Vault::open(&state.data_dir, master_key).map_err(|e| e.to_string())?;
    *state.vault.lock().unwrap() = Some(vault);
    Ok(())
}

#[tauri::command]
pub async fn recover(state: State<'_, AppState>, code: String, new_pin: String) -> Result<(), String> {
    if !auth::is_valid_pin(&new_pin) {
        return Err("PIN tam 6 rakam olmalı.".to_string());
    }
    let mut key_file = KeyFile::load(&state.data_dir)?;
    let master_key = key_file.unlock_with_recovery(&code)?;

    key_file.set_pin(&master_key, &new_pin)?;
    key_file.save(&state.data_dir)?;

    let vault = Vault::open(&state.data_dir, master_key).map_err(|e| e.to_string())?;
    *state.vault.lock().unwrap() = Some(vault);
    Ok(())
}

#[tauri::command]
pub async fn change_pin(state: State<'_, AppState>, old_pin: String, new_pin: String) -> Result<(), String> {
    if !auth::is_valid_pin(&new_pin) {
        return Err("PIN tam 6 rakam olmalı.".to_string());
    }
    let mut key_file = KeyFile::load(&state.data_dir)?;
    let master_key = key_file.unlock_with_pin(&state.data_dir, &old_pin)?;

    key_file.set_pin(&master_key, &new_pin)?;
    key_file.save(&state.data_dir)
}

#[tauri::command]
pub fn list_people(state: State<'_, AppState>) -> Result<Vec<Person>, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.list_people().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_person(state: State<'_, AppState>, ad: String, soyad: String) -> Result<i64, String> {
    let ad = ad.trim();
    let soyad = soyad.trim();
    if ad.is_empty() || soyad.is_empty() {
        return Err("Ad ve soyad boş olamaz.".to_string());
    }
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.add_person(ad, soyad).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn update_person(state: State<'_, AppState>, id: i64, ad: String, soyad: String) -> Result<(), String> {
    let ad = ad.trim();
    let soyad = soyad.trim();
    if ad.is_empty() || soyad.is_empty() {
        return Err("Ad ve soyad boş olamaz.".to_string());
    }
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.update_person(id, ad, soyad).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_person(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.delete_person(id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_documents(state: State<'_, AppState>, kisi_id: i64, tur: String) -> Result<Vec<DocumentRow>, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.list_documents(kisi_id, &tur).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct PersonRef {
    id: i64,
    name: String,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ImportResult {
    Added { id: i64, tur: String },
    Duplicate { kisi: String, tur: String, tarih: String },
    Mismatch { pdf_name: String, other_person: Option<PersonRef> },
    Unrecognized,
}

#[tauri::command]
pub async fn import_pdf(
    state: State<'_, AppState>,
    kisi_id: i64,
    path: String,
    ignore_name: bool,
) -> Result<ImportResult, String> {
    let bytes = fs::read(&path).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    let ozet = hex::encode(Sha256::digest(&bytes));
    let text = pdf::extract_text(&bytes);

    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;

    if let Some((kisi, tur, tarih)) = vault.find_by_hash(&ozet).map_err(|e| e.to_string())? {
        return Ok(ImportResult::Duplicate { kisi, tur, tarih });
    }

    let mut parsed = None;
    if let Some(text) = &text {
        parsed = pdf::parse(text);
    }
    let Some(parsed) = parsed else {
        return Ok(ImportResult::Unrecognized);
    };

    if !ignore_name {
        let people = vault.list_people().map_err(|e| e.to_string())?;
        let selected = people.iter().find(|p| p.id == kisi_id).ok_or("Kişi bulunamadı.")?;
        let selected_name = format!("{} {}", selected.ad, selected.soyad);

        if !pdf::name_matches(&selected_name, &parsed.ad_soyad) {
            let mut other_person = None;
            for person in &people {
                let name = format!("{} {}", person.ad, person.soyad);
                if person.id != kisi_id && pdf::name_matches(&name, &parsed.ad_soyad) {
                    other_person = Some(PersonRef { id: person.id, name });
                    break;
                }
            }
            return Ok(ImportResult::Mismatch { pdf_name: parsed.ad_soyad, other_person });
        }
    }

    let tur = parsed.tur.clone();
    let doc = NewDocument {
        kisi_id,
        tur: parsed.tur,
        baslik: parsed.baslik,
        tarih: parsed.tarih,
        hastane: parsed.hastane,
        bolum: parsed.bolum,
        notlar: None,
        dosya_adi: file_name(&path),
        kasa_dosyasi: String::new(),
        ozet,
        boyut: bytes.len() as i64,
        metin: text,
    };
    let id = save_document(vault, &bytes, doc)?;
    Ok(ImportResult::Added { id, tur })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn add_manual_pdf(
    state: State<'_, AppState>,
    kisi_id: i64,
    path: String,
    tur: String,
    tarih: String,
    baslik: String,
    hastane: String,
    bolum: String,
) -> Result<i64, String> {
    check_type_and_date(&tur, &tarih)?;

    let bytes = fs::read(&path).map_err(|e| format!("Dosya okunamadı: {e}"))?;
    let ozet = hex::encode(Sha256::digest(&bytes));
    let metin = pdf::extract_text(&bytes);

    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    if vault.document_exists(&ozet).map_err(|e| e.to_string())? {
        return Err("Bu PDF zaten kasada.".to_string());
    }

    let doc = NewDocument {
        kisi_id,
        tur,
        baslik: non_empty(baslik),
        tarih,
        hastane: non_empty(hastane),
        bolum: non_empty(bolum),
        notlar: None,
        dosya_adi: file_name(&path),
        kasa_dosyasi: String::new(),
        ozet,
        boyut: bytes.len() as i64,
        metin,
    };
    save_document(vault, &bytes, doc)
}

#[tauri::command]
pub fn get_document(state: State<'_, AppState>, id: i64) -> Result<DocumentDetail, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.get_document(id).map_err(|e| e.to_string())?.ok_or("Belge bulunamadı.".to_string())
}

#[tauri::command]
pub fn search_documents(state: State<'_, AppState>, kisi_id: i64, tur: String, text: String) -> Result<Vec<SearchHit>, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.search(kisi_id, &tur, &text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_lab_values(state: State<'_, AppState>, kisi_id: i64, text: String) -> Result<Vec<LabHit>, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.search_lab_values(kisi_id, &text).map_err(|e| e.to_string())
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn update_document(
    state: State<'_, AppState>,
    id: i64,
    kisi_id: i64,
    tur: String,
    tarih: String,
    baslik: String,
    hastane: String,
    bolum: String,
) -> Result<(), String> {
    check_type_and_date(&tur, &tarih)?;
    let update = DocumentUpdate {
        kisi_id,
        tur,
        baslik: non_empty(baslik),
        tarih,
        hastane: non_empty(hastane),
        bolum: non_empty(bolum),
    };
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.update_document(id, &update).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_document(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.delete_document(id).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct AssistantStatus {
    has_key: bool,
    enabled: bool,
    consented: bool,
    name: Option<String>,
}

#[derive(Serialize)]
pub struct AssistantReply {
    chat_id: i64,
    cevap: String,
    gonderilen: Vec<String>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AskEvent {
    Text { text: String },
    Tool,
}

#[derive(Serialize)]
pub struct ChatView {
    id: i64,
    kisi_id: i64,
    mesajlar: Vec<ShownMessage>,
}

#[tauri::command]
pub fn assistant_status(state: State<'_, AppState>) -> Result<AssistantStatus, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    let flag = |key: &str| -> Result<bool, String> { Ok(vault.setting(key).map_err(|e| e.to_string())?.as_deref() == Some("1")) };
    Ok(AssistantStatus {
        has_key: vault.setting(assistant::KEY_SETTING).map_err(|e| e.to_string())?.is_some(),
        enabled: flag(assistant::ENABLED_SETTING)?,
        consented: flag(assistant::CONSENT_SETTING)?,
        name: vault.setting(assistant::NAME_SETTING).map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
pub fn assistant_set_name(state: State<'_, AppState>, name: String) -> Result<String, String> {
    let name = assistant::clean_name(&name)?;
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.set_setting(assistant::NAME_SETTING, Some(&name)).map_err(|e| e.to_string())?;
    Ok(name)
}

#[tauri::command]
pub fn assistant_save_key(state: State<'_, AppState>, key: String) -> Result<(), String> {
    let key = key.trim();
    if !key.starts_with("sk-ant-") || key.len() < 20 || key.contains(char::is_whitespace) {
        return Err("Bu bir Anthropic API anahtarına benzemiyor. Anahtar sk-ant- ile başlar.".to_string());
    }
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.set_setting(assistant::KEY_SETTING, Some(key)).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assistant_delete_key(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.set_setting(assistant::KEY_SETTING, None).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assistant_set_enabled(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault
        .set_setting(assistant::ENABLED_SETTING, Some(if enabled { "1" } else { "0" }))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assistant_accept(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.set_setting(assistant::CONSENT_SETTING, Some("1")).map_err(|e| e.to_string())?;
    vault.set_setting(assistant::ENABLED_SETTING, Some("1")).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assistant_chats(state: State<'_, AppState>, kisi_id: i64) -> Result<Vec<ChatSummary>, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    vault.list_chats(kisi_id).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn assistant_chat(state: State<'_, AppState>, id: i64) -> Result<ChatView, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    let chat = vault.chat(id).map_err(|e| e.to_string())?.ok_or("Sohbet bulunamadı.")?;
    let mesajlar = serde_json::from_str(&chat.gorunum).map_err(|e| e.to_string())?;
    Ok(ChatView { id: chat.id, kisi_id: chat.kisi_id, mesajlar })
}

#[tauri::command]
pub fn assistant_delete_history(state: State<'_, AppState>) -> Result<(), String> {
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitli.")?;
    vault.delete_all_chats().map_err(|e| e.to_string())
}

struct AskStart {
    api_key: String,
    messages: Vec<Value>,
    shown: Vec<ShownMessage>,
    today: String,
    name: String,
    focus: Option<(String, String)>,
}

fn start_ask(state: &AppState, kisi_id: i64, chat_id: Option<i64>, belge_id: Option<i64>) -> Result<AskStart, String> {
    let guard = state.vault.lock().unwrap();
    let vault = guard.as_ref().ok_or("Kasa kilitli.")?;
    let setting = |key: &str| vault.setting(key).map_err(|e| e.to_string());

    if setting(assistant::ENABLED_SETTING)?.as_deref() != Some("1") || setting(assistant::CONSENT_SETTING)?.as_deref() != Some("1") {
        return Err("Asistan kapalı. Asistan ayarlarından açabilirsiniz.".to_string());
    }
    let api_key = setting(assistant::KEY_SETTING)?.ok_or("API anahtarı girilmemiş. Asistan ayarlarından girin.")?;
    vault.person(kisi_id).map_err(|e| e.to_string())?.ok_or("Kişi bulunamadı.")?;

    let (messages, shown) = match chat_id {
        Some(id) => {
            let chat = vault.chat(id).map_err(|e| e.to_string())?.ok_or("Sohbet bulunamadı.")?;
            if chat.kisi_id != kisi_id {
                return Err("Bu sohbet başka bir kişiye ait.".to_string());
            }
            (
                serde_json::from_str(&chat.mesajlar).map_err(|e| e.to_string())?,
                serde_json::from_str(&chat.gorunum).map_err(|e| e.to_string())?,
            )
        }
        None => (Vec::new(), Vec::new()),
    };

    let focus = match belge_id {
        Some(id) => {
            let doc = vault.document_text(id).map_err(|e| e.to_string())?.ok_or("Belge bulunamadı.")?;
            if doc.kisi_id != kisi_id {
                return Err("Bu belge başka bir kişiye ait.".to_string());
            }
            let hint = format!("belge_id={id}, {}, {}", doc.tur, assistant::short_date(&doc.tarih));
            Some((hint, assistant::focus_label(&doc)))
        }
        None => None,
    };

    Ok(AskStart {
        api_key,
        messages,
        shown,
        today: vault.today().map_err(|e| e.to_string())?,
        name: setting(assistant::NAME_SETTING)?.unwrap_or_else(|| assistant::DEFAULT_NAME.to_string()),
        focus,
    })
}

fn run_tool(state: &AppState, kisi_id: i64, name: &str, input: &Value) -> (String, Option<String>, bool) {
    let guard = state.vault.lock().unwrap();
    let Some(vault) = guard.as_ref() else {
        return ("Kasa kilitli.".to_string(), None, true);
    };

    match name {
        "tahlil_degerleri" => {
            let query = input["aranan"].as_str().unwrap_or("").trim();
            if query.is_empty() {
                return ("'aranan' boş olamaz.".to_string(), None, true);
            }
            match vault.search_lab_values(kisi_id, query) {
                Ok(hits) => {
                    let (text, label) = assistant::lab_tool_result(query, &hits);
                    (text, Some(label), false)
                }
                Err(e) => (e.to_string(), None, true),
            }
        }
        "belgeleri_listele" => {
            let tur = input["tur"].as_str().unwrap_or("hepsi");
            let mut documents = Vec::new();
            for kind in ["tahlil", "radyoloji"] {
                if tur == "hepsi" || tur == kind {
                    match vault.list_documents(kisi_id, kind) {
                        Ok(found) => documents.extend(found),
                        Err(e) => return (e.to_string(), None, true),
                    }
                }
            }
            let (text, label) = assistant::documents_tool_result(&documents);
            (text, Some(label), false)
        }
        "belge_metni" => {
            let Some(id) = input["belge_id"].as_i64() else {
                return ("'belge_id' bir sayı olmalı.".to_string(), None, true);
            };
            let doc = match vault.document_text(id) {
                Ok(Some(doc)) if doc.kisi_id == kisi_id => doc,
                Ok(_) => return ("Bu kişide böyle bir belge yok.".to_string(), None, true),
                Err(e) => return (e.to_string(), None, true),
            };
            let (ad, soyad) = match vault.person(kisi_id) {
                Ok(Some(person)) => person,
                _ => return ("Kişi bulunamadı.".to_string(), None, true),
            };
            let text = assistant::without_identity(doc.metin.as_deref().unwrap_or(""), &ad, &soyad, &doc.tarih);
            let (result, label) = assistant::document_tool_result(id, &doc, &text);
            (result, Some(label), false)
        }
        _ => ("Bilinmeyen araç.".to_string(), None, true),
    }
}

#[tauri::command]
pub async fn assistant_ask(
    state: State<'_, AppState>,
    kisi_id: i64,
    chat_id: Option<i64>,
    question: String,
    belge_id: Option<i64>,
    on_event: Channel<AskEvent>,
) -> Result<AssistantReply, String> {
    let question = question.trim().to_string();
    if question.is_empty() {
        return Err("Soru boş olamaz.".to_string());
    }

    let start = start_ask(&state, kisi_id, chat_id, belge_id)?;
    let AskStart { api_key, mut messages, mut shown, today, name, focus } = start;
    messages.push(assistant::user_message(&question, focus.as_ref().map(|(hint, _)| hint.as_str())));

    let system = assistant::system_prompt(&today, &name);
    let client = assistant::client()?;
    let mut sent: Vec<String> = Vec::new();
    let mut answer = None;

    for _ in 0..assistant::MAX_TOOL_ROUNDS {
        let body = assistant::request_body(&system, &messages);
        let response = assistant::send(&client, &api_key, &body, |text| {
            let _ = on_event.send(AskEvent::Text { text: text.to_string() });
        })
        .await?;
        let content = assistant::echo_content(&response["content"]);
        let stop_reason = response["stop_reason"].as_str().unwrap_or("").to_string();

        if stop_reason == "tool_use" {
            let _ = on_event.send(AskEvent::Tool);
            let uses = assistant::tool_uses(&content);
            messages.push(assistant::assistant_turn(content, ""));
            let mut results = Vec::new();
            for (id, name, input) in uses {
                let (text, label, is_error) = run_tool(&state, kisi_id, &name, &input);
                if let Some(label) = label {
                    if !sent.contains(&label) {
                        sent.push(label);
                    }
                }
                results.push(serde_json::json!({
                    "type": "tool_result",
                    "tool_use_id": id,
                    "content": text,
                    "is_error": is_error,
                }));
            }
            messages.push(serde_json::json!({ "role": "user", "content": results }));
            continue;
        }

        let text = assistant::final_answer(&stop_reason, &content);
        messages.push(assistant::assistant_turn(content, &text));
        answer = Some(text);
        break;
    }

    let answer = answer.ok_or("Asistan cevabı tamamlayamadı. Soruyu biraz daha kısa sorup tekrar deneyin.")?;

    shown.push(ShownMessage {
        rol: "user".to_string(),
        metin: question.clone(),
        gonderilen: Vec::new(),
        belge: focus.map(|(_, label)| label),
    });
    shown.push(ShownMessage {
        rol: "assistant".to_string(),
        metin: answer.clone(),
        gonderilen: sent.clone(),
        belge: None,
    });

    let mesajlar = serde_json::to_string(&messages).map_err(|e| e.to_string())?;
    let gorunum = serde_json::to_string(&shown).map_err(|e| e.to_string())?;
    let mut guard = state.vault.lock().unwrap();
    let vault = guard.as_mut().ok_or("Kasa kilitlendi; cevap kaydedilemedi.")?;
    let saved_id = vault
        .save_chat(chat_id, kisi_id, &assistant::chat_title(&question), &mesajlar, &gorunum)
        .map_err(|e| e.to_string())?;

    Ok(AssistantReply { chat_id: saved_id, cevap: answer, gonderilen: sent })
}

pub fn serve_pdf<R: Runtime>(app: &AppHandle<R>, request: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let id = request
        .uri()
        .path()
        .strip_prefix("/doc/")
        .and_then(|rest| rest.parse::<i64>().ok());
    let Some(id) = id else {
        return plain_response(StatusCode::NOT_FOUND, "Bilinmeyen adres");
    };

    let state = app.state::<AppState>();
    let guard = state.vault.lock().unwrap();
    let Some(vault) = guard.as_ref() else {
        return plain_response(StatusCode::FORBIDDEN, "Kasa kilitli");
    };

    match vault.read_document_pdf(id) {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", "application/pdf")
            .header("Cache-Control", "no-store")
            .body(bytes)
            .unwrap(),
        Err(_) => plain_response(StatusCode::NOT_FOUND, "Belge bulunamadı"),
    }
}

fn plain_response(status: StatusCode, text: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .body(text.as_bytes().to_vec())
        .unwrap()
}

fn check_type_and_date(tur: &str, tarih: &str) -> Result<(), String> {
    if tur != "tahlil" && tur != "radyoloji" {
        return Err("Tür tahlil veya radyoloji olmalı.".to_string());
    }
    if tarih.len() != 10 {
        return Err("Tarih seçilmeli.".to_string());
    }
    Ok(())
}

fn save_document(vault: &mut Vault, bytes: &[u8], mut doc: NewDocument) -> Result<i64, String> {
    let stored_name = vault.store_file(bytes).map_err(|e| e.to_string())?;
    doc.kasa_dosyasi = stored_name.clone();

    match vault.add_document(&doc) {
        Ok(id) => Ok(id),
        Err(e) => {
            vault.remove_file(&stored_name);
            Err(e.to_string())
        }
    }
}

fn file_name(path: &str) -> String {
    match Path::new(path).file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => path.to_string(),
    }
}

fn non_empty(value: String) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
