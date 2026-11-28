//! Public capabilities of the KasKold v2 reference hardware signer.
//!
//! These limits are protocol-facing compatibility information, not wallet coin-
//! selection policy. Host wallets should query the SDK instead of inventing
//! larger transaction/QR limits that the hardware cannot accept.

#[cfg(feature = "host")]
use serde::{Deserialize, Serialize};

#[non_exhaustive]
#[cfg_attr(feature = "host", derive(Serialize, Deserialize))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "host", serde(rename_all = "camelCase"))]
pub struct SignerCapabilities {
    pub kspt_version: u8,
    pub max_inputs: u16,
    pub max_outputs: u8,
    pub max_script_bytes: u16,
    pub max_redeem_script_bytes: u16,
    pub max_payload_bytes: u16,
    pub max_signatures_per_input: u8,
    pub max_multisig_keys: u8,
    pub max_multisig_wallets: u8,
    pub qr_max_frames: u8,
    pub qr_multi_frame_fragment_bytes: u16,
    pub qr_single_frame_payload_bytes: u16,
    pub qr_session_frame_version: u8,
    pub qr_session_binding: bool,
}

pub const QR_MULTI_FRAME_FRAGMENT_BYTES: usize = 91;
pub const QR_SINGLE_FRAME_PAYLOAD_BYTES: usize = 134;

pub const SIGNER_CAPABILITIES: SignerCapabilities = SignerCapabilities {
    kspt_version: crate::wire::kspt::KSPT_VERSION,
    max_inputs: shared_signer::narrow!(u16, crate::wire::kspt::MAX_INPUTS),
    max_outputs: crate::wire::kspt::MAX_OUTPUTS,
    max_script_bytes: shared_signer::narrow!(u16, crate::wire::kspt::MAX_SCRIPT_SIZE),
    max_redeem_script_bytes: shared_signer::narrow!(u16, crate::wire::kspt::MAX_REDEEM_SIZE),
    max_payload_bytes: shared_signer::narrow!(u16, crate::wire::kspt::MAX_PAYLOAD_SIZE),
    max_signatures_per_input: shared_signer::narrow!(u8, crate::wire::kspt::MAX_SIGNATURE_RECORDS),
    max_multisig_keys: shared_signer::narrow!(
        u8,
        kaspa_portal::transaction::model::MAX_MULTISIG_KEYS
    ),
    max_multisig_wallets: shared_signer::narrow!(
        u8,
        kaspa_portal::transaction::model::MAX_MULTISIG_WALLETS
    ),
    qr_max_frames: shared_signer::narrow!(u8, shared_signer::qr_frame::MAX_FRAMES),
    qr_multi_frame_fragment_bytes: shared_signer::narrow!(u16, QR_MULTI_FRAME_FRAGMENT_BYTES),
    qr_single_frame_payload_bytes: shared_signer::narrow!(u16, QR_SINGLE_FRAME_PAYLOAD_BYTES),
    qr_session_frame_version: shared_signer::qr_frame::FRAME_VERSION,
    qr_session_binding: true,
};

/// Most inputs the hardware signer accepts in one transaction.
pub const SIGNER_MAX_INPUTS: usize = crate::wire::kspt::MAX_INPUTS as usize;

/// Transaction bounds the hardware signer enforces while parsing and signing,
/// matching the advertised [`SIGNER_CAPABILITIES`].
pub const SIGNER_TRANSACTION_LIMITS: kaspa_portal::transaction::model::TransactionLimits =
    kaspa_portal::transaction::model::TransactionLimits {
        max_inputs: SIGNER_MAX_INPUTS,
        max_payload_bytes: crate::wire::kspt::MAX_PAYLOAD_SIZE,
    };

#[must_use]
pub const fn limits() -> SignerCapabilities {
    SIGNER_CAPABILITIES
}
