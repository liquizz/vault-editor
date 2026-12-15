//! Compatibility with the legacy PlayerData format. Never serialize the
//! parsed summary back to disk. The original JSON bytes are authoritative.
mod caps;
use aes::{
    Aes256,
    cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7},
};
use base64::{Engine, engine::general_purpose::STANDARD};
pub use caps::MAX_CAPS;
use pbkdf2::pbkdf2_hmac;
use sha1::Sha1;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const IV: &[u8; 16] = b"tu89geji340t89u2";

#[derive(Debug, PartialEq)]
pub enum Error {
    Size,
    InvalidCaps,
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

pub struct Save {
    plain: Vec<u8>,
    sections: usize,
    caps: Option<caps::Caps>,
}

impl Save {
    pub fn open(input: &[u8]) -> Result<Self, Error> {
        if input.is_empty() || input.len() > MAX_BYTES {
            return Err(Error::Size);
        }
        let key = key();
        let plain = decrypt(input, &key)?;
        let parsed: serde_json::Value =
            serde_json::from_slice(&plain).map_err(|_| Error::Document)?;
        let sections = parsed
            .as_object()
            .filter(|obj| obj.get("vault").is_some_and(|v| v.is_object()))
            .ok_or(Error::Document)?
            .len();
        let caps = parsed
            .pointer("/vault/storage/resources/Nuka")
            .filter(|v| v.is_number())
            .and_then(|_| caps::locate(&plain));
        Ok(Self {
            plain,
            sections,
            caps,
        })
    }

    pub fn caps(&self) -> Option<u32> {
        self.caps.as_ref().map(|field| field.value)
    }

    pub fn export(&self, change: Option<u32>) -> Result<CopyResult, Error> {
        let mut plain = self.plain.clone();
        if let Some(value) = change {
            let field = self
                .caps
                .as_ref()
                .filter(|_| value <= MAX_CAPS)
                .ok_or(Error::InvalidCaps)?;
            plain.splice(field.digits.clone(), value.to_string().bytes());
            if caps::locate(&plain).map(|field| field.value) != Some(value) {
                return Err(Error::Verification);
            }
        }
        let key = key();
        let ciphertext = cbc::Encryptor::<Aes256>::new((&key).into(), IV.into())
            .encrypt_padded_vec_mut::<Pkcs7>(&plain);
        let file = STANDARD.encode(ciphertext).into_bytes();
        if file.len() > MAX_BYTES {
            return Err(Error::Size);
        }
        if decrypt(&file, &key)? != plain {
            return Err(Error::Verification);
        }
        Ok(CopyResult {
            file,
            sections: self.sections,
            json_bytes: plain.len(),
        })
    }
}

pub fn verified_copy(input: &[u8]) -> Result<CopyResult, Error> {
    Save::open(input)?.export(None)
}
