use super::JsValue;
/// Create a PayJoin covenant address.
///
/// Two branches:
///   - Owner refund after locktime (IF)
///   - Beneficiary claims only in a multi-input TX with mixed addresses (ELSE)
///
/// Returns JSON: { address, redeem_script_hex, locktime_daa }
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub fn covenant_payjoin(
    owner_pubkey_hex: &str,
    beneficiary_pubkey_hex: &str,
    locktime_daa: u64,
    min_inputs: u64,
    min_outputs: u64,
    network: &str,
) -> Result<String, JsValue> {
    crate::contracts::covenant::construction::payjoin::build_json(
        owner_pubkey_hex,
        beneficiary_pubkey_hex,
        locktime_daa,
        min_inputs,
        min_outputs,
        network,
    )
    .map_err(|error| wasm_error!(&error))
}

/// Create a PSKB for a PayJoin covenant claim (beneficiary spend).
///
/// The transaction mixes coins of the caller's wallet, at `mixing_address`,
/// with the covenant inputs so the covenant can verify that distinct script
/// owners participate. A hidden-key wallet spends every coin at that address
/// and takes its change at a fresh change address.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub async fn create_covenant_payjoin_claim(
    covenant_address: &str,
    dest_address: &str,
    redeem_script_hex: &str,
    wallet_json: &str,
    mixing_address: &str,
    fee: u64,
    ws_url: &str,
) -> Result<String, JsValue> {
    let request = claim::ClaimRequest {
        covenant_address,
        destination_address: dest_address,
        redeem_script_hex,
        wallet_json,
        mixing_address,
        requested_fee: fee,
    };
    claim::create(&request, ws_url).await
}

mod claim;

#[cfg(test)]
mod unit_tests;
