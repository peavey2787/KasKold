use super::{
    compact_kspt_spending, owned_compact_kspt, restored_wallet, HotWallet, HotWalletError,
    MNEMONIC_12, MNEMONIC_24,
};
use crate::{ClaimConflict, InputClaimLedger, INPUT_CLAIM_LEDGER_LEN};
use offline_signer::transaction::{
    kspt::{parse_compact_kspt, serialize_compact_kspt_vec},
    model::Transaction,
};
use shared_signer::address_scheme::AddressScheme;

/// `wire` with its first input claiming `amount` instead.
fn claiming(wire: &[u8], amount: u64) -> Vec<u8> {
    let mut transaction = Transaction::try_new().expect("transaction allocation");
    parse_compact_kspt(wire, &mut transaction).expect("fixture parses");
    transaction.inputs[0].utxo_entry.amount = amount;
    serialize_compact_kspt_vec(&transaction).expect("fixture serializes")
}

fn encoded(ledger: &InputClaimLedger) -> [u8; INPUT_CLAIM_LEDGER_LEN] {
    let mut out = [0u8; INPUT_CLAIM_LEDGER_LEN];
    ledger.encode(&mut out);
    out
}

#[test]
fn a_wallet_refuses_an_amount_that_contradicts_one_it_signed_under() {
    let wallet = restored_wallet();
    let wire = owned_compact_kspt(&wallet);
    let mut ledger = InputClaimLedger::new();
    wallet
        .admit_input_claims(&mut ledger, &wire)
        .expect("a first claim is admitted");
    wallet
        .admit_input_claims(&mut ledger, &wire)
        .expect("the same claim is admitted again");
    assert_eq!(ledger.len(), 1);
    let before = encoded(&ledger);

    let overstated = claiming(&wire, 150_000);
    assert!(matches!(
        wallet.admit_input_claims(&mut ledger, &overstated),
        Err(HotWalletError::InputClaimConflict(ClaimConflict {
            input_index: 0
        }))
    ));
    assert_eq!(encoded(&ledger), before, "a refused claim changes nothing");
}

/// Claim the outpoint in `wire` at a different amount under each wallet,
/// then check every wallet still holds exactly the amount it claimed.
fn assert_separate_claims(wallets: &[HotWallet], wire: &[u8]) {
    let mut ledger = InputClaimLedger::new();
    for (wallet, amount) in wallets.iter().zip(200_000u64..) {
        wallet
            .admit_input_claims(&mut ledger, &claiming(wire, amount))
            .expect("another wallet's claim does not bind this one");
    }
    assert_eq!(ledger.len(), wallets.len());
    for (wallet, amount) in wallets.iter().zip(200_000u64..) {
        wallet
            .admit_input_claims(&mut ledger, &claiming(wire, amount))
            .expect("a wallet's own claim stands");
        assert!(matches!(
            wallet.admit_input_claims(&mut ledger, &claiming(wire, amount + 1)),
            Err(HotWalletError::InputClaimConflict(_))
        ));
    }
}

#[test]
fn each_secret_keys_its_own_claims() {
    let wallets = [
        restored_wallet(),
        HotWallet::restore(MNEMONIC_24, "").expect("24-word mnemonic restores"),
        HotWallet::restore(MNEMONIC_12, "a passphrase").expect("passphrase wallet restores"),
        HotWallet::import_raw_private_key_hex(&format!("{:064x}", 1u8)).expect("raw key import"),
        HotWallet::import_raw_private_key_hex(&format!("{:064x}", 2u8)).expect("raw key import"),
    ];
    assert_separate_claims(&wallets, &compact_kspt_spending(&[0x51]));
}

#[test]
fn every_wallet_holding_one_account_shares_its_claims() {
    let mnemonic = restored_wallet();
    let mut hidden_key = restored_wallet();
    hidden_key
        .set_address_scheme(AddressScheme::HiddenKey)
        .expect("a recovery phrase reaches the hidden-key account");
    let account =
        HotWallet::import_account_xprv(&mnemonic.backup_account_xprv().expect("account XPrv"))
            .expect("account XPrv import");
    let other_account = HotWallet::import_account_xprv(
        &HotWallet::restore(MNEMONIC_24, "")
            .expect("24-word mnemonic restores")
            .backup_account_xprv()
            .expect("account XPrv"),
    )
    .expect("account XPrv import");

    let wire = compact_kspt_spending(&[0x52]);
    let mut ledger = InputClaimLedger::new();
    mnemonic
        .admit_input_claims(&mut ledger, &claiming(&wire, 300_000))
        .expect("a first claim is admitted");
    for holder in [&hidden_key, &account] {
        assert!(matches!(
            holder.admit_input_claims(&mut ledger, &claiming(&wire, 300_001)),
            Err(HotWalletError::InputClaimConflict(_))
        ));
        holder
            .admit_input_claims(&mut ledger, &claiming(&wire, 300_000))
            .expect("the phrase's claim binds every wallet holding its account");
    }
    assert_separate_claims(&[account, other_account], &wire);
}

#[test]
fn a_malformed_request_records_no_claim() {
    let wallet = restored_wallet();
    let mut ledger = InputClaimLedger::new();
    assert!(matches!(
        wallet.admit_input_claims(&mut ledger, b"not a transaction"),
        Err(HotWalletError::InvalidToolInput)
    ));
    assert!(ledger.is_empty());
}
