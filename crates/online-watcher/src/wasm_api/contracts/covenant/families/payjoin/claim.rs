//! Thin WASM boundary for PayJoin claim planning.

use crate::wasm_api::JsValue;

pub(crate) use crate::transaction_builder::covenant::payjoin::ClaimRequest;
#[cfg(test)]
pub(crate) use crate::transaction_builder::covenant::payjoin::PayjoinClaim;
#[cfg(test)]
pub(crate) use crate::transaction_builder::covenant::payjoin::{
    build_claim, fetch_covenant_utxos, ClaimCoins,
};

pub(super) async fn create(
    request: &ClaimRequest<'_>,
    websocket_url: &str,
) -> Result<String, JsValue> {
    let claim = crate::transaction_builder::covenant::payjoin::create(request, websocket_url)
        .await
        .map_err(|error| wasm_error!(&error))?;
    log_summary(&claim);
    Ok(claim.wire)
}

fn log_summary(claim: &crate::transaction_builder::covenant::payjoin::PayjoinClaim) {
    crate::infrastructure::log_info(format!(
        "[Companion] PayJoin claim PSKB: {} inputs ({}cov + {}own), total {}, send {}, change {}, fee {}",
        claim.input_count,
        claim.covenant_input_count,
        claim.wallet_input_count,
        claim.total,
        claim.send,
        claim.change,
        claim.fee,
    ));
}

#[cfg(test)]
pub(super) fn log_claim(claim: &PayjoinClaim) {
    log_summary(claim);
}
