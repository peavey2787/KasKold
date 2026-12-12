//! Privacy pairing for hidden-key (KIP-22) wallets. The Companion shows a
//! pairing request, KasKold answers with addresses and their keys, and the
//! answer becomes (or extends) a watch-only wallet, so no watch key that could
//! link every address ever leaves the signer.

use std::cell::RefCell;

use kaskold_sdk::{AddressFormat, KasKold, Network};
use online_watcher::{WalletData, WatchWallet};
use wasm_bindgen::{prelude::wasm_bindgen, JsValue};

thread_local! {
    static SESSION: RefCell<KasKold> = RefCell::new(KasKold::new());
}

/// Start a hidden-key pairing for the given ranges and return the request
/// payload (hex) for `generate_qr_frames`. A new request replaces any pending
/// one, and the answer is bound to it alone.
#[wasm_bindgen]
pub fn kaskold_pairing_request(
    receive_start: u32,
    receive_count: u8,
    change_start: u32,
    change_count: u8,
) -> Result<String, JsValue> {
    pairing_request(receive_start, receive_count, change_start, change_count)
        .map_err(|error| JsValue::from_str(&error))
}

/// Turn KasKold's answer (hex) to the pending request into a watch-only
/// hidden-key wallet, or append it to `wallet_json` when that is not empty.
/// Returns the wallet JSON.
#[wasm_bindgen]
pub fn kaskold_pairing_wallet(
    response_hex: &str,
    network: &str,
    wallet_json: &str,
) -> Result<String, JsValue> {
    paired_wallet(response_hex, network, wallet_json).map_err(|error| JsValue::from_str(&error))
}

pub(crate) fn pairing_request(
    receive_start: u32,
    receive_count: u8,
    change_start: u32,
    change_count: u8,
) -> Result<String, String> {
    SESSION.with_borrow_mut(|session| {
        *session = KasKold::new();
        session
            .create_privacy_pairing_request(
                AddressFormat::HiddenKey,
                receive_start,
                receive_count,
                change_start,
                change_count,
            )
            .map(|request| hex::encode(request.payload))
            .map_err(|error| error.to_string())
    })
}

pub(crate) fn paired_wallet(
    response_hex: &str,
    network: &str,
    wallet_json: &str,
) -> Result<String, String> {
    let network = Network::parse(network).map_err(|error| error.to_string())?;
    let batch = SESSION
        .with_borrow_mut(|session| session.pair_privacy(response_hex, network))
        .and_then(|paired| paired.hidden_key_batch())
        .map_err(|error| error.to_string())?;
    let prefix = network.address_prefix();
    let wallet = if wallet_json.is_empty() {
        WatchWallet::new().import_paired_account(&batch, prefix)?
    } else {
        let current: WalletData = serde_json::from_str(wallet_json)
            .map_err(|error| format!("Invalid wallet: {error}"))?;
        WatchWallet::new().extend_paired_account(&current, &batch, prefix)?
    };
    serde_json::to_string(&wallet).map_err(|error| error.to_string())
}
