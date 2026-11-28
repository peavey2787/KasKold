//! Exact KAS amounts for the signing review screens.

use core::fmt;
use shared_signer::limits::SOMPI_PER_KAS;

/// A sompi value shown as `whole.ffffffff KAS`, with all eight decimals, so a
/// reviewer sees every sompi a transaction moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExactKas(pub u64);

impl fmt::Display for ExactKas {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}.{:08} KAS",
            self.0 / SOMPI_PER_KAS,
            self.0 % SOMPI_PER_KAS
        )
    }
}
