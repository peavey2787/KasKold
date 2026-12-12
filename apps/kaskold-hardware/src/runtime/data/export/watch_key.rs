// KasKold — Air-gapped offline signing device for Kaspa
//! The watch key Export holds, and the warning a hidden-key (KIP-22) one waits
//! behind: it reveals the key behind every address of its wallet.

use shared_signer::address_scheme::{decode_watch_key_text, encode_watch_key_text, AddressScheme};

use super::ExportState;

impl ExportState {
    /// Hold `kpub_text` as the watch-key text of `scheme`'s account. Refuses,
    /// leaving no key, text that is not one canonical account key.
    pub fn set_watch_key(&mut self, scheme: AddressScheme, kpub_text: &[u8]) -> bool {
        let mut payload = [0u8; offline_signer::derivation::xpub::XPUB_PAYLOAD_LEN];
        let decoded = offline_signer::derivation::xpub::decode_kpub_or_xpub(kpub_text, &mut payload).is_ok();
        shared_signer::bytes::zeroize_bytes(&mut self.kpub_data);
        let length = if decoded { encode_watch_key_text(scheme, &payload, &mut self.kpub_data) } else { None };
        shared_signer::bytes::zeroize_bytes(&mut payload);
        self.kpub_len = length.unwrap_or(0);
        self.watch_key_warning_accepted = false;
        length.is_some()
    }

    /// Whether the watch key held is a hidden-key one.
    pub fn holds_hidden_key_watch_key(&self) -> bool {
        self.kpub_data
            .get(..self.kpub_len)
            .and_then(decode_watch_key_text)
            .is_some_and(|(scheme, _)| scheme.is_hidden_key())
    }

    /// Whether the watch key held still waits behind the hidden-key warning.
    pub fn watch_key_needs_warning(&self) -> bool {
        !self.watch_key_warning_accepted && self.holds_hidden_key_watch_key()
    }

    /// The user chose to see the watch key held despite the warning.
    pub fn accept_watch_key_warning(&mut self) {
        self.watch_key_warning_accepted = true;
    }
}
