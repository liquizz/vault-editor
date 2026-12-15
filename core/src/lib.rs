//! Compatibility with the legacy PlayerData format. Never serialize the
//! parsed summary back to disk. The original JSON bytes are authoritative.
mod dwellers;
mod inventory;
mod object;
pub use inventory::{InventoryChanges, Item, MAX_QUANTITY};
mod placement;
mod resources;
mod rooms;
mod staffing;
pub use staffing::Transfer;
mod upgrades;
use aes::{
    Aes256,
    cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7},
};
use base64::{Engine, engine::general_purpose::STANDARD};
pub use dwellers::{Attribute, Dweller, DwellerChanges, Roster, SPECIAL};
pub use placement::{LayoutDraft, Placement, Position};
pub use resources::{Changes, Resource};
pub use rooms::{Layout, Rock, Room};
pub use upgrades::{LayoutAction, Upgrade};
pub const MAX_CAPS: u32 = 999_999;
use pbkdf2::pbkdf2_hmac;
use sha1::Sha1;

pub const MAX_BYTES: usize = 8 * 1024 * 1024;
const IV: &[u8; 16] = b"tu89geji340t89u2";

#[derive(Debug, PartialEq)]
pub enum Error {
    Size,
    InvalidCaps,
    InvalidDweller,
    InvalidInventory,
    InvalidResource(Resource),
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
    fields: resources::Fields,
    roster: Roster,
    inventory: Option<inventory::Inventory>,
}

impl Save {
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.plain)
    }
    pub fn layout(&self) -> Option<Layout> {
        rooms::locate(&self.plain)
    }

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
        let fields = if parsed
            .pointer("/vault/storage/resources")
            .is_some_and(|r| r.is_object())
        {
            resources::locate(&plain)
        } else {
            resources::Fields::new()
        };
        let roster = dwellers::locate(&plain).unwrap_or_default();
        Ok(Self {
            roster,
            inventory: inventory::Inventory::locate(&plain),
            plain,
            sections,
            fields,
        })
    }

    pub fn value(&self, kind: Resource) -> Option<&str> {
        self.fields.get(&kind).map(|field| field.value.as_str())
    }

    pub fn caps(&self) -> Option<u32> {
        self.value(Resource::Caps)?.parse().ok()
    }

    pub fn export(&self, change: Option<u32>) -> Result<CopyResult, Error> {
        let changes = change
            .into_iter()
            .map(|n| (Resource::Caps, n.to_string()))
            .collect();
        self.export_resources(&changes).map_err(|e| match e {
            Error::InvalidResource(Resource::Caps) => Error::InvalidCaps,
            other => other,
        })
    }

    pub fn export_resources(&self, changes: &Changes) -> Result<CopyResult, Error> {
        self.export_all(changes, &DwellerChanges::new())
    }

    pub fn roster(&self) -> &Roster {
        &self.roster
    }

    pub fn export_all(
        &self,
        changes: &Changes,
        people: &DwellerChanges,
    ) -> Result<CopyResult, Error> {
        self.export_with_inventory(changes, people, &InventoryChanges::new())
    }

    pub fn inventory(&self) -> &[Item] {
        self.inventory.as_ref().map_or(&[], |i| &i.items)
    }

    pub fn export_with_inventory(
        &self,
        changes: &Changes,
        people: &DwellerChanges,
        stock: &InventoryChanges,
    ) -> Result<CopyResult, Error> {
        self.build_copy(changes, people, stock, &[])
    }

    /// Check a combined preview in memory. Keep layout bytes private until
    /// the schematic is verified against the game.
    pub fn verify_preview(
        &self,
        changes: &Changes,
        people: &DwellerChanges,
        stock: &InventoryChanges,
        actions: &[LayoutAction],
    ) -> Result<(), Error> {
        self.build_copy(changes, people, stock, actions).map(|_| ())
    }

    fn build_copy(
        &self,
        changes: &Changes,
        people: &DwellerChanges,
        stock: &InventoryChanges,
        actions: &[LayoutAction],
    ) -> Result<CopyResult, Error> {
        let mut edits = Vec::new();
        let layout = if actions.is_empty() {
            None
        } else {
            Some(self.layout_edits(actions, &mut edits)?)
        };
        if !stock.is_empty() {
            edits.push(
                self.inventory
                    .as_ref()
                    .ok_or(Error::InvalidInventory)?
                    .edit(&self.plain, stock)?,
            );
        }
        for (&(id, label), input) in people {
            let field = self
                .roster
                .get(&id)
                .and_then(|d| d.field(label))
                .ok_or(Error::InvalidDweller)?;
            if field.normalize(input).as_ref() != Some(&field.value) {
                edits.push(field.edit(input).ok_or(Error::InvalidDweller)?);
            }
        }
        let mut adjusted = changes.clone();
        if let Some(plan) = &layout {
            plan.charge(self, &mut adjusted)?;
        }
        self.resource_edits(&adjusted, &mut edits)?;
        // Copy untouched spans verbatim. Replacement lengths may differ.
        edits.sort_by_key(|(range, _)| range.start);
        let mut plain = Vec::with_capacity(self.plain.len());
        let mut cursor = 0;
        for (range, value) in edits {
            plain.extend_from_slice(&self.plain[cursor..range.start]);
            plain.extend_from_slice(value.as_bytes());
            cursor = range.end;
        }
        plain.extend_from_slice(&self.plain[cursor..]);
        self.verify_inventory(&plain, stock)?;
        self.verify_dwellers(&plain, people)?;
        Self::verify_resources(&plain, &adjusted)?;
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
        if let Some(expected) = layout {
            let decoded = Save::open(&file)?.layout().ok_or(Error::Verification)?;
            if !expected.same_rooms(&decoded) {
                return Err(Error::Verification);
            }
        }
        Ok(CopyResult {
            file,
            sections: self.sections,
            json_bytes: plain.len(),
        })
    }

    fn resource_edits(
        &self,
        changes: &Changes,
        edits: &mut Vec<(std::ops::Range<usize>, String)>,
    ) -> Result<(), Error> {
        for (&kind, input) in changes {
            let field = self.fields.get(&kind).ok_or(Error::InvalidResource(kind))?;
            let mut value = kind.normalize(input).ok_or(Error::InvalidResource(kind))?;
            if value == field.value {
                continue;
            }
            if field.precision > 0 {
                if !value.contains('.') {
                    value.push('.');
                }
                let width = value.split_once('.').unwrap().1.len();
                value.extend(std::iter::repeat_n(
                    '0',
                    field.precision.saturating_sub(width),
                ));
            }
            edits.push((field.range.clone(), value));
        }
        Ok(())
    }

    fn verify_inventory(&self, plain: &[u8], stock: &InventoryChanges) -> Result<(), Error> {
        if !stock.is_empty() {
            let actual = inventory::Inventory::locate(plain).ok_or(Error::Verification)?;
            for (&idx, &target) in stock {
                let item = &self.inventory()[idx];
                let qty = actual
                    .items
                    .iter()
                    .find(|i| i.editable && i.category == item.category && i.id == item.id)
                    .map_or(0, |i| i.quantity);
                if qty != target {
                    return Err(Error::Verification);
                }
            }
        }
        Ok(())
    }

    fn verify_dwellers(&self, plain: &[u8], people: &DwellerChanges) -> Result<(), Error> {
        if !people.is_empty() {
            let roster = dwellers::locate(plain).ok_or(Error::Verification)?;
            for (&(id, label), input) in people {
                let actual = roster
                    .get(&id)
                    .and_then(|d| d.field(label))
                    .ok_or(Error::Verification)?;
                if self.roster[&id]
                    .field(label)
                    .and_then(|f| f.normalize(input))
                    .as_ref()
                    != Some(&actual.value)
                {
                    return Err(Error::Verification);
                }
            }
        }
        Ok(())
    }

    fn verify_resources(plain: &[u8], changes: &Changes) -> Result<(), Error> {
        if !changes.is_empty() {
            let actual = resources::locate(plain);
            for (&kind, input) in changes {
                if actual.get(&kind).map(|f| &f.value) != kind.normalize(input).as_ref() {
                    return Err(Error::Verification);
                }
            }
        }
        Ok(())
    }
}

pub fn verified_copy(input: &[u8]) -> Result<CopyResult, Error> {
    Save::open(input)?.export(None)
}

pub fn fingerprint(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(data))
}
