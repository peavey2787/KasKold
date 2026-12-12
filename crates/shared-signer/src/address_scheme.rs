//! The address type a wallet uses, and the watch-key text that names it.
//!
//! A standard wallet uses P2PK addresses from the BIP44 account
//! `m/44'/111111'/0'`. A hidden-key wallet uses KIP-22 P2SH addresses over
//! `<P> OP_CHECKSIG` from `m/22'/111111'/0'`, so no key is on chain until its
//! address is spent. Both accounts serialize to the same 78-byte kpub
//! payload, so the text, not the key, states which one a watch key is: a
//! standard key is `kpub1:<hex>` and a hidden-key key is `hkpub1:<hex>`.

use crate::account_key::{
    decode_account_key_text, encode_account_key_text, ACCOUNT_KEY_PAYLOAD_LEN, ACCOUNT_KEY_TEXT_LEN,
};

/// The byte that marks hidden-key watch-key text, ahead of `kpub1:`.
const HIDDEN_KEY_TEXT_MARK: u8 = b'h';

/// The longest watch-key text: hidden-key text, one byte past `kpub1:` text.
pub const WATCH_KEY_TEXT_MAX_LEN: usize = ACCOUNT_KEY_TEXT_LEN + 1;

/// The kind of address a wallet uses, which fixes the account its keys come
/// from.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AddressScheme {
    /// P2PK addresses from the BIP44 account `m/44'/111111'/0'`.
    #[default]
    Standard,
    /// Hidden-key (KIP-22) P2SH addresses from `m/22'/111111'/0'`.
    HiddenKey,
}

impl AddressScheme {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Standard => 0,
            Self::HiddenKey => 1,
        }
    }

    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Standard),
            1 => Some(Self::HiddenKey),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_hidden_key(self) -> bool {
        matches!(self, Self::HiddenKey)
    }
}

/// Write the watch-key text for an account `payload` of `scheme`, returning
/// its length, or `None` for a payload that is not a canonical account key.
pub fn encode_watch_key_text(
    scheme: AddressScheme,
    payload: &[u8; ACCOUNT_KEY_PAYLOAD_LEN],
    output: &mut [u8; WATCH_KEY_TEXT_MAX_LEN],
) -> Option<usize> {
    let start = usize::from(scheme.is_hidden_key());
    if scheme.is_hidden_key() {
        output[0] = HIDDEN_KEY_TEXT_MARK;
    }
    let text: &mut [u8; ACCOUNT_KEY_TEXT_LEN] = (&mut output[start..start + ACCOUNT_KEY_TEXT_LEN])
        .try_into()
        .ok()?;
    Some(start + encode_account_key_text(payload, text)?)
}

/// The scheme and account payload of watch-key text, or `None` for text that
/// is not exactly one canonical watch key.
#[must_use]
pub fn decode_watch_key_text(
    text: &[u8],
) -> Option<(AddressScheme, [u8; ACCOUNT_KEY_PAYLOAD_LEN])> {
    let (scheme, body) = match text.split_first() {
        Some((&HIDDEN_KEY_TEXT_MARK, body)) => (AddressScheme::HiddenKey, body),
        _ => (AddressScheme::Standard, text),
    };
    let mut payload = [0u8; ACCOUNT_KEY_PAYLOAD_LEN];
    decode_account_key_text(body, &mut payload)?;
    Some((scheme, payload))
}
