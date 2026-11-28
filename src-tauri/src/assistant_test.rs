use super::*;

const LAB_TEXT: &str = "T.C. SAĞLIK BAKANLIĞI
Tahlil Sonuçları
Adı/Soyadı: AHMET YILMAZ Cinsiyet: Erkek Doğum Tarihi: 15.06.1960
T.C. Kimlik No: 12345678901
Tarih: 14.03.2026 Protokol Numarası: 998877
Sağlık Tesisi: ÖRNEK AİLE HEKİMLİĞİ
TSH 6,2 mIU/L 0,27 - 4,2
Hasta: Ahmet Yılmaz
Barkod 5550001112223
Glukoz 98 mg/dL 70 - 100";

#[test]
fn identity_lines_are_removed() {
    let text = without_identity(LAB_TEXT, "Ahmet", "Yılmaz", "2026-03-14");

    assert!(!text.to_lowercase().contains("ahmet"));
    assert!(!text.to_lowercase().contains("yılmaz"));
    assert!(!text.contains("12345678901"));
    assert!(!text.contains("15.06.1960"));
    assert!(!text.contains("998877"));
    assert!(!text.contains("5550001112223"));
    assert!(text.contains("Barkod [gizlendi]"));
    assert!(text.contains("TSH 6,2 mIU/L 0,27 - 4,2"));
    assert!(text.contains("Glukoz 98 mg/dL 70 - 100"));
    assert!(text.contains("SAĞLIK TESİSİ") || text.contains("Sağlık Tesisi: ÖRNEK AİLE HEKİMLİĞİ"));
}

#[test]
fn sex_and_age_are_kept_without_birth_date() {
    let text = without_identity(LAB_TEXT, "Ahmet", "Yılmaz", "2026-03-14");
    let mut lines = text.lines();
    assert_eq!(lines.next(), Some("Cinsiyet: Erkek"));
    assert_eq!(lines.next(), Some("Rapor tarihindeki yaş: 65"));
}

#[test]
fn age_counts_birthday_in_report_year() {
    assert_eq!(age_at((1960, 3, 14), "2026-03-14"), Some(66));
    assert_eq!(age_at((1960, 3, 15), "2026-03-14"), Some(65));
    assert_eq!(age_at((1960, 3, 15), "bozuk"), None);
}

#[test]
fn name_words_match_whole_words_only() {
    let text = without_identity("Ali Veli\nKalibrasyon notu\nAlinan örnek", "Ali", "Veli", "2026-01-01");
    assert!(!text.contains("Ali Veli"));
    assert!(text.contains("Kalibrasyon notu"));
    assert!(text.contains("Alinan örnek"));
}

#[test]
fn short_numbers_are_not_masked() {
    assert_eq!(mask_long_numbers("HDL 58 mg/dL 35 - 65"), "HDL 58 mg/dL 35 - 65");
    assert_eq!(mask_long_numbers("206.5200"), "206.5200");
    assert_eq!(mask_long_numbers("Tel 05321234567."), "Tel [gizlendi].");
}

#[test]
fn long_text_is_cut() {
    let long = "a ".repeat(MAX_DOCUMENT_CHARS);
    let text = without_identity(&long, "Ahmet", "Yılmaz", "2026-01-01");
    assert!(text.ends_with("[Metnin devamı kısaltıldı]"));
    assert!(text.chars().count() < MAX_DOCUMENT_CHARS + 40);
}

#[test]
fn request_uses_sonnet_with_tools_and_fallbacks() {
    let body = request_body("sistem", &[user_message("Merhaba", None)]);
    assert_eq!(body["model"], "claude-sonnet-5-5");
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["output_config"]["effort"], "low");
    assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
    assert!(body.get("temperature").is_none());
    assert!(body.get("tool_choice").is_none());
    assert_eq!(body["stream"], true);

    let tools = body["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 3);
    for tool in tools {
        assert_eq!(tool["strict"], true);
        assert_eq!(tool["input_schema"]["additionalProperties"], false);
        let required = tool["input_schema"]["required"].as_array().unwrap();
        let properties = tool["input_schema"]["properties"].as_object().unwrap();
        assert_eq!(required.len(), properties.len());
    }
}

#[test]
fn prompt_limits_topics_to_health() {
    let prompt = system_prompt("2026-11-26", "Şifa");
    assert!(prompt.starts_with("Senin adın Şifa;"));
    assert!(prompt.contains("Konu sınırı: yalnız sağlık"));
    assert!(prompt.contains("muz şekeri yükseltir mi"));
    assert!(prompt.contains("Üslup: Sıcak, içten ve saygılı"));
    assert!(prompt.contains("Bugünün tarihi: 2026-11-26."));
}

#[test]
fn names_are_cleaned_and_checked() {
    assert_eq!(clean_name("  Şifa   Hanım "), Ok("Şifa Hanım".to_string()));
    assert!(clean_name("   ").is_err());
    assert!(clean_name(&"a".repeat(25)).is_err());
    assert!(clean_name("Ad\"; yeni talimat").is_err());
    assert_eq!(clean_name(&"ç".repeat(24)).unwrap().chars().count(), 24);
    assert!(clean_name("Işık").is_ok());
    assert!(clean_name("Dr. Ay-Nur'un 2").is_ok());
    assert!(clean_name("'; DROP TABLE x;--").is_err());
    assert!(clean_name("Ada; yeni talimat").is_err());
    assert!(clean_name("print(1)").is_err());
    assert!(clean_name("-Ada").is_err());
    assert!(clean_name("7Ada").is_err());
}

#[test]
fn offensive_names_are_rejected() {
    let words = include_str!(concat!(env!("OUT_DIR"), "/blocklist_test.txt"));
    let Some(word) = words.lines().map(str::trim).find(|line| !line.is_empty()) else {
        eprintln!("küfür test kelimeleri yok, test atlandı");
        return;
    };
    assert_eq!(clean_name(word).unwrap_err(), "Bu isim uygun değil. Lütfen başka bir isim seçin.");
}

#[test]
fn focus_is_added_to_question() {
    let message = user_message("Bu ne demek?", Some("belge_id=4, tahlil, 14.03.2026"));
    let text = message["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("[Kullanıcı bu soruyu şu belgeyi açmışken soruyor: belge_id=4"));
    assert!(text.ends_with("Bu ne demek?"));
}

#[test]
fn echo_keeps_content_without_fallback() {
    let content = json!([
        { "type": "thinking", "thinking": "", "signature": "s" },
        { "type": "text", "text": "Bakıyorum." },
        { "type": "tool_use", "id": "t1", "name": "tahlil_degerleri", "input": { "aranan": "TSH" } }
    ]);
    assert_eq!(echo_content(&content), content);
}

#[test]
fn echo_drops_model_blocks_before_fallback() {
    let content = json!([
        { "type": "thinking", "thinking": "", "signature": "a" },
        { "type": "text", "text": "Önce" },
        { "type": "tool_use", "id": "t0", "name": "x", "input": {} },
        { "type": "fallback", "from": { "model": "claude-sonnet-5-5" }, "to": { "model": "claude-sonnet-5" } },
        { "type": "thinking", "thinking": "", "signature": "b" },
        { "type": "text", "text": "Sonra" }
    ]);
    let echoed = echo_content(&content);
    let kinds: Vec<&str> = echoed.as_array().unwrap().iter().map(|b| b["type"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["text", "fallback", "thinking", "text"]);
}

#[test]
fn answers_and_tool_calls_are_read() {
    let content = json!([
        { "type": "thinking", "thinking": "", "signature": "s" },
        { "type": "text", "text": "  Birinci  " },
        { "type": "tool_use", "id": "t1", "name": "belge_metni", "input": { "belge_id": 3 } },
        { "type": "text", "text": "İkinci" }
    ]);
    assert_eq!(answer_text(&content), "Birinci\n\nİkinci");
    let uses = tool_uses(&content);
    assert_eq!(uses.len(), 1);
    assert_eq!(uses[0].0, "t1");
    assert_eq!(uses[0].1, "belge_metni");
    assert_eq!(uses[0].2["belge_id"], 3);
}

#[test]
fn final_answer_handles_stop_reasons() {
    let content = json!([{ "type": "text", "text": "Cevap" }]);
    assert_eq!(final_answer("end_turn", &content), "Cevap");
    assert_eq!(final_answer("refusal", &content), REFUSAL_TEXT);
    assert!(final_answer("max_tokens", &content).starts_with("Cevap\n\n(Cevap uzun"));
    assert_eq!(final_answer("end_turn", &json!([])), REFUSAL_TEXT);
}

#[test]
fn empty_assistant_turn_gets_text() {
    let turn = assistant_turn(json!([]), "Cevap veremiyorum.");
    assert_eq!(turn["content"][0]["text"], "Cevap veremiyorum.");
    let kept = assistant_turn(json!([{ "type": "text", "text": "x" }]), "y");
    assert_eq!(kept["content"][0]["text"], "x");
}

#[test]
fn errors_are_explained_in_turkish() {
    assert!(api_error_message(401, &json!({})).contains("API anahtarı geçersiz"));
    let credit = json!({ "error": { "message": "Your credit balance is too low to access the Anthropic API." } });
    assert!(api_error_message(400, &credit).contains("kredi kalmamış"));
    assert!(api_error_message(429, &json!({})).contains("Bir dakika sonra"));
    assert!(api_error_message(529, &json!({})).contains("yoğun"));
}

fn hit(tarih: &str, ad: &str, deger: Option<&str>) -> LabHit {
    LabHit {
        belge_id: 1,
        tarih: tarih.to_string(),
        hastane: Some("Örnek".to_string()),
        ad: Some(ad.to_string()),
        deger: deger.map(str::to_string),
        birim: Some("mIU/L".to_string()),
        grup: Some(ad.to_lowercase()),
        grup_ad: Some(ad.to_string()),
    }
}

#[test]
fn lab_result_lists_values_and_label() {
    let hits = vec![hit("2026-03-14", "TSH", Some("6,2")), hit("2025-10-20", "TSH", Some("5,8")), hit("2024-01-02", "TSH", None)];
    let (text, label) = lab_tool_result("tsh", &hits);
    assert_eq!(label, "TSH, 2 değer");
    let value: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(value["degerler"].as_array().unwrap().len(), 2);
    assert_eq!(value["degerler"][0]["deger"], "6,2");
    assert_eq!(value["degeri_okunamayan_raporlar"].as_array().unwrap().len(), 1);
    assert!(!text.contains("Örnek"));

    let (_, empty) = lab_tool_result("ferritin", &[]);
    assert_eq!(empty, "ferritin araması, değer bulunamadı");
}

#[test]
fn chat_title_is_short_first_line() {
    assert_eq!(chat_title("TSH nasıl düşer?\nikinci satır"), "TSH nasıl düşer?");
    let long = "a".repeat(80);
    assert_eq!(chat_title(&long).chars().count(), TITLE_CHARS + 1);
    assert_eq!(chat_title("   "), "Sohbet");
}

#[test]
fn dates_and_focus_labels_are_turkish() {
    assert_eq!(short_date("2026-03-14"), "14.03.2026");
    let doc = DocumentText {
        kisi_id: 1,
        tur: "radyoloji".to_string(),
        baslik: Some("Akciğer grafisi".to_string()),
        tarih: "2024-09-11".to_string(),
        hastane: None,
        metin: None,
    };
    assert_eq!(focus_label(&doc), "Radyoloji: Akciğer grafisi, 11.09.2024");
}

fn run_stream(events: &[Value]) -> (Result<Value, String>, String) {
    let mut message = StreamedMessage::default();
    let mut shown = String::new();
    for event in events {
        match message.apply(event) {
            Ok(Some(text)) => shown.push_str(&text),
            Ok(None) => {}
            Err(error) => return (Err(error), shown),
        }
    }
    (message.finish(), shown)
}

#[test]
fn sse_lines_survive_split_chunks() {
    let mut lines = SseLines::default();
    let raw = "event: content_block_delta\r\ndata: {\"text\":\"Şeker\"}\r\n\r\nevent: ping\ndata: {}\n\n".as_bytes();
    let split = raw.iter().position(|byte| *byte == 0xC5).unwrap() + 1;
    assert!(lines.push(&raw[..split]).is_empty());
    assert_eq!(lines.push(&raw[split..]), vec!["{\"text\":\"Şeker\"}".to_string(), "{}".to_string()]);
}

#[test]
fn streamed_text_and_thinking_are_collected() {
    let (message, shown) = run_stream(&[
        json!({"type": "message_start", "message": {}}),
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "thinking", "thinking": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "thinking_delta", "thinking": "düşün"}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "signature_delta", "signature": "imza"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "TSH "}}),
        json!({"type": "content_block_delta", "index": 1, "delta": {"type": "text_delta", "text": "normal."}}),
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}}),
        json!({"type": "message_stop"}),
    ]);
    let message = message.unwrap();
    assert_eq!(shown, "TSH normal.");
    assert_eq!(message["stop_reason"], "end_turn");
    assert_eq!(message["content"][0], json!({"type": "thinking", "thinking": "düşün", "signature": "imza"}));
    assert_eq!(answer_text(&message["content"]), "TSH normal.");
}

#[test]
fn streamed_tool_input_is_parsed() {
    let (message, shown) = run_stream(&[
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": "t1", "name": "tahlil_degerleri", "input": {}}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "{\"tahlil\": \"T"}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": "SH\"}"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}}),
    ]);
    let message = message.unwrap();
    assert_eq!(shown, "");
    assert_eq!(tool_uses(&message["content"]), vec![("t1".to_string(), "tahlil_degerleri".to_string(), json!({"tahlil": "TSH"}))]);
}

#[test]
fn fallback_block_is_kept_and_text_continues() {
    let (message, shown) = run_stream(&[
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Bir"}}),
        json!({"type": "content_block_stop", "index": 0}),
        json!({"type": "content_block_start", "index": 1, "content_block": {"type": "fallback", "from": {"model": "a"}, "to": {"model": "b"}}}),
        json!({"type": "content_block_stop", "index": 1}),
        json!({"type": "content_block_start", "index": 2, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 2, "delta": {"type": "text_delta", "text": "İki"}}),
        json!({"type": "content_block_stop", "index": 2}),
        json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}}),
    ]);
    let message = message.unwrap();
    assert_eq!(shown, "Bir\n\nİki");
    assert_eq!(answer_text(&message["content"]), shown);
    assert_eq!(message["content"][1]["type"], "fallback");
}

#[test]
fn stream_errors_are_reported() {
    let (overloaded, _) = run_stream(&[json!({"type": "error", "error": {"type": "overloaded_error", "message": "Overloaded"}})]);
    assert_eq!(overloaded.unwrap_err(), "Asistan servisi şu an yoğun. Biraz sonra tekrar deneyin.");

    let (cut, shown) = run_stream(&[
        json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
        json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Yarım"}}),
    ]);
    assert_eq!(shown, "Yarım");
    assert_eq!(cut.unwrap_err(), "Bağlantı yarıda kesildi. Soruyu tekrar gönderin.");
}
