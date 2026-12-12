use shared_signer::pairing::{
    account_fingerprint, encode_response_header, parse_request, PUBLIC_KEY_LEN,
};

use crate::pairing::{paired_wallet, pairing_request};

/// The x-only keys of G, 2G and 3G: real points, as the signer would answer.
const KEYS: [&str; 3] = [
    "79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",
    "c6047f9441ed7d6d3045406e95c07cd85c778e4b8cef3ca7abac09b95c709ee5",
    "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9",
];

fn answer(request_hex: &str, chain_code: u8) -> String {
    let request = parse_request(&hex::decode(request_hex).expect("hex")).expect("a request");
    assert!(request.scheme.is_hidden_key());
    let mut response = vec![0u8; request.response_len()];
    let fingerprint = account_fingerprint(&[0x02; 33], &[chain_code; 32]);
    let mut cursor = encode_response_header(request, fingerprint, &mut response).expect("header");
    for key in KEYS.iter().cycle().take(request.key_count()) {
        response[cursor..cursor + PUBLIC_KEY_LEN].copy_from_slice(&hex::decode(key).unwrap());
        cursor += PUBLIC_KEY_LEN;
    }
    hex::encode(response)
}

fn wallet(json: &str) -> serde_json::Value {
    serde_json::from_str(json).expect("wallet JSON")
}

#[test]
fn a_pairing_answer_becomes_a_hidden_key_wallet_and_a_later_one_extends_it() {
    let request = pairing_request(0, 2, 0, 1).expect("request");
    let first = paired_wallet(&answer(&request, 0x44), "testnet-10", "").expect("import");
    let imported = wallet(&first);
    assert_eq!(imported["format"], "hidden_key");
    assert_eq!(imported["kpub"], "");
    assert_eq!(imported["receive_addresses"].as_array().unwrap().len(), 2);
    assert!(imported["receive_addresses"][0]
        .as_str()
        .unwrap()
        .starts_with("kaspatest:p"));

    let request = pairing_request(2, 1, 1, 1).expect("second request");
    let extended = wallet(&paired_wallet(&answer(&request, 0x44), "testnet-10", &first).unwrap());
    assert_eq!(extended["receive_addresses"].as_array().unwrap().len(), 3);
    assert_eq!(extended["change_addresses"].as_array().unwrap().len(), 2);
}

#[test]
fn an_answer_is_taken_once_and_only_from_the_wallets_own_signer() {
    let request = pairing_request(0, 1, 0, 1).expect("request");
    let response = answer(&request, 0x44);
    let first = paired_wallet(&response, "testnet-10", "").expect("import");
    assert!(paired_wallet(&response, "testnet-10", "")
        .unwrap_err()
        .contains("no pending request"));

    let request = pairing_request(1, 1, 1, 1).expect("other signer request");
    assert!(paired_wallet(&answer(&request, 0x55), "testnet-10", &first)
        .unwrap_err()
        .contains("different signer account"));
    assert!(paired_wallet("00", "nowhere", "").is_err());
}
