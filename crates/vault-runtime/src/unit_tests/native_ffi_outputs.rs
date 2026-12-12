//! Native FFI workflows return the exact JSON each operation produced, and a
//! failing operation reports its own error rather than "unsupported".

use crate::native_ffi::{
    kaskold_vault_create, kaskold_vault_destroy, kaskold_vault_export_public_account,
    kaskold_vault_last_error_copy, kaskold_vault_last_text_copy, kaskold_vault_lock,
    kaskold_vault_new, kaskold_vault_restore, kaskold_vault_workflow_bytes,
    kaskold_vault_workflow_text, kaskold_vault_workflow_text_with_bytes, NativeVault,
};

use super::{copy_ffi_result, owned_compact_kspt, ResultCopier};

const OK: i32 = 0;
const ERROR: i32 = -1;
const MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn copy(handle: *mut NativeVault, copier: ResultCopier) -> String {
    String::from_utf8(copy_ffi_result(handle, copier)).expect("UTF-8 result")
}

fn text(handle: *mut NativeVault, operation: &str, input: &str) -> serde_json::Value {
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    let status = unsafe {
        kaskold_vault_workflow_text(
            handle,
            operation.as_ptr(),
            operation.len(),
            input.as_ptr(),
            input.len(),
        )
    };
    assert_eq!(
        status,
        OK,
        "{operation}: {}",
        copy(handle, kaskold_vault_last_error_copy)
    );
    serde_json::from_str(&copy(handle, kaskold_vault_last_text_copy)).expect("result JSON")
}

fn text_error(handle: *mut NativeVault, operation: &str, input: &str) -> String {
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    let status = unsafe {
        kaskold_vault_workflow_text(
            handle,
            operation.as_ptr(),
            operation.len(),
            input.as_ptr(),
            input.len(),
        )
    };
    assert_eq!(status, ERROR, "{operation} must fail");
    copy(handle, kaskold_vault_last_error_copy)
}

fn bytes_error(handle: *mut NativeVault, operation: &str, input: &str, data: &[u8]) -> String {
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    let status = unsafe {
        kaskold_vault_workflow_bytes(
            handle,
            operation.as_ptr(),
            operation.len(),
            input.as_ptr(),
            input.len(),
            data.as_ptr(),
            data.len(),
        )
    };
    assert_eq!(status, ERROR, "{operation} must fail");
    copy(handle, kaskold_vault_last_error_copy)
}

fn restored() -> *mut NativeVault {
    let handle = kaskold_vault_new();
    let phrase = serde_json::json!({"phrase": MNEMONIC, "passphrase": ""}).to_string();
    let restored = text(handle, "add_restore", &phrase);
    assert!(restored["kpub"].as_str().expect("kpub").starts_with("kpub"));
    handle
}

#[test]
fn inventory_workflows_return_the_wallet_state_they_changed() {
    let handle = restored();

    let flow = text(handle, "creation_flow", "{}");
    assert!(flow.is_object() && !flow.as_object().expect("object").is_empty());

    let address = |change: bool, index: u32| {
        let input = serde_json::json!({"network": "mainnet", "change": change, "index": index});
        text(handle, "receive_address", &input.to_string())["address"]
            .as_str()
            .expect("address")
            .to_owned()
    };
    let receive0 = address(false, 0);
    assert!(receive0.starts_with("kaspa:"));
    assert_eq!(address(false, 0), receive0);
    assert_ne!(address(true, 0), receive0);
    assert_ne!(address(false, 2), receive0);
    assert_ne!(address(false, 2), address(false, 1));

    assert_eq!(
        text(handle, "set_wallet_name", r#"{"index":0,"name":"Primary"}"#),
        serde_json::json!({"index": 0})
    );
    let wallets = text(handle, "wallets", "{}");
    let first = &wallets["wallets"][0];
    assert_eq!(first["index"], 0);
    assert_eq!(first["name"], "Primary");
    assert_eq!(first["active"], true);
    assert_eq!(first["kind"], "mnemonic");
    assert!(first["kpub"].as_str().expect("kpub").starts_with("kpub"));
    assert!(!first["fingerprint"]
        .as_str()
        .expect("fingerprint")
        .is_empty());

    let created12 = text(handle, "add_create_12", "{}");
    let created24 = text(handle, "add_create_24", "{}");
    let words = |value: &serde_json::Value| {
        value["recoveryPhrase"]
            .as_str()
            .expect("phrase")
            .split_whitespace()
            .count()
    };
    assert_eq!(words(&created12), 12);
    assert_eq!(words(&created24), 24);

    let count = text(handle, "wallets", "{}")["wallets"]
        .as_array()
        .expect("wallets")
        .len();
    assert_eq!(count, 3);
    assert_eq!(
        text(handle, "delete_wallet", r#"{"index":2}"#),
        serde_json::json!({"deleted": 2})
    );
    assert_eq!(
        text_error(handle, "delete_wallet", r#"{"index":99}"#),
        r#""InvalidWalletIndex""#
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn key_workflows_return_normalized_keys_and_multisig_material() {
    let handle = restored();
    let own = text(handle, "multisig_kpub", "{}")["kpub"]
        .as_str()
        .expect("kpub")
        .to_owned();
    assert_eq!(
        text(
            handle,
            "normalize_kpub",
            &serde_json::json!({"value": own}).to_string()
        ),
        serde_json::json!({"value": own})
    );

    let raw = text(
        handle,
        "import_raw_key",
        &serde_json::json!({"privateKey": format!("{:064x}", 1u8)}).to_string(),
    );
    assert_eq!(raw["kind"], "raw-private-key");
    assert_eq!(raw["index"], 1);

    let descriptor = format!("multi(1,{},{})", "11".repeat(32), "22".repeat(32));
    let imported = text(
        handle,
        "import_multisig",
        &serde_json::json!({"descriptor": descriptor, "network": "mainnet", "chain": 0, "index": 0})
            .to_string(),
    );
    assert_eq!(imported["threshold"], 1);
    assert_eq!(imported["participants"], 2);
    assert_eq!(imported["chain"], 0);
    assert_eq!(imported["index"], 0);
    assert!(imported["address"]
        .as_str()
        .expect("address")
        .starts_with("kaspa:"));
    assert!(imported["descriptor"]
        .as_str()
        .expect("descriptor")
        .starts_with("multi("));

    assert_eq!(
        text_error(handle, "import_xprv", r#"{"xprv":"invalid"}"#),
        r#""Custody(Bip32(InvalidKey))""#
    );
    assert_eq!(
        text_error(handle, "validate_address", r#"{"value":"bad"}"#),
        r#""Custody(InvalidToolInput)""#
    );
    assert_eq!(
        text_error(
            handle,
            "create_multisig",
            r#"{"threshold":2,"cosigners":[],"network":"mainnet","chain":0,"index":0}"#,
        ),
        r#""Custody(InvalidToolInput)""#
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn tool_workflows_return_derived_signed_and_decrypted_values() {
    let handle = restored();
    let phrase = text(handle, "bip85", r#"{"wordCount":12,"index":0}"#);
    assert_eq!(
        phrase["phrase"]
            .as_str()
            .expect("phrase")
            .split_whitespace()
            .count(),
        12
    );

    let signed = text(handle, "sign_message", r#"{"message":"KasKold"}"#);
    assert_eq!(signed["digestHex"].as_str().expect("digest").len(), 64);
    assert_eq!(
        signed["signatureHex"].as_str().expect("signature").len(),
        128
    );

    let committed = text(handle, "commit_secret", r#"{"secret":"secret"}"#);
    let payload = committed["payloadHex"]
        .as_str()
        .expect("payload")
        .to_owned();
    assert_eq!(
        text(
            handle,
            "decrypt_secret",
            &serde_json::json!({"payloadHex": payload}).to_string()
        ),
        serde_json::json!({"secret": "secret"})
    );

    assert_eq!(
        text(
            handle,
            "set_signing_policy",
            r#"{"notBeforeUtc":"","weeklyWindows":""}"#
        ),
        serde_json::json!({})
    );
    assert_eq!(
        text(handle, "clear_signing_policy", "{}"),
        serde_json::json!({})
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn a_hidden_key_wallet_receives_at_kip22_addresses_and_keeps_its_watch_key_out_of_summaries() {
    let handle = restored();
    let address = |network: &str, change: bool, index: u32| {
        let input = serde_json::json!({"network": network, "change": change, "index": index});
        text(handle, "receive_address", &input.to_string())["address"]
            .as_str()
            .expect("address")
            .to_owned()
    };
    let wallet = |field: &str| text(handle, "wallets", "{}")["wallets"][0][field].clone();
    assert!(address("mainnet", false, 0).starts_with("kaspa:q"));
    assert_eq!(wallet("addressType"), "standard");
    assert!(wallet("kpub").as_str().is_some());

    assert_eq!(
        text(handle, "set_address_type", r#"{"hiddenKey":true}"#),
        serde_json::json!({"addressType": "hiddenKey"})
    );
    let hidden = address("mainnet", false, 0);
    assert!(hidden.starts_with("kaspa:p"), "{hidden}");
    assert_eq!(address("mainnet", false, 0), hidden);
    assert_ne!(address("mainnet", true, 0), hidden);
    assert!(address("mainnet", true, 0).starts_with("kaspa:p"));
    assert_ne!(address("mainnet", false, 1), hidden);
    assert!(address("testnet-10", false, 0).starts_with("kaspatest:p"));
    assert_eq!(wallet("addressType"), "hiddenKey");
    assert!(wallet("kpub").is_null());

    assert_eq!(
        text_error(handle, "set_address_type", "{}"),
        text_error(handle, "set_address_type", r#"{"hiddenKey":"yes"}"#)
    );
    assert_eq!(
        text(handle, "set_address_type", r#"{"hiddenKey":false}"#),
        serde_json::json!({"addressType": "standard"})
    );
    assert!(address("mainnet", false, 0).starts_with("kaspa:q"));
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn a_raw_key_wallet_cannot_become_hidden_key() {
    let handle = restored();
    text(
        handle,
        "import_raw_key",
        &serde_json::json!({"privateKey": format!("{:064x}", 1u8)}).to_string(),
    );
    assert_eq!(
        text_error(handle, "set_address_type", r#"{"hiddenKey":true}"#),
        r#""Custody(UnsupportedForWalletType)""#
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn a_transaction_file_returns_the_review_of_what_it_spends() {
    let handle = restored();
    let operation = "transaction_file";
    let input = "{}";
    let wire = owned_compact_kspt(0);
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    let status = unsafe {
        kaskold_vault_workflow_text_with_bytes(
            handle,
            operation.as_ptr(),
            operation.len(),
            input.as_ptr(),
            input.len(),
            wire.as_ptr(),
            wire.len(),
        )
    };
    assert_eq!(
        status,
        OK,
        "{}",
        copy(handle, kaskold_vault_last_error_copy)
    );
    let review: serde_json::Value =
        serde_json::from_str(&copy(handle, kaskold_vault_last_text_copy)).expect("review JSON");
    assert_eq!(review["state"], "review");
    assert_eq!(review["network"], "MAINNET");
    assert_eq!(review["inputCount"], 1);
    assert_eq!(review["outputCount"], 1);
    assert_eq!(review["inputTotal"], "80000");
    assert_eq!(review["inputs"][0]["amount"], "80000");
    assert_eq!(review["inputs"].as_array().expect("inputs").len(), 1);
    assert_eq!(review["outputs"].as_array().expect("outputs").len(), 1);
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn byte_workflows_report_their_own_failures() {
    let handle = restored();
    for (operation, expected) in [
        ("recover_material", r#""Custody(InvalidMnemonicWordCount)""#),
        ("transaction_file", r#""Custody(InvalidToolInput)""#),
        ("normalize_covenant_backup", r#""InvalidCovenantBackup""#),
    ] {
        assert_eq!(bytes_error(handle, operation, "{}", b"bad"), expected);
    }
    for operation in ["stego_backup", "restore_stego"] {
        assert_eq!(
            bytes_error(
                handle,
                operation,
                r#"{"password":"CorrectHorse9"}"#,
                b"bad-jpeg",
            ),
            r#""Custody(BackupCryptoFailed)""#,
            "{operation}"
        );
    }
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn text_with_bytes_entry_point_returns_the_byte_workflow_status() {
    let handle = restored();
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    let call = |operation: &str, input: &str, data: &[u8]| unsafe {
        kaskold_vault_workflow_text_with_bytes(
            handle,
            operation.as_ptr(),
            operation.len(),
            input.as_ptr(),
            input.len(),
            data.as_ptr(),
            data.len(),
        )
    };
    assert_eq!(call("transaction_file", "{}", b"bad"), ERROR);
    assert_eq!(
        call("portable_backup", r#"{"password":"CorrectHorse9"}"#, b""),
        OK
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn create_accepts_both_word_counts_and_lock_forgets_the_wallet() {
    let handle = kaskold_vault_new();
    for words in [12u32, 24] {
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        assert_eq!(unsafe { kaskold_vault_create(handle, words) }, OK);
        let created: serde_json::Value =
            serde_json::from_str(&copy(handle, kaskold_vault_last_text_copy)).expect("JSON");
        assert_eq!(
            created["recoveryPhrase"]
                .as_str()
                .expect("phrase")
                .split_whitespace()
                .count(),
            words as usize
        );
    }
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    assert_eq!(unsafe { kaskold_vault_create(handle, 18) }, ERROR);
    assert_eq!(
        copy(handle, kaskold_vault_last_error_copy),
        "wallet word count must be 12 or 24"
    );

    let phrase = MNEMONIC.as_bytes();
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe {
            kaskold_vault_restore(handle, phrase.as_ptr(), phrase.len(), core::ptr::null(), 0)
        },
        OK
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    assert_eq!(unsafe { kaskold_vault_export_public_account(handle) }, OK);
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_lock(handle) };
    // Locking clears the last result and the unlocked wallet.
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_last_text_copy(handle, core::ptr::null_mut(), 0) },
        0
    );
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_export_public_account(handle) },
        ERROR
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}

#[test]
fn copy_entry_points_fail_closed_without_a_handle_or_a_signing_session() {
    use crate::native_ffi::{kaskold_vault_last_bytes_copy, kaskold_vault_response_frame_copy};

    let null = core::ptr::null_mut();
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_last_text_copy(null, null.cast(), 0) },
        -1
    );
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_last_bytes_copy(null, null.cast(), 0) },
        -1
    );
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_last_error_copy(null, null.cast(), 0) },
        -1
    );
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_response_frame_copy(null, 0, null.cast(), 0) },
        -1
    );

    let handle = restored();
    assert_eq!(
        // SAFETY: the handle is live (or null, which every export rejects) and each
        // pointer/length pair borrows a buffer that outlives the call.
        unsafe { kaskold_vault_response_frame_copy(handle, 0, core::ptr::null_mut(), 0) },
        -1
    );
    // SAFETY: the handle is live (or null, which every export rejects) and each
    // pointer/length pair borrows a buffer that outlives the call.
    unsafe { kaskold_vault_destroy(handle) };
}
