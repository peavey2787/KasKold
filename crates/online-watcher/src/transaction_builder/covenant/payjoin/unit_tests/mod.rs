use super::*;
use crate::account::address;

fn utxo(byte: u8, amount: u64) -> UtxoEntry {
    UtxoEntry {
        tx_id: format!("{byte:02x}").repeat(32),
        index: u32::from(byte),
        amount,
        script_public_key: vec![0x51],
        block_daa_score: 0,
        covenant_id: None,
    }
}

#[test]
fn payjoin_fee_split_and_required_fee_are_amount_exact() {
    assert_eq!(required_fee(1, 1, SignedInputShape::P2PK), Ok(348_335));
    assert_eq!(
        required_fee(1, 2, SignedInputShape::HIDDEN_KEY),
        Ok(348_335 + (1_300 + 2 * 35) * 115)
    );
    assert_eq!(
        split_fee(1_000_000, 1_000_000, 400_000),
        Ok((700_000, 900_000))
    );
    assert_eq!(
        split_fee(300_000, 200_000, 400_000).err().as_deref(),
        Some("Covenant balance too low")
    );
    assert_eq!(
        split_fee(1_000_000, 50_000, 400_000).err().as_deref(),
        Some("Mixing coins are too small to cover their fee share")
    );
    assert_eq!(
        required_fee(usize::MAX, 0, SignedInputShape::P2PK)
            .err()
            .as_deref(),
        Some("PayJoin mass overflow")
    );
}

#[test]
fn payjoin_outputs_preserve_zero_change_and_nonzero_change() {
    let wallet = WalletSide {
        inputs: Vec::new(),
        shape: SignedInputShape::P2PK,
        change: vec![0x53],
    };
    let amounts = |change| ClaimAmounts {
        total: 0,
        send: 7,
        change,
        fee: 0,
    };
    let one = build_outputs(&wallet, &[0x52], &amounts(0));
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].amount, 7);
    let two = build_outputs(&wallet, &[0x52], &amounts(1));
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].amount, 1);
}

fn coin_at(address: &str, byte: u8, amount: u64) -> UtxoEntry {
    UtxoEntry {
        script_public_key: address::address_to_script_pubkey(address).expect("hidden-key script"),
        ..utxo(byte, amount)
    }
}

struct HiddenKeyClaim {
    wallet: WalletData,
    wallet_json: String,
    redeem: Vec<u8>,
    covenant: String,
    covenant_amount: u64,
    destination: String,
}

impl HiddenKeyClaim {
    fn new() -> Self {
        let wallet = crate::wasm_api::test_support::hidden_key_wallet();
        let redeem = crate::contracts::covenant::script::build_payjoin_covenant_script(
            &[0x51; 32],
            &[0x52; 32],
            100,
            2,
            1,
        );
        Self {
            wallet_json: serde_json::to_string(&wallet).expect("wallet JSON"),
            covenant: crate::protocol::script::p2sh::script_to_address(&redeem, "kaspa")
                .expect("covenant address"),
            covenant_amount: 10_000_000,
            destination: address::encode_p2pk_address(&[0x53; 32], "kaspa"),
            wallet,
            redeem,
        }
    }

    fn claim(&self, mixing_address: &str, mixing: Vec<UtxoEntry>) -> Result<PayjoinClaim, String> {
        let redeem_hex = hex::encode(&self.redeem);
        build_claim(
            &ClaimRequest {
                covenant_address: &self.covenant,
                destination_address: &self.destination,
                redeem_script_hex: &redeem_hex,
                wallet_json: &self.wallet_json,
                mixing_address,
                requested_fee: 1,
            },
            ClaimCoins {
                covenant: vec![UtxoEntry {
                    script_public_key: address::address_to_script_pubkey(&self.covenant)
                        .expect("covenant script"),
                    ..utxo(1, self.covenant_amount)
                }],
                mixing,
            },
        )
    }
}

#[test]
fn a_hidden_key_payjoin_spends_the_whole_mixing_address_through_its_redeem_script() {
    let fixture = HiddenKeyClaim::new();
    let mixing_address = fixture.wallet.receive_addresses[0].clone();
    let coins = vec![
        coin_at(&mixing_address, 2, 3_000_000),
        coin_at(&mixing_address, 3, 2_000_000),
    ];
    let claim = fixture
        .claim(&mixing_address, coins)
        .expect("hidden-key claim");
    assert_eq!(claim.wallet_input_count, 2);
    assert_eq!(claim.input_count, 3);
    assert_eq!(
        claim.fee,
        required_fee(1, 2, SignedInputShape::HIDDEN_KEY).expect("fee")
    );

    let document = crate::wasm_api::test_support::decode_pskb_document(&claim.wire);
    let inputs = document[0]["inputs"].as_array().expect("inputs");
    assert_eq!(inputs.len(), 3);
    assert!(inputs[1..]
        .iter()
        .all(|input| !input["redeemScript"].is_null()));
    let outputs = document[0]["outputs"].as_array().expect("outputs");
    let fresh_change = address::address_to_script_pubkey(
        &fixture.wallet.change_addresses[fixture.wallet.next_change_index],
    )
    .expect("change script");
    assert_eq!(
        outputs[1]["scriptPublicKey"],
        serde_json::json!(format!("0000{}", hex::encode(fresh_change)))
    );
}

#[test]
fn a_payjoin_fee_pays_for_the_storage_mass_of_a_small_change() {
    let fixture = HiddenKeyClaim {
        covenant_amount: 10_000_000_000,
        ..HiddenKeyClaim::new()
    };
    let mixing_address = fixture.wallet.receive_addresses[0].clone();
    let coins = vec![
        coin_at(&mixing_address, 2, 50_000_000),
        coin_at(&mixing_address, 3, 30_000_000),
    ];
    let claim = fixture
        .claim(&mixing_address, coins)
        .expect("claim with a small change");

    let plurality = |at: &str| {
        let script = address::address_to_script_pubkey(at).expect("script");
        utxo_plurality(script.len(), false)
    };
    let change_address = &fixture.wallet.change_addresses[fixture.wallet.next_change_index];
    let storage = storage_mass_estimate(
        &[
            (fixture.covenant_amount, plurality(&fixture.covenant)),
            (50_000_000, plurality(&mixing_address)),
            (30_000_000, plurality(&mixing_address)),
        ],
        &[
            (claim.send, plurality(&fixture.destination)),
            (claim.change, plurality(change_address)),
        ],
    )
    .expect("storage mass");
    let compute_fee = required_fee(1, 2, SignedInputShape::HIDDEN_KEY).expect("fee");
    assert!(claim.fee > compute_fee, "storage mass must set this fee");
    assert_eq!(claim.fee, storage * FEE_PER_MASS);
    assert_eq!(claim.send + claim.change + claim.fee, claim.total);
}

#[test]
fn the_storage_mass_limit_admits_exactly_the_consensus_maximum() {
    assert_eq!(
        within_storage_mass_limit(MAX_STORAGE_MASS),
        Ok(MAX_STORAGE_MASS)
    );
    assert!(within_storage_mass_limit(MAX_STORAGE_MASS + 1).is_err());
}

#[test]
fn a_payjoin_refuses_a_change_too_small_to_spend() {
    let fixture = HiddenKeyClaim {
        covenant_amount: 10_000_000_000,
        ..HiddenKeyClaim::new()
    };
    let mixing_address = fixture.wallet.receive_addresses[0].clone();
    let dust = vec![coin_at(&mixing_address, 2, 200_000)];
    assert_eq!(
        fixture.claim(&mixing_address, dust).err().as_deref(),
        Some("PayJoin would leave an output too small to spend (storage mass)")
    );
}

fn standard_claim() -> HiddenKeyClaim {
    let wallet = crate::wasm_api::test_support::standard_wallet();
    HiddenKeyClaim {
        wallet_json: serde_json::to_string(&wallet).expect("wallet JSON"),
        wallet,
        covenant_amount: 10_000_000_000,
        ..HiddenKeyClaim::new()
    }
}

#[test]
fn a_dust_coin_at_the_mixing_address_gives_way_to_the_smallest_coin_that_can_pay() {
    let fixture = standard_claim();
    let mixing_address = fixture.wallet.receive_addresses[0].clone();
    let coins = vec![
        coin_at(&mixing_address, 4, 90_000_000),
        coin_at(&mixing_address, 2, 200_000),
        coin_at(&mixing_address, 3, 50_000_000),
    ];
    let claim = fixture
        .claim(&mixing_address, coins)
        .expect("a larger coin pays where the dust cannot");
    assert_eq!(claim.wallet_input_count, 1);
    assert_eq!(claim.total, fixture.covenant_amount + 50_000_000);
    assert_eq!(claim.send + claim.change + claim.fee, claim.total);

    let document = crate::wasm_api::test_support::decode_pskb_document(&claim.wire);
    let outputs = document[0]["outputs"].as_array().expect("outputs");
    let mixing_script = address::address_to_script_pubkey(&mixing_address).expect("script");
    assert_eq!(
        outputs[1]["scriptPublicKey"],
        serde_json::json!(format!("0000{}", hex::encode(mixing_script)))
    );
}

#[test]
fn a_standard_payjoin_with_only_dust_reports_why_its_largest_coin_cannot_pay() {
    let fixture = standard_claim();
    let mixing_address = fixture.wallet.receive_addresses[0].clone();
    let dust = vec![
        coin_at(&mixing_address, 2, 1_000),
        coin_at(&mixing_address, 3, 200_000),
    ];
    assert_eq!(
        fixture.claim(&mixing_address, dust).err().as_deref(),
        Some("PayJoin would leave an output too small to spend (storage mass)")
    );
    assert_eq!(
        fixture.claim(&mixing_address, Vec::new()).err().as_deref(),
        Some("No UTXOs at your address for mixing — PayJoin requires your own inputs")
    );
}

#[test]
fn a_hidden_key_payjoin_refuses_an_address_the_wallet_does_not_hold() {
    let fixture = HiddenKeyClaim::new();
    let stranger = crate::protocol::script::p2sh::script_to_address(&[0x51], "kaspa")
        .expect("stranger address");
    let coin = coin_at(&stranger, 2, 3_000_000);
    assert_eq!(
        fixture.claim(&stranger, vec![coin]).err().as_deref(),
        Some(
            format!(
                "UTXO {}:2 is not at an address of this wallet",
                "02".repeat(32)
            )
            .as_str()
        )
    );
    assert_eq!(
        fixture.claim(&stranger, Vec::new()).err().as_deref(),
        Some("No UTXOs at your address for mixing — PayJoin requires your own inputs")
    );
}

#[test]
fn a_payjoin_claim_refuses_what_it_cannot_unlock_or_pay() {
    let mixing_address = HiddenKeyClaim::new().wallet.receive_addresses[0].clone();
    let refusal = |fixture: HiddenKeyClaim| {
        fixture
            .claim(
                &mixing_address,
                vec![coin_at(&mixing_address, 2, 3_000_000)],
            )
            .err()
    };

    let bad_destination = HiddenKeyClaim {
        destination: "bad-address".to_string(),
        ..HiddenKeyClaim::new()
    };
    assert_eq!(
        refusal(bad_destination).as_deref(),
        Some("Unknown address prefix")
    );

    let mut exhausted = HiddenKeyClaim::new();
    exhausted.wallet.next_change_index = exhausted.wallet.change_addresses.len();
    exhausted.wallet_json = serde_json::to_string(&exhausted.wallet).expect("wallet JSON");
    assert_eq!(
        refusal(exhausted).as_deref(),
        Some("No more change addresses. Extend the wallet's addresses.")
    );

    let unreadable = HiddenKeyClaim {
        wallet_json: "{".to_string(),
        ..HiddenKeyClaim::new()
    };
    assert!(refusal(unreadable).is_some_and(|error| error.starts_with("Bad wallet JSON")));

    let opaque = HiddenKeyClaim {
        covenant: crate::protocol::script::p2sh::script_to_address(&[0x51], "kaspa")
            .expect("opaque address"),
        redeem: vec![0x51],
        ..HiddenKeyClaim::new()
    };
    assert_eq!(
        refusal(opaque).as_deref(),
        Some("Covenant script has no such key: PositionOutOfRange")
    );
}
