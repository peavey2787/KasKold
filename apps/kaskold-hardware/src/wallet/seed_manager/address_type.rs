// KasKold — Air-gapped offline signing device for Kaspa
//! A wallet's address type: standard or hidden-key (KIP-22). Only a recovery
//! phrase reaches the KIP-22 account, so only a recovery-phrase slot can be
//! hidden-key.

use shared_signer::address_scheme::AddressScheme;

use super::{SeedManager, SeedSlot};

impl SeedSlot {
    /// Choose the slot's address type, refusing hidden keys for a slot that
    /// is not a recovery phrase.
    pub fn set_address_scheme(&mut self, scheme: AddressScheme) -> bool {
        if scheme.is_hidden_key() && !self.is_mnemonic() {
            return false;
        }
        self.address_scheme = scheme;
        true
    }
}

impl SeedManager {
    /// The active wallet's address type; standard when no wallet is active.
    pub fn active_address_scheme(&self) -> AddressScheme {
        self.active_slot().map(|slot| slot.address_scheme).unwrap_or_default()
    }

    /// Give the next new recovery-phrase slot `scheme`'s addresses.
    pub fn set_pending_address_scheme(&mut self, scheme: AddressScheme) {
        self.pending_address_scheme = scheme;
    }

    pub fn clear_pending_address_scheme(&mut self) {
        self.pending_address_scheme = AddressScheme::Standard;
    }

    /// Change a stored slot's address type. A saved slot is marked changed so
    /// its record is rewritten.
    pub fn set_slot_address_scheme(&mut self, slot_idx: usize, scheme: AddressScheme) -> bool {
        let Some(slot) = self.slots.get_mut(slot_idx).filter(|slot| !slot.is_empty()) else {
            return false;
        };
        if slot.address_scheme == scheme {
            return true;
        }
        if !slot.set_address_scheme(scheme) {
            return false;
        }
        if !slot.transient {
            self.mark_changed();
        }
        true
    }
}
