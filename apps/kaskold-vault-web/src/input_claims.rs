//! The Web Vault's record of the input amounts it signed under reaches the
//! page only in encoded form: the page saves it after every approval, before
//! it shows the response, and loads it back when the Vault starts. See
//! `VaultRuntime::input_claims` for why the record exists.

use wasm_bindgen::prelude::*;

use super::{vault_error, VAULT};

/// The encoded input-claim ledger for the page to save.
#[wasm_bindgen]
pub fn kaskold_vault_input_claims() -> Vec<u8> {
    VAULT.with(|vault| vault.borrow().input_claims())
}

/// Restore the input-claim ledger the page saved earlier.
#[wasm_bindgen]
pub fn kaskold_vault_load_input_claims(encoded: &[u8]) -> Result<(), JsValue> {
    VAULT.with(|vault| {
        vault
            .borrow_mut()
            .load_input_claims(encoded)
            .map_err(vault_error)
    })
}
