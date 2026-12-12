use super::restored_wallet;
use crate::{HotWalletError, OutputOwnership};
use offline_signer::{
    address::{p2pk_script, p2sh_script, script_hash, KaspaNetwork},
    derivation::{
        kip22::{self, Chain},
        xpub,
    },
    transaction::{
        kspt::serialize_compact_kspt_vec,
        model::{CovenantExecution, Transaction},
    },
};
use shared_signer::{
    address_scheme::{decode_watch_key_text, AddressScheme},
    pairing::{encode_request, parse_response, AddressBatchRequest, NONCE_LEN, REQUEST_LEN},
};

fn wallet_key(chain: Chain, index: u32) -> [u8; 32] {
    let wallet = restored_wallet();
    let account = kip22::derive_account_key(&wallet.seed.bytes, 0).expect("KIP-22 account");
    kip22::derive_address_key(&account, chain, index)
        .expect("KIP-22 key")
        .public_key_x_only()
        .expect("KIP-22 public key")
}

fn kip22_script(xonly: &[u8; 32]) -> [u8; 35] {
    p2sh_script(&kip22::redeem_script_hash(xonly))
}

fn set_script(target: &mut offline_signer::transaction::model::ScriptPublicKey, script: &[u8]) {
    target.script[..script.len()].copy_from_slice(script);
    target.script_len = script.len();
}

/// A KIP-22 spend paying a foreign key, with its second output at `change`.
fn spend(source: &[u8; 32], change: &[u8]) -> Vec<u8> {
    spend_from(&kip22_script(source), &kip22::redeem_script(source), change)
}

/// A spend of the script-hash coin at `coin`, revealing `redeem`.
fn spend_from(coin: &[u8], redeem: &[u8], change: &[u8]) -> Vec<u8> {
    let mut transaction = Transaction::try_new().expect("transaction allocation");
    transaction.version = 1;
    transaction.network = KaspaNetwork::Mainnet;
    transaction.num_inputs = 1;
    transaction.num_outputs = 2;
    transaction.inputs[0].previous_outpoint.transaction_id = [0x11; 32];
    transaction.inputs[0].sequence = u64::MAX;
    transaction.inputs[0].sig_op_count = 1;
    transaction.inputs[0].covenant_execution = Some(CovenantExecution {
        supplied_mask: 0,
        supplied_true_mask: 0,
    });
    transaction.inputs[0].utxo_entry.amount = 100_000;
    set_script(
        &mut transaction.inputs[0].utxo_entry.script_public_key,
        coin,
    );
    transaction
        .store_redeem(0, redeem)
        .expect("store redeem script");
    transaction.outputs[0].value = 30_000;
    set_script(
        &mut transaction.outputs[0].script_public_key,
        &p2pk_script(&[0x44; 32]),
    );
    transaction.outputs[1].value = 69_000;
    set_script(&mut transaction.outputs[1].script_public_key, change);
    serialize_compact_kspt_vec(&transaction).expect("KIP-22 fixture serializes")
}

#[test]
fn own_change_is_not_presented_as_a_payment() {
    let source = wallet_key(Chain::Receive, 2);
    let change = kip22_script(&wallet_key(Chain::Change, 3));
    let review = restored_wallet()
        .review_compact_kspt(&spend(&source, &change))
        .expect("KIP-22 spend reviews");
    assert_eq!(review.outputs[0].ownership, OutputOwnership::External);
    assert_eq!(review.outputs[1].ownership, OutputOwnership::Change);
    assert_eq!(review.change_total, 69_000);
    assert_eq!(review.external_total, 30_000);
}

#[test]
fn a_foreign_script_hash_stays_a_payment() {
    let source = wallet_key(Chain::Receive, 0);
    let review = restored_wallet()
        .review_compact_kspt(&spend(&source, &kip22_script(&[0x55; 32])))
        .expect("KIP-22 spend reviews");
    assert_eq!(review.outputs[1].ownership, OutputOwnership::External);
    assert_eq!(review.external_total, 99_000);
}

#[test]
fn a_script_hash_coin_that_is_not_kip22_is_refused() {
    let redeem = [0x51];
    let change = kip22_script(&wallet_key(Chain::Change, 0));
    let spend = spend_from(&p2sh_script(&script_hash(&redeem)), &redeem, &change);
    assert!(matches!(
        restored_wallet().review_compact_kspt(&spend),
        Err(HotWalletError::InvalidToolInput)
    ));
}

#[test]
fn the_seed_signs_its_own_kip22_coin() {
    let source = wallet_key(Chain::Receive, 2);
    let change = kip22_script(&wallet_key(Chain::Change, 0));
    let signed = restored_wallet()
        .sign_compact_kspt(&spend(&source, &change))
        .expect("KIP-22 spend signs");
    assert_ne!(signed, spend(&source, &change));
}

#[test]
fn anti_klepto_finalizes_a_kip22_spend_with_the_hidden_key_account() {
    let source = wallet_key(Chain::Receive, 2);
    let change = kip22_script(&wallet_key(Chain::Change, 0));
    super::anti_klepto_round_trip(&restored_wallet(), &spend(&source, &change))
        .expect("KIP-22 spend finalizes");
}

#[test]
fn a_key_the_seed_does_not_hold_cannot_sign() {
    let change = kip22_script(&wallet_key(Chain::Change, 0));
    assert!(restored_wallet()
        .sign_compact_kspt(&spend(&[0x66; 32], &change))
        .is_err());
}

fn hidden_key_wallet() -> crate::HotWallet {
    let mut wallet = restored_wallet();
    wallet
        .set_address_scheme(AddressScheme::HiddenKey)
        .expect("a recovery phrase reaches the hidden-key account");
    wallet
}

#[test]
fn a_hidden_key_wallet_receives_at_kip22_addresses_on_both_chains() {
    let wallet = hidden_key_wallet();
    for (change, chain) in [(false, Chain::Receive), (true, Chain::Change)] {
        let address = wallet
            .derive_address(KaspaNetwork::Mainnet, change, 2)
            .expect("hidden-key address");
        assert_eq!(address, kip22::address(&wallet_key(chain, 2), "kaspa"));
        assert_ne!(
            address,
            restored_wallet()
                .derive_address(KaspaNetwork::Mainnet, change, 2)
                .expect("standard address")
        );
    }
}

#[test]
fn only_a_recovery_phrase_wallet_can_be_hidden_key() {
    let mut wallet =
        crate::HotWallet::import_raw_private_key_hex(&"11".repeat(32)).expect("raw key imports");
    assert!(matches!(
        wallet.set_address_scheme(AddressScheme::HiddenKey),
        Err(HotWalletError::UnsupportedForWalletType)
    ));
    assert_eq!(wallet.address_scheme(), AddressScheme::Standard);
    assert!(wallet.set_address_scheme(AddressScheme::Standard).is_ok());
}

#[test]
fn a_hidden_key_watch_key_names_its_scheme_and_holds_the_kip22_account() {
    let text = hidden_key_wallet()
        .export_kpub()
        .expect("hidden-key watch key");
    let (scheme, payload) = decode_watch_key_text(text.as_bytes()).expect("watch-key text");
    assert_eq!(scheme, AddressScheme::HiddenKey);
    let mut expected = [0u8; xpub::XPUB_PAYLOAD_LEN];
    xpub::derive_kip22_raw_kpub_payload(&restored_wallet().seed.bytes, &mut expected)
        .expect("KIP-22 payload");
    assert_eq!(payload, expected);
    let standard = restored_wallet().export_kpub().expect("standard watch key");
    assert_eq!(
        decode_watch_key_text(standard.as_bytes()).map(|(scheme, _)| scheme),
        Some(AddressScheme::Standard)
    );
}

#[test]
fn pairing_answers_with_keys_of_the_wallet_scheme_only() {
    let request = |scheme| {
        let mut wire = [0u8; REQUEST_LEN];
        let batch = AddressBatchRequest::new([7; NONCE_LEN], 2, 1, 0, 1).with_scheme(scheme);
        encode_request(batch, &mut wire).expect("pairing request");
        wire
    };
    let wallet = hidden_key_wallet();
    let response = wallet
        .privacy_pairing_response(&request(AddressScheme::HiddenKey))
        .expect("hidden-key pairing");
    let parsed = parse_response(&response).expect("pairing response");
    assert_eq!(parsed.receive_key(0), Some(&wallet_key(Chain::Receive, 2)));
    assert_eq!(parsed.change_key(0), Some(&wallet_key(Chain::Change, 0)));
    assert!(wallet
        .privacy_pairing_response(&request(AddressScheme::Standard))
        .is_err());
    assert!(restored_wallet()
        .privacy_pairing_response(&request(AddressScheme::HiddenKey))
        .is_err());

    let xprv = restored_wallet()
        .backup_account_xprv()
        .expect("account XPrv");
    let account = crate::HotWallet::import_account_xprv(&xprv).expect("account XPrv import");
    assert_eq!(
        account
            .privacy_pairing_response(&request(AddressScheme::Standard))
            .expect("account-key pairing"),
        restored_wallet()
            .privacy_pairing_response(&request(AddressScheme::Standard))
            .expect("seed pairing")
    );
}

#[test]
fn a_hidden_key_wallet_exports_the_key_behind_its_own_address_and_no_xprv() {
    let wallet = hidden_key_wallet();
    let exported = wallet
        .backup_receive_private_key_hex(3)
        .expect("receive key exports");
    let account = kip22::derive_account_key(&wallet.seed.bytes, 0).expect("KIP-22 account");
    let child = kip22::derive_address_key(&account, Chain::Receive, 3).expect("KIP-22 key");
    let expected: String = child
        .private_key_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(exported.as_str(), expected);
    assert_ne!(
        exported.as_str(),
        restored_wallet()
            .backup_receive_private_key_hex(3)
            .expect("standard key")
            .as_str()
    );
    assert!(matches!(
        wallet.backup_account_xprv(),
        Err(HotWalletError::UnsupportedForWalletType)
    ));
    assert!(matches!(
        wallet.portable_xprv_backup("correct horse battery staple 42!"),
        Err(HotWalletError::UnsupportedForWalletType)
    ));
}
