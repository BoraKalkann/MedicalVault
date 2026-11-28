use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::crypto::{self, KEY_LEN, SALT_LEN};

const KEY_FILE: &str = "kasa.json";
const KEY_TEMP_FILE: &str = "kasa.json.tmp";
const MAX_ATTEMPTS: u32 = 5;
const LOCK_SECONDS: u64 = 60;

#[derive(Serialize, Deserialize)]
pub struct KeyFile {
    version: u32,
    argon_memory_kib: u32,
    argon_iterations: u32,
    pin_salt: String,
    pin_wrapped_key: String,
    recovery_salt: String,
    recovery_wrapped_key: String,
    failed_attempts: u32,
    locked_until: u64,
}

pub fn is_valid_pin(pin: &str) -> bool {
    pin.len() == 6 && pin.chars().all(|c| c.is_ascii_digit())
}

pub fn exists(data_dir: &Path) -> bool {
    data_dir.join(KEY_FILE).exists()
}

pub fn create(pin: &str) -> Result<(KeyFile, [u8; KEY_LEN], String), String> {
    if !is_valid_pin(pin) {
        return Err("PIN tam 6 rakam olmalı.".to_string());
    }

    let master_key: [u8; KEY_LEN] = crypto::random_bytes().map_err(|e| e.to_string())?;
    let recovery_code = crypto::new_recovery_code().map_err(|e| e.to_string())?;

    let recovery_salt: [u8; SALT_LEN] = crypto::random_bytes().map_err(|e| e.to_string())?;
    let normalized = crypto::normalize_recovery_code(&recovery_code);
    let recovery_wrapped = wrap(&master_key, &normalized, &recovery_salt, crypto::ARGON_MEMORY_KIB, crypto::ARGON_ITERATIONS)?;

    let mut key_file = KeyFile {
        version: 1,
        argon_memory_kib: crypto::ARGON_MEMORY_KIB,
        argon_iterations: crypto::ARGON_ITERATIONS,
        pin_salt: String::new(),
        pin_wrapped_key: String::new(),
        recovery_salt: hex::encode(recovery_salt),
        recovery_wrapped_key: recovery_wrapped,
        failed_attempts: 0,
        locked_until: 0,
    };

    key_file.set_pin(&master_key, pin)?;

    Ok((key_file, master_key, recovery_code))
}

impl KeyFile {
    pub fn load(data_dir: &Path) -> Result<KeyFile, String> {
        let text = fs::read_to_string(data_dir.join(KEY_FILE)).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| e.to_string())
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;

        let temp_path = data_dir.join(KEY_TEMP_FILE);
        let file = fs::File::create(&temp_path).map_err(|e| e.to_string())?;
        std::io::Write::write_all(&mut &file, text.as_bytes()).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);

        fs::rename(&temp_path, data_dir.join(KEY_FILE)).map_err(|e| e.to_string())
    }

    pub fn unlock_with_pin(&mut self, data_dir: &Path, pin: &str) -> Result<[u8; KEY_LEN], String> {
        let now = unix_now();
        if self.locked_until > now {
            let wait = self.locked_until - now;
            return Err(format!("Çok fazla yanlış deneme. {wait} saniye sonra tekrar deneyin."));
        }

        let attempt = unwrap(&self.pin_wrapped_key, pin, &self.pin_salt, self.argon_memory_kib, self.argon_iterations);

        match attempt {
            Ok(master_key) => {
                if self.failed_attempts != 0 || self.locked_until != 0 {
                    self.failed_attempts = 0;
                    self.locked_until = 0;
                    self.save(data_dir)?;
                }
                Ok(master_key)
            }
            Err(_) => {
                self.failed_attempts += 1;
                if self.failed_attempts >= MAX_ATTEMPTS {
                    self.failed_attempts = 0;
                    self.locked_until = now + LOCK_SECONDS;
                    self.save(data_dir)?;
                    return Err(format!("Çok fazla yanlış deneme. {LOCK_SECONDS} saniye sonra tekrar deneyin."));
                }
                self.save(data_dir)?;
                let remaining = MAX_ATTEMPTS - self.failed_attempts;
                Err(format!("PIN yanlış. Kalan deneme hakkı: {remaining}"))
            }
        }
    }

    pub fn unlock_with_recovery(&self, code: &str) -> Result<[u8; KEY_LEN], String> {
        let normalized = crypto::normalize_recovery_code(code);
        unwrap(&self.recovery_wrapped_key, &normalized, &self.recovery_salt, self.argon_memory_kib, self.argon_iterations)
            .map_err(|_| "Kurtarma kodu yanlış.".to_string())
    }

    pub fn set_pin(&mut self, master_key: &[u8; KEY_LEN], new_pin: &str) -> Result<(), String> {
        if !is_valid_pin(new_pin) {
            return Err("PIN tam 6 rakam olmalı.".to_string());
        }
        let salt: [u8; SALT_LEN] = crypto::random_bytes().map_err(|e| e.to_string())?;
        self.pin_wrapped_key = wrap(master_key, new_pin, &salt, self.argon_memory_kib, self.argon_iterations)?;
        self.pin_salt = hex::encode(salt);
        self.failed_attempts = 0;
        self.locked_until = 0;
        Ok(())
    }
}

fn wrap(master_key: &[u8; KEY_LEN], secret: &str, salt: &[u8], memory_kib: u32, iterations: u32) -> Result<String, String> {
    let wrapping_key = crypto::derive_key(secret, salt, memory_kib, iterations).map_err(|e| e.to_string())?;
    let wrapped = crypto::encrypt(&wrapping_key, master_key).map_err(|e| e.to_string())?;
    Ok(hex::encode(wrapped))
}

fn unwrap(wrapped_hex: &str, secret: &str, salt_hex: &str, memory_kib: u32, iterations: u32) -> Result<[u8; KEY_LEN], String> {
    let salt = hex::decode(salt_hex).map_err(|e| e.to_string())?;
    let wrapped = hex::decode(wrapped_hex).map_err(|e| e.to_string())?;

    let wrapping_key = crypto::derive_key(secret, &salt, memory_kib, iterations).map_err(|e| e.to_string())?;
    let master = crypto::decrypt(&wrapping_key, &wrapped).map_err(|e| e.to_string())?;

    let master_key: [u8; KEY_LEN] = master.try_into().map_err(|_| "ana anahtar boyu yanlış".to_string())?;
    Ok(master_key)
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
#[path = "auth_test.rs"]
mod tests;
