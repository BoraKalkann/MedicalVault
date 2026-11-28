#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assistant;
mod auth;
mod blocklist;
mod commands;
mod crypto;
mod db;
mod lab;
mod pdf;
mod startup;

use std::sync::Mutex;
use tauri::Manager;

use commands::AppState;

fn main() {
    let exe_path = std::env::current_exe().expect("exe'nin yolu bulunamadı");
    let exe_dir = exe_path.parent().expect("exe'nin klasörü bulunamadı").to_path_buf();
    let data_dir = exe_dir.join("MedVault-Data");
    if !startup::can_start(&exe_dir, &data_dir) {
        return;
    }

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri::plugin::Builder::<tauri::Wry>::new("gezinme").on_navigation(|_, url| allowed_page(url)).build())
        .register_asynchronous_uri_scheme_protocol("vault", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            std::thread::spawn(move || {
                responder.respond(commands::serve_pdf(&app, &request));
            });
        })
        .setup(move |app| {
            app.manage(AppState {
                data_dir,
                vault: Mutex::new(None),
                pending_setup: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::setup_begin,
            commands::setup_finish,
            commands::unlock,
            commands::recover,
            commands::change_pin,
            commands::list_people,
            commands::add_person,
            commands::update_person,
            commands::delete_person,
            commands::list_documents,
            commands::import_pdf,
            commands::add_manual_pdf,
            commands::get_document,
            commands::search_documents,
            commands::search_lab_values,
            commands::update_document,
            commands::delete_document,
            commands::assistant_status,
            commands::assistant_save_key,
            commands::assistant_delete_key,
            commands::assistant_set_enabled,
            commands::assistant_accept,
            commands::assistant_set_name,
            commands::assistant_chats,
            commands::assistant_chat,
            commands::assistant_delete_history,
            commands::assistant_ask,
        ])
        .run(tauri::generate_context!())
        .expect("MedVault başlatılamadı");
}

fn allowed_page(url: &tauri::Url) -> bool {
    match url.host_str() {
        Some("tauri.localhost") => true,
        Some("localhost") => cfg!(debug_assertions) || url.scheme() == "tauri",
        _ => false,
    }
}

#[cfg(test)]
#[path = "main_test.rs"]
mod tests;
