// KasKold — Air-gapped offline signing device for Kaspa
// Copyright (C) 2025-2026 KasSigner Project (kassigner@proton.me)
// License: GPL-3.0

//! The address the active wallet receives at for one of its keys.

use offline_signer::address::{encode_address_for_network, AddressType, MAX_ADDR_LEN};
use offline_signer::derivation::kip22::redeem_script_hash;

use super::seed_manager::SeedManager;

/// Encode the active wallet's address for `public_key`: a hidden-key wallet
/// receives at the KIP-22 P2SH address over it, any other at its P2PK
/// address. Returns the encoded length.
pub fn encode(seeds: &SeedManager, public_key: &[u8; 32], output: &mut [u8; MAX_ADDR_LEN]) -> usize {
    let (payload, kind) = if seeds.active_address_scheme().is_hidden_key() {
        (redeem_script_hash(public_key), AddressType::P2sh)
    } else {
        (*public_key, AddressType::P2pk)
    };
    encode_address_for_network(&payload, kind, seeds.network().kaspa_network(), output)
}
