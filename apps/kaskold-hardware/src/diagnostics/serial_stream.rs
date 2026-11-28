//! Integrity-framed raw measurement records on the USB serial console.
//!
//! Diagnostic captures stream here so a host needs no removable media. Each
//! record is `KSTREAM BEGIN <label> <bytes>`, lowercase-hex data lines, then
//! `KSTREAM END <label> <sha256>`. The host keeps a record only when its byte
//! count and SHA-256 both match, so a dropped or corrupted line can never
//! become measurement data.

use core::fmt::Arguments;

use sha2::{Digest, Sha256};
use shared_signer::bytes::encode_lower_hex;

const BYTES_PER_LINE: usize = 512;

/// Stream one record; `label` names it identically on both framing lines.
pub(crate) fn emit(label: Arguments<'_>, bytes: &[u8]) {
    crate::log!("KSTREAM BEGIN {} {}", label, bytes.len());
    let mut digest = Sha256::new();
    for chunk in bytes.chunks(BYTES_PER_LINE) {
        digest.update(chunk);
        print_hex_line(chunk);
    }
    let mut text = [0u8; 64];
    crate::log!("KSTREAM END {} {}", label, hex(&digest.finalize(), &mut text));
}

fn print_hex_line(chunk: &[u8]) {
    let mut text = [0u8; 2 * BYTES_PER_LINE];
    crate::log!("{}", hex(chunk, &mut text));
}

fn hex<'text>(bytes: &[u8], text: &'text mut [u8]) -> &'text str {
    let used = encode_lower_hex(bytes, text).unwrap_or(0);
    core::str::from_utf8(&text[..used]).unwrap_or("")
}
