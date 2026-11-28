use std::error::Error;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::Aead;
use chacha20poly1305::{Key, KeyInit, XChaCha20Poly1305, XNonce};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;

pub const ARGON_MEMORY_KIB: u32 = 64 * 1024;
pub const ARGON_ITERATIONS: u32 = 10;

const RECOVERY_ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
const RECOVERY_LEN: usize = 20;

pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|_| "rastgele sayı üretilemedi")?;
    Ok(bytes)
}

pub fn derive_key(secret: &str, salt: &[u8], memory_kib: u32, iterations: u32) -> Result<[u8; KEY_LEN]> {
    let params = Params::new(memory_kib, iterations, 1, Some(KEY_LEN))
        .map_err(|_| "geçersiz Argon2 ayarı")?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = [0u8; KEY_LEN];
    argon
        .hash_password_into(secret.as_bytes(), salt, &mut key)
        .map_err(|_| "anahtar türetilemedi")?;
    Ok(key)
}

pub fn encrypt(key: &[u8; KEY_LEN], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let nonce_bytes: [u8; NONCE_LEN] = random_bytes()?;
    let nonce = XNonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| "şifreleme başarısız")?;

    let mut output = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

pub fn decrypt(key: &[u8; KEY_LEN], data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < NONCE_LEN {
        return Err("şifreli veri çok kısa".into());
    }
    let (nonce_part, ciphertext) = data.split_at(NONCE_LEN);
    let nonce_bytes: [u8; NONCE_LEN] = nonce_part.try_into()?;
    let nonce = XNonce::from(nonce_bytes);

    let cipher = XChaCha20Poly1305::new(&Key::from(*key));
    let plaintext = cipher
        .decrypt(&nonce, ciphertext)
        .map_err(|_| "şifre çözülemedi: anahtar yanlış veya dosya bozulmuş")?;
    Ok(plaintext)
}

pub fn new_recovery_code() -> Result<String> {
    let bytes: [u8; RECOVERY_LEN] = random_bytes()?;

    let mut code = String::new();
    for (i, byte) in bytes.iter().enumerate() {
        if i > 0 && i % 4 == 0 {
            code.push('-');
        }
        let index = (*byte as usize) % RECOVERY_ALPHABET.len();
        code.push(RECOVERY_ALPHABET[index] as char);
    }
    Ok(code)
}

pub fn normalize_recovery_code(input: &str) -> String {
    let mut normalized = String::new();
    for c in input.chars() {
        if c.is_ascii_alphanumeric() {
            normalized.push(c.to_ascii_uppercase());
        }
    }
    normalized
}

#[cfg(test)]
#[path = "crypto_test.rs"]
mod tests;
