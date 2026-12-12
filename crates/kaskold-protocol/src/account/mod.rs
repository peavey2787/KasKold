//! Watch-only account model. Address encoding and BIP32 derivation are Kaspa
//! Portal's; KasKold adds its branch/descriptor vocabulary on top.

use serde::{Deserialize, Serialize};

use crate::{error::ProtocolError, Network};

pub use derivation::{decode_kpub_text, extend_addresses, import_kpub_raw, WalletData};
pub use kaspa_portal::primitives::address::{
    address_to_script_pubkey, decode_address, encode_p2pk_address, encode_p2sh_address,
};
use kaspa_portal::wallet::account::derivation;
use kaspa_portal::wallet::account::hidden_key;
pub use kaspa_portal::wallet::account::{AddressFormat, HiddenKeyBatch};
use kaspa_portal::wallet::derivation::kip22;

const ADDRESS_PREFIXES: [&str; 4] = ["kaspa", "kaspatest", "kaspasim", "kaspadev"];

/// Encode a P2PK (`0x00`) or P2SH (`0x08`) payload under a Kaspa prefix; any
/// other version or prefix yields an empty string.
#[must_use]
pub fn encode_address(payload: &[u8; 32], version: u8, prefix: &str) -> String {
    if !ADDRESS_PREFIXES.contains(&prefix) {
        return String::new();
    }
    match version {
        0x00 => encode_p2pk_address(payload, prefix),
        0x08 => encode_p2sh_address(payload, prefix),
        _ => String::new(),
    }
}

/// The address `format` gives the x-only `key` under `prefix`: P2PK for a
/// standard wallet, the KIP-22 P2SH over `<key> OP_CHECKSIG` for a hidden-key
/// one.
#[must_use]
pub fn format_address(key: &[u8; 32], format: AddressFormat, prefix: &str) -> String {
    match format {
        AddressFormat::Standard => encode_p2pk_address(key, prefix),
        AddressFormat::HiddenKey => kip22::address(key, prefix),
    }
}

/// The address scheme the signer wire names for `format`.
#[must_use]
pub const fn wire_scheme(format: AddressFormat) -> shared_signer::address_scheme::AddressScheme {
    match format {
        AddressFormat::Standard => shared_signer::address_scheme::AddressScheme::Standard,
        AddressFormat::HiddenKey => shared_signer::address_scheme::AddressScheme::HiddenKey,
    }
}

/// Import watch-key text: `kpub1:` text (or an account-level xpub) watches a
/// standard wallet, `hkpub1:` text a hidden-key (KIP-22) one.
pub fn import_kpub(kpub_text: &str, prefix: &str) -> Result<WalletData, String> {
    match shared_signer::address_scheme::decode_watch_key_text(kpub_text.as_bytes()) {
        Some((scheme, payload)) if scheme.is_hidden_key() => {
            hidden_key::import_hidden_key_kpub_raw(&payload, prefix)
        }
        _ => derivation::import_kpub(kpub_text, prefix),
    }
}

#[cfg(test)]
#[path = "unit_tests/address.rs"]
mod hardening_tests;

#[non_exhaustive]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AddressBranch {
    Receive,
    Change,
}

impl AddressBranch {
    const CODES: [u8; 2] = [0, 1];
    const BRANCHES: [AddressBranch; 2] = [AddressBranch::Receive, AddressBranch::Change];

    #[must_use]
    pub const fn code(self) -> u8 {
        Self::CODES[self as usize]
    }

    pub fn from_code(value: u8) -> Result<Self, ProtocolError> {
        Self::BRANCHES
            .get(usize::from(value))
            .copied()
            .ok_or_else(|| {
                ProtocolError::derivation(format!("invalid KasKold address branch: {value}"))
            })
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DerivedAddress {
    pub address: String,
    pub branch: AddressBranch,
    pub index: u32,
    /// The x-only key (hex) behind the address.
    pub public_key: String,
}

#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDescriptor {
    pub network: Network,
    pub account_kpub: String,
    pub account_fingerprint: String,
    pub receive_addresses: Vec<DerivedAddress>,
    pub change_addresses: Vec<DerivedAddress>,
}

pub fn decode_account(payload: &str, network: Network) -> Result<AccountDescriptor, String> {
    let raw = decode_account_payload(payload)?;
    let canonical = canonical_account_text(&raw)?;
    let xpub = derivation::ExtPubKey::from_kpub(&canonical)?;
    let account_fingerprint = account_fingerprint(&xpub)?;
    let receive_addresses = derive_addresses(&xpub, network, AddressBranch::Receive, 0, 20)?;
    let change_addresses = derive_addresses(&xpub, network, AddressBranch::Change, 0, 20)?;
    Ok(AccountDescriptor {
        network,
        account_kpub: canonical,
        account_fingerprint,
        receive_addresses,
        change_addresses,
    })
}

fn decode_account_payload(
    payload: &str,
) -> Result<[u8; shared_signer::account_key::ACCOUNT_KEY_PAYLOAD_LEN], String> {
    if let Ok(raw) = hex::decode(payload) {
        if raw.len() == shared_signer::account_key::ACCOUNT_KEY_PAYLOAD_LEN {
            return raw
                .as_slice()
                .try_into()
                .map_err(|_| "invalid account payload length".to_string());
        }
        if let Ok(text) = core::str::from_utf8(&raw) {
            return decode_kpub_text(text);
        }
    }
    decode_kpub_text(payload)
}

fn canonical_account_text(
    payload: &[u8; shared_signer::account_key::ACCOUNT_KEY_PAYLOAD_LEN],
) -> Result<String, String> {
    let mut text = [0u8; shared_signer::account_key::ACCOUNT_KEY_TEXT_LEN];
    let length = shared_signer::account_key::encode_account_key_text(payload, &mut text)
        .ok_or_else(|| "Account-key payload is not canonical".to_string())?;
    core::str::from_utf8(&text[..length])
        .map(str::to_owned)
        .map_err(|_| "Canonical account-key text is not UTF-8".to_string())
}

fn account_fingerprint(xpub: &derivation::ExtPubKey) -> Result<String, String> {
    use k256::elliptic_curve::sec1::ToSec1Point;
    let point = xpub.key.to_sec1_point(true);
    let compressed: [u8; 33] = point
        .as_bytes()
        .try_into()
        .map_err(|_| "invalid account public key".to_string())?;
    Ok(hex::encode(shared_signer::pairing::account_fingerprint(
        &compressed,
        &xpub.chain_code,
    )))
}

pub fn derive_addresses(
    account: &derivation::ExtPubKey,
    network: Network,
    branch: AddressBranch,
    start: u32,
    count: u8,
) -> Result<Vec<DerivedAddress>, String> {
    let end = start
        .checked_add(u32::from(count))
        .ok_or_else(|| "address range exceeds non-hardened derivation space".to_string())?;
    if end > shared_signer::pairing::SOFT_INDEX_LIMIT {
        return Err("address range exceeds non-hardened derivation space".to_string());
    }
    let chain = account.derive_child(u32::from(branch.code()))?;
    (0..u32::from(count))
        .map(|offset| {
            let index = start + offset;
            let key = chain.derive_child(index)?.x_only_bytes();
            Ok(DerivedAddress {
                address: encode_p2pk_address(&key, network.address_prefix()),
                branch,
                index,
                public_key: hex::encode(key),
            })
        })
        .collect()
}

pub fn derive_public_batch(
    keys: impl IntoIterator<Item = ([u8; 32], AddressBranch, u32)>,
    format: AddressFormat,
    network: Network,
) -> Vec<DerivedAddress> {
    keys.into_iter()
        .map(|(key, branch, index)| DerivedAddress {
            address: format_address(&key, format, network.address_prefix()),
            branch,
            index,
            public_key: hex::encode(key),
        })
        .collect()
}
