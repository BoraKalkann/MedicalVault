use super::*;

fn value(ad: &str, deger: &str, birim: Option<&str>) -> LabValue {
    LabValue {
        ad: ad.to_string(),
        deger: deger.to_string(),
        birim: birim.map(str::to_string),
        idrar: false,
    }
}

fn urine(ad: &str, deger: &str, birim: Option<&str>) -> LabValue {
    LabValue { idrar: true, ..value(ad, deger, birim) }
}

#[test]
fn urine_panel_values_are_marked_and_named_separately() {
    let text = "25.06.2025
08:44:00 İDRAR TETKİKİ (TAM
OTOMATİK İDRAR
BİYOKİMYASI VE M
                - GLU Neg mg/dL NEGATİF - null
- PH 6 . 6,0-8,0 - null
                25.06.2025
08:44:00 Biyokimya
GLUKOZ 87 mg/dL 74 - 106
                30.10.2025
09:26 Tam İdrar Analizi (strip+mikroskopi)
GLUKOZ Negatif Negatif
                30.10.2025
09:26
Glukoz (serum/plazma) 91.71 mg/dL 74 - 106
                10.01.2026
10:00 İdrarda Mikroalbümin 12 mg/L 0 - 30
";
    let values = lab_values(text);
    assert_eq!(
        values,
        vec![
            urine("GLU", "Neg", Some("mg/dL")),
            urine("PH", "6", None),
            value("GLUKOZ", "87", Some("mg/dL")),
            urine("GLUKOZ", "Negatif", None),
            value("Glukoz (serum/plazma)", "91.71", Some("mg/dL")),
            urine("İdrarda Mikroalbümin", "12", Some("mg/L")),
        ]
    );

    assert_eq!(values[3].display_name(), "GLUKOZ (idrar)");
    assert_eq!(values[2].display_name(), "GLUKOZ");
    let names = LabNames::learn(&values);
    assert_ne!(names.key(&values[3]), names.key(&values[2]));
    assert_eq!(names.key(&values[0]), names.key(&values[3]));
    assert_eq!(names.key(&values[2]), names.key(&values[4]));
    assert_eq!(values[5].display_name(), "İdrarda Mikroalbümin");

    assert_eq!(found(text, "idrar glukoz"), vec!["GLU (idrar)", "GLUKOZ (idrar)"]);
    assert_eq!(found(text, "glukoz"), vec!["GLU (idrar)", "GLUKOZ", "GLUKOZ (idrar)", "Glukoz (serum/plazma)"]);
}

fn found(text: &str, query: &str) -> Vec<String> {
    let values = lab_values(text);
    let names = LabNames::learn(&values);
    let search = names.search(query);
    let mut found: Vec<String> = Vec::new();
    for value in &values {
        if names.matches(&search, value) && !found.contains(&value.display_name()) {
            found.push(value.display_name());
        }
    }
    found
}

#[test]
fn spellings_of_the_same_test_share_a_key() {
    let text = "Ferritin (FERR) 50 ng/mL 10 - 120\nHemoglobin (HGB) 13.5 g/dL 12 - 16\n\
                Ort.eritrosit hgb. kons.(MCHC) 33 g/dL 32 - 36\nHemoglobin A1c 5.4 % 4 - 6\n\
                Ferritin 40 ng/mL 10 - 120\nHemoglobin 13 g/dL 12 - 16\nHGB 14 g/dL 12 - 16\nFERR 45 ng/mL 10 - 120\n";
    let values = lab_values(text);
    let names = LabNames::learn(&values);
    let key = |index: usize| names.key(&values[index]);

    assert_eq!(key(0), "ferritin");
    assert_eq!(key(4), "ferritin");
    assert_eq!(key(7), "ferritin");
    assert_eq!(key(1), "hemoglobin");
    assert_eq!(key(5), "hemoglobin");
    assert_eq!(key(6), "hemoglobin");
    assert_ne!(key(3), "hemoglobin");
    assert_ne!(key(2), "hemoglobin");

    assert_eq!(found(text, "HGB"), vec!["Hemoglobin (HGB)", "Hemoglobin", "HGB"]);
    assert_eq!(found(text, "ferr"), vec!["Ferritin (FERR)", "Ferritin", "FERR"]);
    let hemo = found(text, "hemoglobin");
    assert!(hemo.contains(&"HGB".to_string()) && hemo.contains(&"Hemoglobin A1c".to_string()));
    let search = names.search("hemoglobin");
    assert!(names.is_exact(&search, &values[6]));
    assert!(!names.is_exact(&search, &values[3]));
}

#[test]
fn known_codes_merge_without_a_spelled_out_name() {
    let values = lab_values("HGB 14 g/dL 12 - 16\nHemoglobin 13 g/dL 12 - 16\n");
    let names = LabNames::learn(&values);
    assert_eq!(names.key(&values[0]), names.key(&values[1]));
}

#[test]
fn ambiguous_codes_and_descriptions_are_not_merged() {
    let values = lab_values("Alfa Testi (XY) 1 mg/dL\nBeta Testi (XY) 2 mg/dL\nXY 3 mg/dL\n");
    let names = LabNames::learn(&values);
    assert_eq!(names.key(&values[2]), "xy");

    let values = lab_values(
        "Glukoz (Açlık) 90 mg/dL\nGlukoz 91 mg/dL\nLdl Kolesterol (direkt) 120 mg/dL\nLDL Kolesterol 118 mg/dL\n\
         Gama Glutamil Transferaz (ggt) (serum/plazma) 13 U/L\nGGT 15 U/L\nNötrofil (NE#) 3.1 10^3/uL\nNötrofil (NE%) 55 %\n",
    );
    let names = LabNames::learn(&values);
    let key = |index: usize| names.key(&values[index]);
    assert_ne!(key(0), key(1));
    assert_ne!(key(2), key(3));
    assert_eq!(key(4), "gama glutamil transferaz");
    assert_eq!(key(5), key(4));
    assert_ne!(key(6), key(7));
    assert_eq!(names.search("NE#").key, key(6));
    assert_eq!(found("Nötrofil (NE#) 3.1 10^3/uL\nNötrofil (NE%) 55 %\nNE# 2.9 10^3/uL\n", "ne#"), vec!["Nötrofil (NE#)", "NE#"]);
}

#[test]
fn value_key_ignores_decimal_spelling() {
    assert_eq!(value_key("1,52"), value_key("1.520"));
    assert_eq!(value_key("2.180"), value_key("2.18"));
    assert_ne!(value_key("1.52"), value_key("1.5"));
    assert_eq!(value_key("NEGATİF"), value_key("negatif"));
    assert_eq!(value_key("<0.5"), "<0.5");
}

#[test]
fn best_title_is_the_full_name_with_its_code() {
    assert!(better_title("Hemoglobin (HGB)", "HGB"));
    assert!(better_title("Hemoglobin", "HGB"));
    assert!(!better_title("HGB", "Hemoglobin (HGB)"));
    assert!(!better_title("Glukoz (serum/plazma)", "GLUKOZ"));
}

#[test]
fn reads_plain_timed_and_sub_test_lines() {
    let text = "Tarih Tahlil Sonuç Sonuç\nBirimi Referans\nDeğeri\n27.11.2025\n\
                HDL Kolesterol 58 mg/dL 35 - 65\n\
                09:50:00 Hdl Kolesterol 68.38 mg/dL 45 - 65\n\
                09:50:00 Ldl Kolesterol (direkt)\n\
                - LDL kolesterol 206.5200 mg/dL  <      100\n\
                - VLDL kolesterol 31,2 mg/dL\n\
                Bazofil Sayısı (BA#) 0.1 10^3/µL 0 - 00.7\n";
    assert_eq!(
        lab_values(text),
        vec![
            value("HDL Kolesterol", "58", Some("mg/dL")),
            value("Hdl Kolesterol", "68.38", Some("mg/dL")),
            value("LDL kolesterol", "206.5200", Some("mg/dL")),
            value("VLDL kolesterol", "31,2", Some("mg/dL")),
            value("Bazofil Sayısı (BA#)", "0.1", Some("10^3/µL")),
        ]
    );
}

#[test]
fn joins_name_split_over_two_lines() {
    let text = "30.10.2025\n09:50:00 Kolesterol\n(serum/plazma) 306.1 mg/dL 0 - 200\n30.10.2025\n";
    assert_eq!(lab_values(text), vec![value("Kolesterol (serum/plazma)", "306.1", Some("mg/dL"))]);
}

#[test]
fn joins_sub_test_name_split_over_two_lines() {
    let text = "- Kreatinin 0.647 mg/dL 0,55 - 1,02\n- Tahmini Glomerüler\nFiltrasyon Hızı 89.57 mL/dk/1.73  >      90\n\
                - Transferrin\nSatürasyonu 26,643\n30.10.2025\n";
    assert_eq!(
        lab_values(text),
        vec![
            value("Kreatinin", "0.647", Some("mg/dL")),
            value("Tahmini Glomerüler Filtrasyon Hızı", "89.57", Some("mL/dk/1.73")),
            value("Transferrin Satürasyonu", "26,643", None),
        ]
    );
}

#[test]
fn joins_name_split_over_many_lines_when_value_line_starts_with_number() {
    let text = "30.10.2025\n09:26 Gama Glutamil\nTransferaz (ggt)\n(serum/plazma)\n 13 U/L  <      38\n\
                30.04.2025\n09:00 Sodyum (Serum, Plazma, Vücut\nSıvılarında, Herbiri)\n 139 mEq/L 135 - 145\n\
                30.04.2025\n";
    assert_eq!(
        lab_values(text),
        vec![
            value("Gama Glutamil Transferaz (ggt) (serum/plazma)", "13", Some("U/L")),
            value("Sodyum (Serum, Plazma, Vücut Sıvılarında, Herbiri)", "139", Some("mEq/L")),
        ]
    );
}

#[test]
fn page_footer_is_not_joined_with_phone_number() {
    let text = "CLA. Bulanık COL. Amber\nenabiz.gov.tr\n0 850 240 03 03\n Sayfa 1 / 2\nSpesifik Gravite - 1.015\n";
    assert_eq!(lab_values(text), vec![value("Spesifik Gravite", "1.015", None)]);
}

#[test]
fn reference_overflow_line_is_not_a_test() {
    let text = "e-GFR 9.51 mL/min/1.7\n90 - 122 Normal GFR : >90 Hafif Derecede Azalma\n";
    assert_eq!(lab_values(text), vec![value("e-GFR", "9.51", Some("mL/min/1.7"))]);
}

#[test]
fn panel_header_is_not_joined_with_next_test() {
    let text = "08:53 Tam Kan Sayımı (Hemogram)\nBazofil Sayısı (BA#) 0.1 10^3/µL 0 - 00.7\n\
                09:50:00 Ldl Kolesterol (direkt)\n- LDL kolesterol 206.52 mg/dL < 100\n";
    assert_eq!(
        lab_values(text),
        vec![
            value("Bazofil Sayısı (BA#)", "0.1", Some("10^3/µL")),
            value("LDL kolesterol", "206.52", Some("mg/dL")),
        ]
    );
}

#[test]
fn reads_values_without_unit_and_word_values() {
    let text = "ERITROSIT 7 0 - 3\nDANSITE 1.012\nBILIRUBİN Negatif Negatif\nPROTEIN 2+ Negatif\n\
                - UBG Normal mg/dL NORMAL - null\n- SG 1019 . <1.030 - null\n- WBC 4 HPF <5/HPF - null\n";
    assert_eq!(
        lab_values(text),
        vec![
            value("ERITROSIT", "7", None),
            value("DANSITE", "1.012", None),
            value("BILIRUBİN", "Negatif", None),
            value("PROTEIN", "2+", None),
            value("UBG", "Normal", Some("mg/dL")),
            value("SG", "1019", None),
            value("WBC", "4", Some("HPF")),
        ]
    );
}

#[test]
fn number_inside_name_is_not_the_value() {
    assert_eq!(lab_values("CA 125 15.2 U/mL 0 - 35"), vec![value("CA 125", "15.2", Some("U/mL"))]);
    assert_eq!(lab_values("Vitamin B12 350 pg/mL 197 - 771"), vec![value("Vitamin B12", "350", Some("pg/mL"))]);
}

#[test]
fn skips_lines_that_are_not_results() {
    let text = "08:53 Tam Kan Sayımı (Hemogram)\n23.03.2026\n0 850 240 03 03\nenabiz.gov.tr\n Sayfa 1 / 2\nSeite 2 / 4\n\
                Tarih: 20.05.2025 Doğum Tarihi: 01.01.1970\nCOLOR Light Yellow . SARI - null\n";
    assert!(lab_values(text).is_empty());
}

#[test]
fn query_matches_start_of_words_without_turkish_characters() {
    let text = "HDL Kolesterol 58 mg/dL 35 - 65\nLDL Kolesterol 79 mg/dL 50 - 150\n\
                - VLDL kolesterol 31,2 mg/dL\nKolesterol (CHOL) 171 mg/dL 0 - 200\n\
                HDL Kolesterol 58 mg/dL 35 - 65\nGlukoz (Açlık) 90 mg/dL 74 - 106\nÜre 25 mg/dL 17 - 43\n";

    let names = |query: &str| found(text, query);
    assert_eq!(names("hdl"), vec!["HDL Kolesterol"]);
    assert_eq!(names("ldl"), vec!["LDL Kolesterol"]);
    assert_eq!(names("koles").len(), 4);
    assert_eq!(names("chol"), vec!["Kolesterol (CHOL)"]);
    assert_eq!(names("aclik glukoz"), vec!["Glukoz (Açlık)"]);
    assert_eq!(names("ure"), vec!["Üre"]);
    assert!(names("").is_empty());
    assert!(names("ferritin").is_empty());
}

#[test]
fn group_key_ignores_case_and_signs() {
    assert_eq!(group_key("HDL Kolesterol"), group_key("Hdl Kolesterol"));
    assert_eq!(group_key("Kolesterol (CHOL)"), "kolesterol chol");
}
