//! The input-claim ledger gates approval, survives a lock, and reaches another
//! runtime only through the encoded form a shell saves.

use super::{owned_compact_kspt, VaultRuntime, VaultRuntimeError, MNEMONIC};
use hot_wallet::{ClaimConflict, HotWalletError, INPUT_CLAIM_LEDGER_LEN};
use offline_signer::transaction::{
    kspt::{parse_compact_kspt, serialize_compact_kspt_vec},
    model::Transaction,
};

const SIGNED_AMOUNT: u64 = 80_000;

/// The fixture request with its input claiming `amount` instead.
fn request_claiming(amount: u64) -> Vec<u8> {
    let mut transaction = Transaction::try_new().expect("transaction allocation");
    parse_compact_kspt(&owned_compact_kspt(0), &mut transaction).expect("fixture parses");
    transaction.inputs[0].utxo_entry.amount = amount;
    serialize_compact_kspt_vec(&transaction).expect("fixture serializes")
}

fn unlocked_runtime() -> VaultRuntime {
    let mut runtime = VaultRuntime::new();
    runtime
        .restore_wallet(MNEMONIC, "")
        .expect("known mnemonic restores");
    runtime
}

fn approve_claiming(runtime: &mut VaultRuntime, amount: u64) -> Result<(), VaultRuntimeError> {
    runtime.load_transaction_file(&request_claiming(amount))?;
    let frames = runtime.approve(0)?;
    assert!(!frames.is_empty(), "an approval yields response frames");
    Ok(())
}

fn is_claim_conflict(result: Result<(), VaultRuntimeError>) -> bool {
    matches!(
        result,
        Err(VaultRuntimeError::Custody(
            HotWalletError::InputClaimConflict(ClaimConflict { input_index: 0 })
        ))
    )
}

#[test]
fn approve_refuses_an_amount_contradicting_an_earlier_signing() {
    let mut runtime = unlocked_runtime();
    approve_claiming(&mut runtime, SIGNED_AMOUNT).expect("a first signing is approved");
    approve_claiming(&mut runtime, SIGNED_AMOUNT).expect("the same claim signs again");

    assert!(is_claim_conflict(approve_claiming(
        &mut runtime,
        SIGNED_AMOUNT + 1
    )));
    assert!(matches!(
        runtime.signed_response_frames(),
        Err(VaultRuntimeError::NoSignedResponse)
    ));
    assert!(matches!(
        runtime.review_transaction(),
        Err(VaultRuntimeError::NoPendingReview)
    ));
}

#[test]
fn claims_survive_a_lock_and_reach_another_runtime_only_through_the_saved_ledger() {
    let mut runtime = unlocked_runtime();
    let empty = runtime.input_claims();
    assert_eq!(empty.len(), INPUT_CLAIM_LEDGER_LEN);
    approve_claiming(&mut runtime, SIGNED_AMOUNT).expect("a first signing is approved");
    let saved = runtime.input_claims();
    assert_ne!(saved, empty);

    runtime.lock_wallet();
    runtime
        .restore_wallet(MNEMONIC, "")
        .expect("the wallet unlocks again");
    assert!(is_claim_conflict(approve_claiming(
        &mut runtime,
        SIGNED_AMOUNT + 1
    )));

    let mut restarted = unlocked_runtime();
    restarted
        .load_input_claims(&saved)
        .expect("a saved ledger loads");
    assert_eq!(restarted.input_claims(), saved);
    assert!(is_claim_conflict(approve_claiming(
        &mut restarted,
        SIGNED_AMOUNT + 1
    )));

    let mut forgetful = unlocked_runtime();
    approve_claiming(&mut forgetful, SIGNED_AMOUNT + 1)
        .expect("without the saved ledger no earlier claim binds");
}

#[test]
fn a_ledger_no_vault_saved_is_refused_and_the_current_one_kept() {
    let mut runtime = unlocked_runtime();
    approve_claiming(&mut runtime, SIGNED_AMOUNT).expect("a first signing is approved");
    let saved = runtime.input_claims();

    // One claim: `len` and `next` are both 1, so `next` 0 cannot follow it.
    let mut torn = saved.clone();
    torn[2] ^= 1;
    let mut extended = saved.clone();
    extended.push(0);
    for refused in [&saved[..saved.len() - 1], &extended, &[], &torn] {
        assert!(matches!(
            runtime.load_input_claims(refused),
            Err(VaultRuntimeError::InvalidInputClaims)
        ));
        assert_eq!(runtime.input_claims(), saved);
    }
}
