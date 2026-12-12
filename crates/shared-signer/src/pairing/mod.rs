//! KasKold privacy-pairing wire protocol shared by firmware and wallet SDKs.
//!
//! Requests are stateless and carry an address scheme, explicit
//! receive/change ranges and a wallet-generated nonce. Responses echo all of
//! them and include a stable, non-secret account fingerprint so a host cannot
//! accidentally combine address batches from different KasKold accounts.
//!
//! The scheme names the account the keys come from: standard P2PK addresses
//! at `m/44'/111111'/0'`, or hidden-key (KIP-22) addresses at
//! `m/22'/111111'/0'`. Both derive each key at `account/chain/index`.

use sha2::{Digest, Sha256};

use crate::address_scheme::AddressScheme;

pub const REQUEST_MAGIC: [u8; 4] = *b"KSPR";
pub const RESPONSE_MAGIC: [u8; 4] = *b"KSPB";
pub const VERSION: u8 = 3;
pub const NONCE_LEN: usize = 16;
pub const ACCOUNT_FINGERPRINT_LEN: usize = 16;
const RANGES_LEN: usize = 4 + 1 + 4 + 1;
const NONCE_START: usize = 4 + 1 + 1;
pub const REQUEST_LEN: usize = NONCE_START + NONCE_LEN + RANGES_LEN;
pub const RESPONSE_HEADER_LEN: usize = REQUEST_LEN + ACCOUNT_FINGERPRINT_LEN;
pub const PUBLIC_KEY_LEN: usize = 32;
pub const MAX_BATCH_PER_CHAIN: u8 = 50;
pub const SOFT_INDEX_LIMIT: u32 = 0x8000_0000;

const REQUEST_RANGES_START: usize = NONCE_START + NONCE_LEN;
const FINGERPRINT_START: usize = NONCE_START + NONCE_LEN;
const RESPONSE_RANGES_START: usize = FINGERPRINT_START + ACCOUNT_FINGERPRINT_LEN;
const ACCOUNT_FINGERPRINT_DOMAIN: &[u8] = b"KasSigner privacy account fingerprint v1\0";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairingError {
    InvalidLength,
    InvalidMagic,
    UnsupportedVersion,
    UnknownScheme,
    EmptyBatch,
    BatchTooLarge,
    RangeOutsideSoftDerivation,
    OutputTooSmall,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressBatchRequest {
    pub scheme: AddressScheme,
    pub nonce: [u8; NONCE_LEN],
    pub receive_start: u32,
    pub receive_count: u8,
    pub change_start: u32,
    pub change_count: u8,
}

impl AddressBatchRequest {
    /// A request for standard-address keys; see [`Self::with_scheme`].
    pub const fn new(
        nonce: [u8; NONCE_LEN],
        receive_start: u32,
        receive_count: u8,
        change_start: u32,
        change_count: u8,
    ) -> Self {
        Self {
            scheme: AddressScheme::Standard,
            nonce,
            receive_start,
            receive_count,
            change_start,
            change_count,
        }
    }

    #[must_use]
    pub const fn with_scheme(mut self, scheme: AddressScheme) -> Self {
        self.scheme = scheme;
        self
    }

    pub fn validate(self) -> Result<Self, PairingError> {
        if self.receive_count == 0 && self.change_count == 0 {
            return Err(PairingError::EmptyBatch);
        }
        if self.receive_count > MAX_BATCH_PER_CHAIN || self.change_count > MAX_BATCH_PER_CHAIN {
            return Err(PairingError::BatchTooLarge);
        }
        validate_range(self.receive_start, self.receive_count)?;
        validate_range(self.change_start, self.change_count)?;
        Ok(self)
    }

    #[must_use]
    pub const fn key_count(self) -> usize {
        self.receive_count as usize + self.change_count as usize
    }

    #[must_use]
    pub const fn response_len(self) -> usize {
        RESPONSE_HEADER_LEN + self.key_count() * PUBLIC_KEY_LEN
    }
}

fn validate_range(start: u32, count: u8) -> Result<(), PairingError> {
    if count == 0 {
        return Ok(());
    }
    let end = start
        .checked_add(u32::from(count))
        .ok_or(PairingError::RangeOutsideSoftDerivation)?;
    if end > SOFT_INDEX_LIMIT {
        return Err(PairingError::RangeOutsideSoftDerivation);
    }
    Ok(())
}

/// Magic, version, scheme and nonce: the prefix requests and responses share.
fn write_prefix(magic: [u8; 4], request: AddressBatchRequest, output: &mut [u8]) {
    output[..4].copy_from_slice(&magic);
    output[4] = VERSION;
    output[5] = request.scheme.code();
    output[NONCE_START..NONCE_START + NONCE_LEN].copy_from_slice(&request.nonce);
}

fn write_ranges(request: AddressBatchRequest, output: &mut [u8]) {
    output[..4].copy_from_slice(&request.receive_start.to_le_bytes());
    output[4] = request.receive_count;
    output[5..9].copy_from_slice(&request.change_start.to_le_bytes());
    output[9] = request.change_count;
}

/// The scheme and nonce, after checking `magic` and the version.
fn read_prefix(
    magic: [u8; 4],
    input: &[u8],
) -> Result<(AddressScheme, [u8; NONCE_LEN]), PairingError> {
    if input[..4] != magic {
        return Err(PairingError::InvalidMagic);
    }
    if input[4] != VERSION {
        return Err(PairingError::UnsupportedVersion);
    }
    let scheme = AddressScheme::from_code(input[5]).ok_or(PairingError::UnknownScheme)?;
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(&input[NONCE_START..NONCE_START + NONCE_LEN]);
    Ok((scheme, nonce))
}

fn read_request(
    scheme: AddressScheme,
    nonce: [u8; NONCE_LEN],
    ranges: &[u8; RANGES_LEN],
) -> Result<AddressBatchRequest, PairingError> {
    let word = |at: usize| {
        u32::from_le_bytes([ranges[at], ranges[at + 1], ranges[at + 2], ranges[at + 3]])
    };
    AddressBatchRequest::new(nonce, word(0), ranges[4], word(5), ranges[9])
        .with_scheme(scheme)
        .validate()
}

fn ranges_at(input: &[u8], start: usize) -> Result<&[u8; RANGES_LEN], PairingError> {
    input
        .get(start..start + RANGES_LEN)
        .and_then(|ranges| ranges.try_into().ok())
        .ok_or(PairingError::InvalidLength)
}

pub fn encode_request(
    request: AddressBatchRequest,
    output: &mut [u8],
) -> Result<usize, PairingError> {
    let request = request.validate()?;
    if output.len() < REQUEST_LEN {
        return Err(PairingError::OutputTooSmall);
    }
    write_prefix(REQUEST_MAGIC, request, output);
    write_ranges(request, &mut output[REQUEST_RANGES_START..REQUEST_LEN]);
    Ok(REQUEST_LEN)
}

pub fn parse_request(input: &[u8]) -> Result<AddressBatchRequest, PairingError> {
    if input.len() != REQUEST_LEN {
        return Err(PairingError::InvalidLength);
    }
    let (scheme, nonce) = read_prefix(REQUEST_MAGIC, input)?;
    read_request(scheme, nonce, ranges_at(input, REQUEST_RANGES_START)?)
}

pub fn account_fingerprint(
    compressed_account_pubkey: &[u8; 33],
    chain_code: &[u8; 32],
) -> [u8; ACCOUNT_FINGERPRINT_LEN] {
    let mut hasher = Sha256::new();
    hasher.update(ACCOUNT_FINGERPRINT_DOMAIN);
    hasher.update(compressed_account_pubkey);
    hasher.update(chain_code);
    let digest = hasher.finalize();
    let mut fingerprint = [0u8; ACCOUNT_FINGERPRINT_LEN];
    fingerprint.copy_from_slice(&digest[..ACCOUNT_FINGERPRINT_LEN]);
    fingerprint
}

pub fn encode_response_header(
    request: AddressBatchRequest,
    account_fingerprint: [u8; ACCOUNT_FINGERPRINT_LEN],
    output: &mut [u8],
) -> Result<usize, PairingError> {
    let request = request.validate()?;
    if output.len() < request.response_len() {
        return Err(PairingError::OutputTooSmall);
    }
    write_prefix(RESPONSE_MAGIC, request, output);
    output[FINGERPRINT_START..RESPONSE_RANGES_START].copy_from_slice(&account_fingerprint);
    write_ranges(
        request,
        &mut output[RESPONSE_RANGES_START..RESPONSE_HEADER_LEN],
    );
    Ok(RESPONSE_HEADER_LEN)
}

pub struct AddressBatchResponse<'a> {
    request: AddressBatchRequest,
    account_fingerprint: [u8; ACCOUNT_FINGERPRINT_LEN],
    keys: &'a [u8],
}

impl<'a> AddressBatchResponse<'a> {
    #[must_use]
    pub const fn request(&self) -> AddressBatchRequest {
        self.request
    }

    #[must_use]
    pub const fn account_fingerprint(&self) -> [u8; ACCOUNT_FINGERPRINT_LEN] {
        self.account_fingerprint
    }

    #[must_use]
    pub fn receive_key(&self, offset: usize) -> Option<&'a [u8; PUBLIC_KEY_LEN]> {
        if offset >= self.request.receive_count as usize {
            return None;
        }
        key_at(self.keys, offset)
    }

    #[must_use]
    pub fn change_key(&self, offset: usize) -> Option<&'a [u8; PUBLIC_KEY_LEN]> {
        if offset >= self.request.change_count as usize {
            return None;
        }
        key_at(self.keys, self.request.receive_count as usize + offset)
    }
}

fn key_at(keys: &[u8], index: usize) -> Option<&[u8; PUBLIC_KEY_LEN]> {
    let start = index.checked_mul(PUBLIC_KEY_LEN)?;
    keys.get(start..start + PUBLIC_KEY_LEN)?.try_into().ok()
}

pub fn parse_response(input: &[u8]) -> Result<AddressBatchResponse<'_>, PairingError> {
    if input.len() < RESPONSE_HEADER_LEN {
        return Err(PairingError::InvalidLength);
    }
    let (scheme, nonce) = read_prefix(RESPONSE_MAGIC, input)?;
    let mut account_fingerprint = [0u8; ACCOUNT_FINGERPRINT_LEN];
    account_fingerprint.copy_from_slice(&input[FINGERPRINT_START..RESPONSE_RANGES_START]);
    let request = read_request(scheme, nonce, ranges_at(input, RESPONSE_RANGES_START)?)?;
    if input.len() != request.response_len() {
        return Err(PairingError::InvalidLength);
    }
    Ok(AddressBatchResponse {
        request,
        account_fingerprint,
        keys: &input[RESPONSE_HEADER_LEN..],
    })
}
