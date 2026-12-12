use crate::derivation::{bip32::derive_account_key, kip22};
use crate::privacy::pairing::{respond, PrivacyPairingError};
use shared_signer::{
    address_scheme::AddressScheme,
    pairing::{AddressBatchRequest, NONCE_LEN, REQUEST_LEN},
};

fn wire(request: AddressBatchRequest) -> [u8; REQUEST_LEN] {
    let mut wire = [0u8; REQUEST_LEN];
    shared_signer::pairing::encode_request(request, &mut wire).expect("request");
    wire
}

#[test]
fn response_round_trips_request_ranges() {
    let account = derive_account_key(&[0x33u8; 64]).expect("account");
    let request = shared_signer::pairing::AddressBatchRequest::new(
        [0x11; shared_signer::pairing::NONCE_LEN],
        7,
        2,
        19,
        1,
    );
    let mut wire = [0u8; shared_signer::pairing::REQUEST_LEN];
    shared_signer::pairing::encode_request(request, &mut wire).expect("request");
    let response = respond(&account, AddressScheme::Standard, &wire).expect("response");
    let parsed = shared_signer::pairing::parse_response(&response).expect("parse response");
    assert_eq!(parsed.request(), request);
    assert!(parsed.receive_key(0).is_some());
    assert!(parsed.receive_key(1).is_some());
    assert!(parsed.change_key(0).is_some());
}

#[test]
fn pairing_error_messages_cover_every_stable_variant() {
    for error in [
        PrivacyPairingError::InvalidRequest,
        PrivacyPairingError::SchemeMismatch,
        PrivacyPairingError::Derivation,
        PrivacyPairingError::Encoding,
    ] {
        assert!(!error.message().is_empty());
    }
}

#[test]
fn a_hidden_key_wallet_answers_only_hidden_key_requests_with_kip22_keys() {
    let seed = [0x33u8; 64];
    let hidden_account = kip22::derive_account_key(&seed, 0).expect("KIP-22 account");
    let request = AddressBatchRequest::new([0x22; NONCE_LEN], 3, 1, 0, 1)
        .with_scheme(AddressScheme::HiddenKey);
    let response =
        respond(&hidden_account, AddressScheme::HiddenKey, &wire(request)).expect("response");
    let parsed = shared_signer::pairing::parse_response(&response).expect("parse response");
    assert_eq!(parsed.request(), request);
    let expected = kip22::derive_address_key(&hidden_account, kip22::Chain::Receive, 3)
        .and_then(|key| key.public_key_x_only())
        .expect("KIP-22 receive key");
    assert_eq!(parsed.receive_key(0), Some(&expected));
    let change = kip22::derive_address_key(&hidden_account, kip22::Chain::Change, 0)
        .and_then(|key| key.public_key_x_only())
        .expect("KIP-22 change key");
    assert_eq!(parsed.change_key(0), Some(&change));

    let standard_account = derive_account_key(&seed).expect("account");
    assert_eq!(
        respond(&standard_account, AddressScheme::Standard, &wire(request)),
        Err(PrivacyPairingError::SchemeMismatch)
    );
    let standard_request = AddressBatchRequest::new([0x22; NONCE_LEN], 3, 1, 0, 1);
    assert_eq!(
        respond(
            &hidden_account,
            AddressScheme::HiddenKey,
            &wire(standard_request)
        ),
        Err(PrivacyPairingError::SchemeMismatch)
    );
}
