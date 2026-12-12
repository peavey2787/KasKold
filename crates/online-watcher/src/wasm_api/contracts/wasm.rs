use crate::transaction_builder::covenant::{
    build, funding_policy_for, CovenantBuildRequest, CovenantEncoding,
};
use crate::wasm_api::utilities::common::{parse_request, parse_u64_field, parse_wallet};
use crate::wasm_api::JsValue;
use serde::Deserialize;

#[derive(Deserialize)]
struct CovenantPskbApiRequest {
    wallet_json: String,
    covenant_address: String,
    #[serde(default)]
    covenant_type: String,
    send_amount: String,
    fee: String,
    change_address: String,
    #[serde(default)]
    payload_hex: String,
    #[serde(default)]
    utxo_indices_csv: String,
    ws_url: String,
    #[serde(default)]
    tag_genesis: bool,
}

impl CovenantPskbApiRequest {
    fn send_amount(&self) -> Result<u64, JsValue> {
        parse_u64_field(&self.send_amount, "send_amount")
    }

    fn fee(&self) -> Result<u64, JsValue> {
        parse_u64_field(&self.fee, "fee")
    }
}

/// Build a PSKB for a covenant genesis transaction with an attached payload.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub async fn create_covenant_pskb_with_payload(request_json: &str) -> Result<String, JsValue> {
    let request: CovenantPskbApiRequest = parse_request(request_json, "covenant payload request")?;
    let wallet = parse_wallet(&request.wallet_json, "Bad wallet JSON")?;

    build(
        &request.ws_url,
        CovenantBuildRequest {
            wallet: &wallet,
            covenant_address: &request.covenant_address,
            send_amount: request.send_amount()?,
            fee: request.fee()?,
            change_address: &request.change_address,
            utxo_indices_csv: &request.utxo_indices_csv,
            funding_policy: funding_policy_for(&request.covenant_type),
            encoding: CovenantEncoding::Payload {
                payload_hex: &request.payload_hex,
                tag_genesis: request.tag_genesis,
            },
        },
    )
    .await
    .map_err(|error| wasm_error!(&error))
}

/// Build a PSKB for a covenant genesis transaction.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen)]
pub async fn create_covenant_pskb(request_json: &str) -> Result<String, JsValue> {
    let request: CovenantPskbApiRequest = parse_request(request_json, "covenant request")?;
    let wallet = parse_wallet(&request.wallet_json, "Bad wallet JSON")?;

    build(
        &request.ws_url,
        CovenantBuildRequest {
            wallet: &wallet,
            covenant_address: &request.covenant_address,
            send_amount: request.send_amount()?,
            fee: request.fee()?,
            change_address: &request.change_address,
            utxo_indices_csv: &request.utxo_indices_csv,
            funding_policy: funding_policy_for(&request.covenant_type),
            encoding: CovenantEncoding::BoundGenesis,
        },
    )
    .await
    .map_err(|error| wasm_error!(&error))
}

#[cfg(test)]
mod unit_tests;
