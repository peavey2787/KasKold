//! Pure transaction-review totals derived from the signed transaction and
//! signer-verified output ownership.

use crate::runtime::data::OutputOwnership;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReviewTotals {
    pub input_total: u64,
    pub output_total: u64,
    pub external_total: u64,
    pub change_total: u64,
    pub own_receive_total: u64,
    pub fee: u64,
}

pub fn totals(
    tx: &offline_signer::transaction::model::Transaction,
    ownership: &[OutputOwnership; offline_signer::transaction::model::MAX_OUTPUTS],
) -> Result<ReviewTotals, offline_signer::transaction::kspt::PsktError> {
    let amounts = offline_signer::transaction::kspt::transaction_amounts(tx)?;
    let mut external_total = 0u64;
    let mut change_total = 0u64;
    let mut own_receive_total = 0u64;
    for (index, output) in tx.outputs().iter().enumerate() {
        let target = match ownership[index] {
            OutputOwnership::External => &mut external_total,
            OutputOwnership::Change => &mut change_total,
            OutputOwnership::Receive => &mut own_receive_total,
        };
        *target = (*target)
            .checked_add(output.value)
            .ok_or(offline_signer::transaction::kspt::PsktError::OutputAmountOverflow)?;
    }
    Ok(ReviewTotals {
        input_total: amounts.input_total,
        output_total: amounts.output_total,
        external_total,
        change_total,
        own_receive_total,
        fee: amounts.fee,
    })
}

/// Verify watcher-provided output derivation hints against the active wallet.
/// Hints are never trusted as labels: any hinted wallet-owned output must
/// derive to the exact wallet script (P2PK, or the KIP-22 P2SH script of a
/// hidden-key wallet) or the transaction is rejected. Silently downgrading a
/// failed change hint to `External` can misrepresent change as money being
/// sent, so hinted ownership is fail-closed.
#[cfg(feature = "workflow-test-auto")]
#[inline(never)]
pub fn verify_transaction_output_ownership(ad: &mut crate::runtime::data::AppData) -> Result<(), &'static str> {
    let mut no_checkpoint = || {};
    verify_transaction_output_ownership_with_checkpoint(ad, &mut no_checkpoint)
}

#[inline(never)]
pub fn verify_transaction_output_ownership_with_checkpoint(
    ad: &mut crate::runtime::data::AppData,
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<(), &'static str> {
    let mut ownership = [OutputOwnership::External; offline_signer::transaction::model::MAX_OUTPUTS];
    verify_hinted_output_ownership(ad, &mut ownership, checkpoint)?;
    verify_multisig_output_ownership(&ad.signing.transaction.active, &ad.signing.multisig.store, &mut ownership)?;
    verify_unhinted_hidden_key_ownership(ad, &mut ownership, checkpoint)?;
    ad.signing.transaction.output_ownership = ownership;
    Ok(())
}

/// The active wallet's address account and the script form its keys take.
struct WalletScripts {
    account: offline_signer::derivation::bip32::ExtendedPrivKey,
    hidden_key: bool,
}

impl WalletScripts {
    fn derive(
        ad: &crate::runtime::data::AppData,
        checkpoint: &mut (impl FnMut() + ?Sized),
    ) -> Result<Self, &'static str> {
        let slot = ad.wallet.seeds.seed_mgr.active_slot().ok_or("No active wallet for output verification")?;
        let account = super::derivation::derive_slot_address_account_with_checkpoint(slot, checkpoint)
            .map_err(|_| "Active wallet cannot verify transaction outputs")?;
        checkpoint();
        Ok(Self { account, hidden_key: slot.address_scheme.is_hidden_key() })
    }

    /// Whether `script` is this wallet's script at `branch`/`index`.
    fn owns_at(&self, script: &[u8], branch: u8, index: u32) -> bool {
        let child = match branch {
            0 => offline_signer::derivation::bip32::derive_address_key(&self.account, index),
            1 => offline_signer::derivation::bip32::derive_change_key(&self.account, index),
            _ => return false,
        };
        child.and_then(|key| key.public_key_x_only()).is_ok_and(|xonly| self.script_matches(script, &xonly))
    }

    fn script_matches(&self, script: &[u8], xonly: &[u8; 32]) -> bool {
        if self.hidden_key {
            offline_signer::address::p2sh_hash(script)
                == Some(offline_signer::derivation::kip22::redeem_script_hash(xonly))
        } else {
            offline_signer::address::p2pk_xonly(script) == Some(*xonly)
        }
    }

    /// A watcher can have stale derivation-index metadata while still
    /// constructing a script that belongs to this exact active wallet. Recover
    /// only by proving the script is ours in the small discovery range, the
    /// hinted branch first; a correct high index still succeeds through the
    /// exact hint, while an untrusted stale hint cannot start a long scan.
    fn find_owned(
        &self,
        script: &[u8],
        preferred_branch: u8,
        checkpoint: &mut (impl FnMut() + ?Sized),
    ) -> Option<(u16, u8)> {
        let branches = if preferred_branch == 1 { [1u8, 0u8] } else { [0u8, 1u8] };
        for branch in branches {
            for index in 0..offline_signer::derivation::bip32::ADDR_SCAN_DEPTH {
                checkpoint();
                if self.owns_at(script, branch, u32::from(index)) {
                    return Some((index, branch));
                }
            }
        }
        None
    }
}

fn branch_ownership(branch: u8) -> OutputOwnership {
    if branch == 1 {
        OutputOwnership::Change
    } else {
        OutputOwnership::Receive
    }
}

fn verify_hinted_output_ownership(
    ad: &crate::runtime::data::AppData,
    ownership: &mut [OutputOwnership; offline_signer::transaction::model::MAX_OUTPUTS],
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<(), &'static str> {
    let outputs = ad.signing.transaction.active.outputs();
    if outputs.iter().all(|output| output.derivation_hint.is_none()) {
        return Ok(());
    }
    let wallet = WalletScripts::derive(ad, checkpoint)?;
    for (index, output) in outputs.iter().enumerate() {
        if let Some(hint) = output.derivation_hint {
            ownership[index] = hinted_output_ownership(&wallet, index, output, hint, checkpoint)?;
        }
    }
    Ok(())
}

fn hinted_output_ownership(
    wallet: &WalletScripts,
    output_index: usize,
    output: &offline_signer::transaction::model::TransactionOutput,
    hint: offline_signer::transaction::model::Derivation,
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<OutputOwnership, &'static str> {
    if hint.branch > 1 {
        return Err("Invalid wallet output derivation hint");
    }
    checkpoint();
    let script = output.script_public_key.script_bytes();
    let matches = wallet.owns_at(script, hint.branch, hint.index);
    crate::log!(
        "   TX ownership hint output={} branch={} index={} match={}",
        output_index,
        hint.branch,
        hint.index,
        matches,
    );
    if matches {
        return Ok(branch_ownership(hint.branch));
    }
    let (actual_index, actual_branch) = wallet
        .find_owned(script, hint.branch, checkpoint)
        .ok_or("Transaction output does not belong to active wallet")?;
    crate::log!(
        "   TX ownership hint corrected output={} hinted={}/{} actual={}/{}",
        output_index,
        hint.branch,
        hint.index,
        actual_branch,
        actual_index,
    );
    Ok(branch_ownership(actual_branch))
}

/// A hidden-key wallet's P2SH outputs carry no key to compare, so an unhinted
/// one is proved by deriving the wallet's own scripts. Without this, change
/// would read as a payment. The account is derived only when a script hash is
/// still unexplained.
fn verify_unhinted_hidden_key_ownership(
    ad: &crate::runtime::data::AppData,
    ownership: &mut [OutputOwnership; offline_signer::transaction::model::MAX_OUTPUTS],
    checkpoint: &mut (impl FnMut() + ?Sized),
) -> Result<(), &'static str> {
    use offline_signer::{address::p2sh_hash, derivation::kip22};
    let hidden_key = ad.wallet.seeds.seed_mgr.active_address_scheme().is_hidden_key();
    let outputs = ad.signing.transaction.active.outputs();
    let unexplained = |index: usize| {
        ownership[index] == OutputOwnership::External
            && p2sh_hash(outputs[index].script_public_key.script_bytes()).is_some()
    };
    if !hidden_key || !(0..outputs.len()).any(unexplained) {
        return Ok(());
    }
    let wallet = WalletScripts::derive(ad, checkpoint)?;
    for (index, output) in outputs.iter().enumerate() {
        if ownership[index] != OutputOwnership::External {
            continue;
        }
        if let Some((chain, _)) =
            kip22::find_owned_script(&wallet.account, output.script_public_key.script_bytes(), checkpoint)
        {
            ownership[index] = branch_ownership(u8::from(chain == kip22::Chain::Change));
        }
    }
    Ok(())
}

fn verify_multisig_output_ownership(
    tx: &offline_signer::transaction::model::Transaction,
    store: &offline_signer::transaction::model::MultisigStore,
    ownership: &mut [OutputOwnership; offline_signer::transaction::model::MAX_OUTPUTS],
) -> Result<(), &'static str> {
    if offline_signer::transaction::model::find_forged_change(tx, store).is_some() {
        return Err("Invalid multisig output derivation hint");
    }
    for (index, slot) in ownership.iter_mut().enumerate().take(tx.num_outputs) {
        let Some(chain) = offline_signer::transaction::model::trusted_multisig_output_chain(tx, store, index) else {
            continue;
        };
        *slot = if chain == 1 { OutputOwnership::Change } else { OutputOwnership::Receive };
        crate::log!("   TX trusted multisig ownership output={} chain={}", index, chain,);
    }
    Ok(())
}
