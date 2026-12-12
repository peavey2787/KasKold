use crate::account_key::{ACCOUNT_KEY_CHILD_INDEX, ACCOUNT_KEY_PAYLOAD_LEN, ACCOUNT_KEY_VERSION};
use crate::address_scheme::{
    decode_watch_key_text, encode_watch_key_text, AddressScheme, WATCH_KEY_TEXT_MAX_LEN,
};

fn payload() -> [u8; ACCOUNT_KEY_PAYLOAD_LEN] {
    let mut payload = [0x11u8; ACCOUNT_KEY_PAYLOAD_LEN];
    payload[..4].copy_from_slice(&ACCOUNT_KEY_VERSION);
    payload[4] = 3;
    payload[9..13].copy_from_slice(&ACCOUNT_KEY_CHILD_INDEX.to_be_bytes());
    payload[45] = 0x02;
    payload
}

fn text(scheme: AddressScheme) -> std::vec::Vec<u8> {
    let mut output = [0u8; WATCH_KEY_TEXT_MAX_LEN];
    let len = encode_watch_key_text(scheme, &payload(), &mut output).expect("watch key");
    output[..len].to_vec()
}

#[test]
fn scheme_codes_round_trip_and_unknown_codes_are_refused() {
    for scheme in [AddressScheme::Standard, AddressScheme::HiddenKey] {
        assert_eq!(AddressScheme::from_code(scheme.code()), Some(scheme));
    }
    assert_eq!(AddressScheme::from_code(2), None);
    assert_eq!(AddressScheme::default(), AddressScheme::Standard);
    assert!(AddressScheme::HiddenKey.is_hidden_key());
    assert!(!AddressScheme::Standard.is_hidden_key());
}

#[test]
fn watch_key_text_names_its_scheme_and_round_trips() {
    let standard = text(AddressScheme::Standard);
    let hidden = text(AddressScheme::HiddenKey);
    assert!(standard.starts_with(b"kpub1:"));
    assert_eq!(hidden.len(), WATCH_KEY_TEXT_MAX_LEN);
    assert_eq!(&hidden[..1], b"h");
    assert_eq!(&hidden[1..], standard.as_slice());
    assert_eq!(
        decode_watch_key_text(&standard),
        Some((AddressScheme::Standard, payload()))
    );
    assert_eq!(
        decode_watch_key_text(&hidden),
        Some((AddressScheme::HiddenKey, payload()))
    );
}

#[test]
fn malformed_watch_key_text_is_refused() {
    let hidden = text(AddressScheme::HiddenKey);
    assert_eq!(decode_watch_key_text(b""), None);
    assert_eq!(decode_watch_key_text(b"h"), None);
    assert_eq!(decode_watch_key_text(&hidden[..hidden.len() - 1]), None);
    let mut doubled = std::vec![b'h'];
    doubled.extend_from_slice(&hidden);
    assert_eq!(decode_watch_key_text(&doubled), None);
    let mut invalid = payload();
    invalid[45] = 0x04;
    let mut output = [0u8; WATCH_KEY_TEXT_MAX_LEN];
    assert_eq!(
        encode_watch_key_text(AddressScheme::HiddenKey, &invalid, &mut output),
        None
    );
}
