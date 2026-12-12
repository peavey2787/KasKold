//! The one-byte header of a saved wallet slot: source in the low three bits,
//! the hidden-key address flag in bit 3, and network and protection combined
//! into a tag in the high nibble.

const SOURCE_MASK: u8 = 0x07;
const HIDDEN_KEY_BIT: u8 = 0x08;
const TAG_SHIFT: u8 = 4;
const NETWORK_COUNT: u8 = 3;
const SOURCE_EMPTY: u8 = 0;
const SOURCE_MAX: u8 = 4;
/// The recovery-phrase sources (12 and 24 words): the only ones a hidden-key
/// (KIP-22) account can be derived from.
const RECOVERY_PHRASE_SOURCES: core::ops::RangeInclusive<u8> = 1..=2;
const PROTECTION_MIN: u8 = 1;
const PROTECTION_MAX: u8 = 3;

/// Numeric codes for a slot's source, network and protection, and whether it
/// receives at hidden-key addresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotHeader {
    pub source: u8,
    pub network: u8,
    pub protection: u8,
    pub hidden_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotHeaderError {
    Source,
    Canonical,
}

/// An empty slot always encodes as zero, whatever else it carried, and only
/// a recovery-phrase slot keeps its hidden-key flag.
pub const fn encode(header: SlotHeader) -> u8 {
    if header.source == SOURCE_EMPTY {
        return 0;
    }
    let tag = header.network + NETWORK_COUNT * header.protection;
    header.source | hidden_key_bits(header.source, header.hidden_key) | (tag << TAG_SHIFT)
}

const fn hidden_key_bits(source: u8, hidden_key: bool) -> u8 {
    if hidden_key && is_recovery_phrase(source) {
        HIDDEN_KEY_BIT
    } else {
        0
    }
}

const fn is_recovery_phrase(source: u8) -> bool {
    source >= *RECOVERY_PHRASE_SOURCES.start() && source <= *RECOVERY_PHRASE_SOURCES.end()
}

/// Decode a header, rejecting any byte `encode` cannot produce.
pub const fn decode(value: u8) -> Result<SlotHeader, SlotHeaderError> {
    let source = value & SOURCE_MASK;
    if source > SOURCE_MAX {
        return Err(SlotHeaderError::Source);
    }
    if source == SOURCE_EMPTY {
        return decode_empty(value);
    }
    let hidden_key = value & HIDDEN_KEY_BIT != 0;
    if hidden_key && !is_recovery_phrase(source) {
        return Err(SlotHeaderError::Canonical);
    }
    let tag = value >> TAG_SHIFT;
    let protection = tag / NETWORK_COUNT;
    if protection < PROTECTION_MIN || protection > PROTECTION_MAX {
        return Err(SlotHeaderError::Canonical);
    }
    Ok(SlotHeader {
        source,
        network: tag % NETWORK_COUNT,
        protection,
        hidden_key,
    })
}

const fn decode_empty(value: u8) -> Result<SlotHeader, SlotHeaderError> {
    if value != 0 {
        return Err(SlotHeaderError::Canonical);
    }
    Ok(SlotHeader {
        source: SOURCE_EMPTY,
        network: 0,
        protection: PROTECTION_MIN,
        hidden_key: false,
    })
}
