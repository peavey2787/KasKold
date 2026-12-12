use shared_signer::pairing::{account_fingerprint, encode_response_header};

use super::coverage_ratchet::canonical_account_key;
use super::*;
use crate::account::format_address;

const KEYS: [[u8; 32]; 3] = [[0x11; 32], [0x22; 32], [0x33; 32]];

fn hidden_key_batch_for(nonce: [u8; 16]) -> PrivacyAddressBatch {
    let request = create_privacy_pairing_request(nonce, AddressFormat::HiddenKey, 4, 2, 9, 1)
        .expect("hidden-key request");
    let wire_request = request.wire_request().expect("wire request");
    let mut response = vec![0u8; wire_request.response_len()];
    let fingerprint = account_fingerprint(&[0x02; 33], &[0x44; 32]);
    let mut cursor =
        encode_response_header(wire_request, fingerprint, &mut response).expect("header");
    for key in KEYS {
        response[cursor..cursor + 32].copy_from_slice(&key);
        cursor += 32;
    }
    accept_privacy_pairing_response(&request, &response, Network::Testnet10, None)
        .expect("hidden-key response")
}

#[test]
fn a_hidden_key_pairing_answers_with_script_hash_addresses_and_their_keys() {
    let batch = hidden_key_batch_for([0x61; 16]);
    assert_eq!(batch.address_format, AddressFormat::HiddenKey);
    let addresses = batch
        .receive_addresses
        .iter()
        .chain(&batch.change_addresses);
    for (address, key) in addresses.zip(KEYS) {
        assert_eq!(address.public_key, hex::encode(key));
        assert_eq!(
            address.address,
            format_address(&key, AddressFormat::HiddenKey, "kaspatest")
        );
        let (version, _) = decode_address(&address.address).expect("an address");
        assert_eq!(version, 0x08, "a hidden-key address is pay-to-script-hash");
    }

    let imported = batch.hidden_key_batch().expect("a hidden-key batch");
    assert_eq!(imported.account_id, batch.account_fingerprint);
    assert_eq!(imported.receive_start, 4);
    assert_eq!(imported.change_start, 9);
    assert_eq!(
        imported.receive_keys,
        [hex::encode(KEYS[0]), hex::encode(KEYS[1])]
    );
    assert_eq!(imported.change_keys, [hex::encode(KEYS[2])]);
}

#[test]
fn a_hidden_key_batch_refuses_a_standard_batch_and_any_altered_entry() {
    let mismatch =
        |batch: &PrivacyAddressBatch| batch.hidden_key_batch().err().map(|error| error.kind());
    let batch = hidden_key_batch_for([0x62; 16]);

    let mut standard = batch.clone();
    standard.address_format = AddressFormat::Standard;
    assert_eq!(
        mismatch(&standard),
        Some(ProtocolErrorKind::PairingMismatch)
    );

    let mut swapped = batch.clone();
    swapped.receive_addresses[0].address = swapped.receive_addresses[1].address.clone();
    assert_eq!(mismatch(&swapped), Some(ProtocolErrorKind::PairingMismatch));

    let mut gap = batch.clone();
    gap.receive_addresses[1].index = 6;
    assert_eq!(mismatch(&gap), Some(ProtocolErrorKind::PairingMismatch));

    // A chain that would run past the last index is refused, not overflowed.
    let mut past_the_end = batch.clone();
    past_the_end.receive_addresses[0].index = u32::MAX;
    past_the_end.receive_addresses[1].index = 0;
    assert_eq!(
        mismatch(&past_the_end),
        Some(ProtocolErrorKind::PairingMismatch)
    );

    let mut short_key = batch;
    short_key.change_addresses[0].public_key = "11".to_string();
    assert_eq!(
        mismatch(&short_key),
        Some(ProtocolErrorKind::MalformedRequest)
    );
}

#[test]
fn address_formats_parse_by_their_json_names() {
    assert_eq!(
        parse_address_format("standard"),
        Ok(AddressFormat::Standard)
    );
    assert_eq!(
        parse_address_format("hidden_key"),
        Ok(AddressFormat::HiddenKey)
    );
    assert_eq!(
        parse_address_format("hiddenKey").unwrap_err().kind(),
        ProtocolErrorKind::MalformedRequest
    );
}

#[test]
fn a_watch_key_imports_as_the_scheme_its_text_names() {
    use shared_signer::address_scheme::{
        encode_watch_key_text, AddressScheme, WATCH_KEY_TEXT_MAX_LEN,
    };
    let (kpub_text, payload) = canonical_account_key();
    let mut text = [0u8; WATCH_KEY_TEXT_MAX_LEN];
    let length =
        encode_watch_key_text(AddressScheme::HiddenKey, &payload, &mut text).expect("hkpub");
    let hkpub_text = std::str::from_utf8(&text[..length]).expect("ascii");
    assert!(hkpub_text.starts_with("hkpub1:"));

    let standard = import_kpub(&kpub_text, "kaspa").expect("standard watch key");
    let hidden = import_kpub(hkpub_text, "kaspa").expect("hidden-key watch key");
    assert_eq!(standard.format, AddressFormat::Standard);
    assert_eq!(hidden.format, AddressFormat::HiddenKey);
    assert_eq!(
        standard.receive_addresses.len(),
        hidden.receive_addresses.len()
    );
    for (plain, hidden) in standard
        .receive_addresses
        .iter()
        .zip(&hidden.receive_addresses)
    {
        assert_ne!(plain, hidden);
        let (version, _) = decode_address(hidden).expect("an address");
        assert_eq!(version, 0x08);
    }
}
