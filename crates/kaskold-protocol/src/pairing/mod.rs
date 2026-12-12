use serde::{Deserialize, Serialize};

use crate::{
    account::{
        derive_public_batch, format_address, wire_scheme, AddressBranch, AddressFormat,
        DerivedAddress, HiddenKeyBatch,
    },
    error::{ProtocolError, ProtocolResult},
    qr::{encode_frames, QrFrame},
    Network,
};

#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingRequest {
    /// The kind of address the keys are for: standard P2PK or hidden-key
    /// (KIP-22) P2SH. The signer answers only for its own wallet's format.
    pub address_format: AddressFormat,
    pub nonce_hex: String,
    pub receive_start: u32,
    pub receive_count: u8,
    pub change_start: u32,
    pub change_count: u8,
    pub payload: Vec<u8>,
    pub qr_frames: Vec<QrFrame>,
}

impl PairingRequest {
    pub fn wire_request(&self) -> ProtocolResult<shared_signer::pairing::AddressBatchRequest> {
        let nonce = decode_nonce(&self.nonce_hex)?;
        shared_signer::pairing::AddressBatchRequest::new(
            nonce,
            self.receive_start,
            self.receive_count,
            self.change_start,
            self.change_count,
        )
        .with_scheme(wire_scheme(self.address_format))
        .validate()
        .map_err(pairing_error)
    }
}

#[non_exhaustive]
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyAddressBatch {
    pub network: Network,
    pub address_format: AddressFormat,
    pub account_fingerprint: String,
    pub receive_addresses: Vec<DerivedAddress>,
    pub change_addresses: Vec<DerivedAddress>,
}

impl PrivacyAddressBatch {
    /// The batch as Kaspa Portal imports it into a hidden-key wallet; see
    /// [`hidden_key_batch`].
    pub fn hidden_key_batch(&self) -> ProtocolResult<HiddenKeyBatch> {
        hidden_key_batch(&PairedAddresses {
            network: self.network,
            address_format: self.address_format,
            account_fingerprint: &self.account_fingerprint,
            receive_addresses: &self.receive_addresses,
            change_addresses: &self.change_addresses,
        })
    }
}

/// A pairing answer's addresses, as any holder of one (this crate's batch or
/// the SDK's paired account) presents them for import.
#[derive(Clone, Copy, Debug)]
pub struct PairedAddresses<'a> {
    pub network: Network,
    pub address_format: AddressFormat,
    pub account_fingerprint: &'a str,
    pub receive_addresses: &'a [DerivedAddress],
    pub change_addresses: &'a [DerivedAddress],
}

/// The batch Kaspa Portal imports as a watch-only hidden-key wallet. Each
/// address is checked against its key, since the batch may have passed
/// through a host that could alter it.
pub fn hidden_key_batch(paired: &PairedAddresses<'_>) -> ProtocolResult<HiddenKeyBatch> {
    if paired.address_format != AddressFormat::HiddenKey {
        return Err(ProtocolError::pairing_mismatch(
            "only a hidden-key pairing batch makes a hidden-key wallet",
        ));
    }
    let prefix = paired.network.address_prefix();
    let (receive_start, receive_keys) = chain_keys(paired.receive_addresses, prefix)?;
    let (change_start, change_keys) = chain_keys(paired.change_addresses, prefix)?;
    Ok(HiddenKeyBatch {
        account_id: paired.account_fingerprint.to_owned(),
        receive_start,
        receive_keys,
        change_start,
        change_keys,
    })
}

/// One chain's first index and its keys, which must run on without a gap and
/// each give its address.
fn chain_keys(addresses: &[DerivedAddress], prefix: &str) -> ProtocolResult<(u32, Vec<String>)> {
    let start = addresses.first().map_or(0, |address| address.index);
    let mut keys = Vec::with_capacity(addresses.len());
    // `None` once the chain has reached `u32::MAX`: no index may follow it.
    let mut expected = Some(start);
    for address in addresses {
        let key = decode_key(&address.public_key)?;
        if expected != Some(address.index)
            || format_address(&key, AddressFormat::HiddenKey, prefix) != address.address
        {
            return Err(ProtocolError::pairing_mismatch(
                "privacy pairing batch address does not match its key and index",
            ));
        }
        expected = address.index.checked_add(1);
        keys.push(address.public_key.clone());
    }
    Ok((start, keys))
}

fn decode_key(value: &str) -> ProtocolResult<[u8; shared_signer::pairing::PUBLIC_KEY_LEN]> {
    hex::decode(value)
        .ok()
        .and_then(|bytes| bytes.as_slice().try_into().ok())
        .ok_or_else(|| ProtocolError::malformed("privacy pairing key must be 32-byte hex"))
}

pub fn create_request(
    nonce: [u8; shared_signer::pairing::NONCE_LEN],
    address_format: AddressFormat,
    receive_start: u32,
    receive_count: u8,
    change_start: u32,
    change_count: u8,
) -> ProtocolResult<PairingRequest> {
    let wire_request = shared_signer::pairing::AddressBatchRequest::new(
        nonce,
        receive_start,
        receive_count,
        change_start,
        change_count,
    )
    .with_scheme(wire_scheme(address_format))
    .validate()
    .map_err(pairing_error)?;
    let mut payload = vec![0u8; shared_signer::pairing::REQUEST_LEN];
    shared_signer::pairing::encode_request(wire_request, &mut payload).map_err(pairing_error)?;
    let qr_frames = encode_frames(&payload)?;
    Ok(PairingRequest {
        address_format,
        nonce_hex: hex::encode(nonce),
        receive_start,
        receive_count,
        change_start,
        change_count,
        payload,
        qr_frames,
    })
}

pub fn accept_response(
    request: &PairingRequest,
    response: &[u8],
    network: Network,
    expected_account_fingerprint: Option<&str>,
) -> ProtocolResult<PrivacyAddressBatch> {
    let expected_request = request.wire_request()?;
    let parsed = shared_signer::pairing::parse_response(response).map_err(pairing_error)?;
    if parsed.request() != expected_request {
        return Err(ProtocolError::pairing_mismatch(
            "privacy pairing response does not match the original request nonce/ranges",
        ));
    }
    let fingerprint = hex::encode(parsed.account_fingerprint());
    if let Some(expected) = expected_account_fingerprint {
        if !fingerprint.eq_ignore_ascii_case(expected) {
            return Err(ProtocolError::pairing_mismatch(
                "privacy pairing response belongs to a different KasKold account",
            ));
        }
    }
    let receive_addresses = derive_response_addresses(
        expected_request.receive_start,
        expected_request.receive_count,
        AddressBranch::Receive,
        |offset| parsed.receive_key(offset),
        request.address_format,
        network,
    )?;
    let change_addresses = derive_response_addresses(
        expected_request.change_start,
        expected_request.change_count,
        AddressBranch::Change,
        |offset| parsed.change_key(offset),
        request.address_format,
        network,
    )?;
    Ok(PrivacyAddressBatch {
        network,
        address_format: request.address_format,
        account_fingerprint: fingerprint,
        receive_addresses,
        change_addresses,
    })
}

fn derive_response_addresses<'a>(
    start: u32,
    count: u8,
    branch: AddressBranch,
    key_at: impl Fn(usize) -> Option<&'a [u8; shared_signer::pairing::PUBLIC_KEY_LEN]>,
    format: AddressFormat,
    network: Network,
) -> ProtocolResult<Vec<DerivedAddress>> {
    let mut keys = Vec::with_capacity(usize::from(count));
    for offset in 0..usize::from(count) {
        let key = key_at(offset).ok_or_else(|| {
            ProtocolError::pairing_mismatch("privacy pairing response key count mismatch")
        })?;
        let index = start
            .checked_add(
                u32::try_from(offset)
                    .map_err(|_| ProtocolError::derivation("pairing address offset exceeds u32"))?,
            )
            .ok_or_else(|| ProtocolError::derivation("pairing address index overflow"))?;
        keys.push((*key, branch, index));
    }
    Ok(derive_public_batch(keys, format, network))
}

fn decode_nonce(value: &str) -> ProtocolResult<[u8; shared_signer::pairing::NONCE_LEN]> {
    let bytes = hex::decode(value).map_err(|error| {
        ProtocolError::malformed(format!("invalid privacy pairing nonce: {error}"))
    })?;
    bytes.as_slice().try_into().map_err(|_| {
        ProtocolError::malformed(format!(
            "privacy pairing nonce must be {} bytes",
            shared_signer::pairing::NONCE_LEN
        ))
    })
}

fn pairing_error(error: shared_signer::pairing::PairingError) -> ProtocolError {
    ProtocolError::pairing_mismatch(format!("KasKold pairing error: {error:?}"))
}
