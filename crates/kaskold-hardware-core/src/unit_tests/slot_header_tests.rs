use crate::storage::wallet_slot::slot_header::{decode, encode, SlotHeader, SlotHeaderError};

#[test]
fn every_valid_header_round_trips_to_a_distinct_byte() {
    let mut seen = std::collections::BTreeSet::new();
    for source in 1..=4 {
        for hidden_key in [false, true] {
            if hidden_key && source > 2 {
                continue;
            }
            for network in 0..3 {
                for protection in 1..=3 {
                    let header = SlotHeader {
                        source,
                        network,
                        protection,
                        hidden_key,
                    };
                    let byte = encode(header);
                    assert!(seen.insert(byte), "{byte:#04x} is ambiguous");
                    assert_eq!(decode(byte), Ok(header));
                }
            }
        }
    }
}

#[test]
fn every_decodable_byte_is_canonical() {
    for value in 0..=u8::MAX {
        if let Ok(header) = decode(value) {
            assert_eq!(encode(header), value, "{value:#04x}");
        }
    }
}

#[test]
fn the_wire_layout_is_pinned() {
    // Mnemonic24 on Testnet-12 with a password: tag 2 + 3 * 3 = 11.
    let header = SlotHeader {
        source: 2,
        network: 2,
        protection: 3,
        hidden_key: false,
    };
    assert_eq!(encode(header), 0xb2);
    assert_eq!(
        encode(SlotHeader {
            hidden_key: true,
            ..header
        }),
        0xba
    );
}

#[test]
fn only_a_recovery_phrase_slot_keeps_the_hidden_key_flag() {
    // A raw key (3) or account XPrv (4) has no hidden-key account to derive.
    for source in [3, 4] {
        let header = SlotHeader {
            source,
            network: 0,
            protection: 1,
            hidden_key: true,
        };
        let byte = encode(header);
        assert_eq!(byte & 0x08, 0, "{byte:#04x}");
        assert_eq!(decode(byte | 0x08), Err(SlotHeaderError::Canonical));
    }
}

#[test]
fn an_empty_slot_encodes_as_zero_whatever_it_carried() {
    assert_eq!(
        encode(SlotHeader {
            source: 0,
            network: 2,
            protection: 3,
            hidden_key: true,
        }),
        0
    );
    assert_eq!(
        decode(0),
        Ok(SlotHeader {
            source: 0,
            network: 0,
            protection: 1,
            hidden_key: false,
        })
    );
    assert_eq!(decode(0x08), Err(SlotHeaderError::Canonical));
}

#[test]
fn malformed_headers_are_rejected() {
    assert_eq!(decode(0x35), Err(SlotHeaderError::Source));
    assert_eq!(decode(0x0f), Err(SlotHeaderError::Source));
    assert_eq!(decode(0x10), Err(SlotHeaderError::Canonical));
    // A record with no protection code (tag below 3) has no defined protection.
    assert_eq!(decode(0x01), Err(SlotHeaderError::Canonical));
    assert_eq!(decode(0x21), Err(SlotHeaderError::Canonical));
    // Tag 12 and above would be protection code 4.
    assert_eq!(decode(0xc1), Err(SlotHeaderError::Canonical));
}
