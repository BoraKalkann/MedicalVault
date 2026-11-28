use super::*;

#[test]
fn encrypt_then_decrypt_returns_original() {
    let key = [7u8; KEY_LEN];
    let encrypted = encrypt(&key, b"gizli tahlil").unwrap();
    assert_ne!(&encrypted[NONCE_LEN..], b"gizli tahlil");
    assert_eq!(decrypt(&key, &encrypted).unwrap(), b"gizli tahlil");
}

#[test]
fn wrong_key_or_changed_byte_fails() {
    let key = [7u8; KEY_LEN];
    let mut encrypted = encrypt(&key, b"gizli tahlil").unwrap();
    assert!(decrypt(&[8u8; KEY_LEN], &encrypted).is_err());

    let last = encrypted.len() - 1;
    encrypted[last] ^= 1;
    assert!(decrypt(&key, &encrypted).is_err());
}

#[test]
fn recovery_code_format() {
    let code = new_recovery_code().unwrap();
    assert_eq!(code.len(), 24);
    assert_eq!(normalize_recovery_code(&code).len(), 20);
    assert_eq!(normalize_recovery_code(&code.to_lowercase()), normalize_recovery_code(&code));
}
