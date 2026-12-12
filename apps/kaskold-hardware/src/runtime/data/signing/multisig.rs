//! The multisig wallet being edited and the multisig wallets kept on the device.

use offline_signer::transaction::model::{MultisigConfig, MultisigStore, MAX_MULTISIG_WALLETS};

/// Where the multisig wallet being edited stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MultisigDraft {
    /// Cosigner keys are still being collected.
    Assembling,
    /// A descriptor from outside the device awaits its owner's look; `own` says
    /// whether it names the open wallet, the only case that may be kept.
    Reviewing { own: bool },
    /// A kept wallet the owner can browse and re-index.
    Kept,
}

pub struct MultisigState {
    pub store: MultisigStore,
    pub creating: MultisigConfig,
    pub draft: MultisigDraft,
    pub threshold: u8,
    pub participant_count: u8,
    pub scroll: u8,
    pub descriptor_indices: [u8; MAX_MULTISIG_WALLETS],
    pub descriptor_count: u8,
    pub descriptor_persisted: [bool; MAX_MULTISIG_WALLETS],
    pub descriptor_save_prompted: bool,
    /// `255` routes to the multisig wallet index; `0` routes to normal address selection.
    pub picking_key: u8,
}

impl MultisigState {
    /// Start editing `config` at stage `draft`; the two always change together.
    pub fn begin(&mut self, config: MultisigConfig, draft: MultisigDraft) {
        self.creating = config;
        self.draft = draft;
    }

    /// The cosigner key a multisig setup being assembled asks for next: its
    /// first empty key, or the first key once every key is set. `None` when no
    /// setup is being assembled.
    pub fn assembling_key(&self) -> Option<u8> {
        if self.creating.n == 0 || self.draft != MultisigDraft::Assembling {
            return None;
        }
        Some((0..self.creating.n).find(|index| self.creating.slot_empty(usize::from(*index))).unwrap_or(0))
    }

    pub(super) fn new() -> Self {
        Self {
            store: MultisigStore::new(),
            creating: MultisigConfig::new(),
            draft: MultisigDraft::Assembling,
            threshold: 2,
            participant_count: 3,
            scroll: 0,
            descriptor_indices: [u8::MAX; MAX_MULTISIG_WALLETS],
            descriptor_count: 0,
            descriptor_persisted: [false; MAX_MULTISIG_WALLETS],
            descriptor_save_prompted: false,
            picking_key: 0,
        }
    }
}
