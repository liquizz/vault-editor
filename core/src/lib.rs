//! Compatibility with the legacy PlayerData format. Never serialize the
//! parsed summary back to disk. The original JSON bytes are authoritative.
use aes::{
    Aes256,
    cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use pbkdf2::pbkdf2_hmac;
use sha1::Sha1;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const IV: &[u8; 16] = b"tu89geji340t89u2";

#[derive(Debug, PartialEq)]
pub enum Error {
    Size,
    Encoding,
    Cipher,
    Document,
    Verification,
}

fn key() -> [u8; 32] {
    let mut key = [0; 32];
    let pass = STANDARD.encode("PlayerData");
    pbkdf2_hmac::<Sha1>(&pass.as_bytes()[..8], IV, 1000, &mut key);
    key
}
fn decrypt(input: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Error> {
    let compact: Vec<u8> = input
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let mut bytes = STANDARD.decode(compact).map_err(|_| Error::Encoding)?;
    let size = cbc::Decryptor::<Aes256>::new(key.into(), IV.into())
        .decrypt_padded_mut::<Pkcs7>(&mut bytes)
        .map_err(|_| Error::Cipher)?
        .len();
    bytes.truncate(size);
    Ok(bytes)
}
#[derive(Debug)]
pub struct CopyResult {
    pub file: Vec<u8>,
    pub sections: usize,
    pub json_bytes: usize,
}

pub fn verified_copy(input: &[u8]) -> Result<CopyResult, Error> {
    if input.is_empty() || input.len() > MAX_BYTES {
        return Err(Error::Size);
    }
    let key = key();
    let plain = decrypt(input, &key)?;
    let parsed: serde_json::Value = serde_json::from_slice(&plain).map_err(|_| Error::Document)?;
    let sections = parsed
        .as_object()
        .filter(|obj| obj.get("vault").is_some_and(|v| v.is_object()))
        .ok_or(Error::Document)?
        .len();
    drop(parsed);
    let ciphertext = cbc::Encryptor::<Aes256>::new((&key).into(), IV.into())
        .encrypt_padded_vec_mut::<Pkcs7>(&plain);
    let file = STANDARD.encode(ciphertext).into_bytes();
    if decrypt(&file, &key)? != plain {
        return Err(Error::Verification);
    }
    Ok(CopyResult {
        file,
        sections,
        json_bytes: plain.len(),
    })
}
