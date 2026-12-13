//! PayJoin claims: the beneficiary spends the covenant together with coins of
//! its own wallet, so the transaction mixes distinct script owners.

use super::{
    execution::{execution_for, SpendPath},
    redeem::{decode_redeem_script, require_redeem_for_address},
};
use crate::{
    account::{address, bip32::WalletData, utxo::UtxoEntry},
    network::queries::utxos::fetch_for_address,
    serialization::input::parse_json,
    transaction_builder::pskb::{
        encode_wire, CovenantExecution, CovenantInputPolicy, PskbGlobalPlan, PskbInputPlan,
        PskbOutputPlan, PskbPlan,
    },
};
use kaspa_portal::{
    transaction::{
        builder::{
            model::PlannedInput,
            planning::{
                amounts::{storage_mass_estimate, utxo_plurality},
                wallet_coins::{wallet_input_shape, wallet_inputs, with_address_siblings},
            },
        },
        mass::{SignedInputShape, MAX_STORAGE_MASS},
    },
    wallet::account::AddressFormat,
};

const MAX_COVENANT_INPUTS: usize = 4;

/// What the beneficiary asks for: the covenant to claim, where to pay it,
/// and the wallet address whose coins join the claim.
pub(crate) struct ClaimRequest<'a> {
    pub(crate) covenant_address: &'a str,
    pub(crate) destination_address: &'a str,
    pub(crate) redeem_script_hex: &'a str,
    pub(crate) wallet_json: &'a str,
    pub(crate) mixing_address: &'a str,
    pub(crate) requested_fee: u64,
}

/// The coins a claim spends: covenant coins and the wallet's mixing coins.
pub(crate) struct ClaimCoins {
    pub(crate) covenant: Vec<UtxoEntry>,
    pub(crate) mixing: Vec<UtxoEntry>,
}

pub(crate) struct PayjoinClaim {
    pub(crate) wire: String,
    pub(crate) input_count: usize,
    pub(crate) covenant_input_count: usize,
    pub(crate) wallet_input_count: usize,
    pub(crate) total: u64,
    pub(crate) send: u64,
    pub(crate) change: u64,
    pub(crate) fee: u64,
}

pub(crate) async fn create(
    request: &ClaimRequest<'_>,
    websocket_url: &str,
) -> Result<PayjoinClaim, String> {
    let covenant = fetch_covenant_utxos(websocket_url, request.covenant_address).await?;
    let mixing = fetch_for_address(websocket_url, request.mixing_address).await?;
    build_claim(request, ClaimCoins { covenant, mixing })
}

pub(crate) fn build_claim(
    request: &ClaimRequest<'_>,
    coins: ClaimCoins,
) -> Result<PayjoinClaim, String> {
    let plan = ClaimPlan::new(request, coins)?;
    let inputs = build_inputs(&plan.covenant, &plan.wallet.inputs);
    let input_count = inputs.len();
    let wire = encode_wire(&PskbPlan {
        global: PskbGlobalPlan::standard(),
        inputs,
        outputs: build_outputs(&plan.wallet, &plan.destination, &plan.amounts),
    })?;
    Ok(PayjoinClaim {
        wire,
        input_count,
        covenant_input_count: plan.covenant.coins.len(),
        wallet_input_count: plan.wallet.inputs.len(),
        total: plan.amounts.total,
        send: plan.amounts.send,
        change: plan.amounts.change,
        fee: plan.amounts.fee,
    })
}

pub(crate) async fn fetch_covenant_utxos(
    websocket_url: &str,
    address: &str,
) -> Result<Vec<UtxoEntry>, String> {
    let mut utxos = fetch_for_address(websocket_url, address).await?;
    if utxos.is_empty() {
        return Err("No UTXOs at covenant address".to_string());
    }
    crate::transaction_builder::selection::sort_largest_first(&mut utxos);
    utxos.truncate(MAX_COVENANT_INPUTS);
    Ok(utxos)
}

/// A verified claim: both sides, where the claim pays, and how much.
struct ClaimPlan {
    covenant: CovenantSide,
    wallet: WalletSide,
    destination: Vec<u8>,
    amounts: ClaimAmounts,
}

impl ClaimPlan {
    fn new(request: &ClaimRequest<'_>, coins: ClaimCoins) -> Result<Self, String> {
        let covenant = CovenantSide::new(request, coins.covenant)?;
        let (wallet, change) = wallet_and_change(request)?;
        let destination = address::address_to_script_pubkey(request.destination_address)?;
        let target = ClaimTarget {
            destination: &destination,
            change: &change,
            requested_fee: request.requested_fee,
        };
        let (wallet, amounts) = cheapest_mixing(&covenant, &wallet, coins.mixing, &target)?;
        Ok(Self {
            covenant,
            wallet,
            destination,
            amounts,
        })
    }
}

/// Where a claim pays and returns change, and the fee its caller asked for.
struct ClaimTarget<'a> {
    destination: &'a [u8],
    change: &'a [u8],
    requested_fee: u64,
}

/// The watched wallet and the script its change returns to.
fn wallet_and_change(request: &ClaimRequest<'_>) -> Result<(WalletData, Vec<u8>), String> {
    let wallet: WalletData = parse_json(request.wallet_json, "Bad wallet JSON")?;
    let change =
        address::address_to_script_pubkey(change_address(&wallet, request.mixing_address)?)?;
    Ok((wallet, change))
}

/// The wallet coins that join the claim: the smallest coin at the mixing
/// address able to pay its share of the fee and leave a spendable change, so
/// a dust coin there cannot block a claim a larger coin can pay for. When no
/// coin can, the refusal is the largest coin's.
fn cheapest_mixing(
    covenant: &CovenantSide,
    wallet: &WalletData,
    at_address: Vec<UtxoEntry>,
    target: &ClaimTarget<'_>,
) -> Result<(WalletSide, ClaimAmounts), String> {
    let mut priced = Err(NO_MIXING_COINS.to_string());
    for coins in mixing_candidates(wallet, at_address) {
        let side = WalletSide {
            inputs: wallet_inputs(wallet, coins)?,
            shape: wallet_input_shape(wallet),
            change: target.change.to_vec(),
        };
        priced = price_claim(covenant, &side, target).map(|amounts| (side, amounts));
        if priced.is_ok() {
            break;
        }
    }
    priced
}

const NO_MIXING_COINS: &str =
    "No UTXOs at your address for mixing — PayJoin requires your own inputs";

/// The fee that pays for the claim's compute mass, or the requested fee when
/// higher, raised until it also pays for the claim's storage mass.
fn price_claim(
    covenant: &CovenantSide,
    wallet: &WalletSide,
    target: &ClaimTarget<'_>,
) -> Result<ClaimAmounts, String> {
    let compute_fee = required_fee(covenant.coins.len(), wallet.inputs.len(), wallet.shape)?;
    settle_amounts(
        covenant,
        wallet,
        target.destination,
        compute_fee.max(target.requested_fee),
    )
}

/// The covenant coins and the beneficiary path that unlocks them.
struct CovenantSide {
    coins: Vec<UtxoEntry>,
    script: Vec<u8>,
    redeem_script: Vec<u8>,
    execution: CovenantExecution,
}

impl CovenantSide {
    fn new(request: &ClaimRequest<'_>, coins: Vec<UtxoEntry>) -> Result<Self, String> {
        if coins.is_empty() {
            return Err("No UTXOs at covenant address".to_string());
        }
        let redeem_script = decode_redeem_script(request.redeem_script_hex)?;
        require_redeem_for_address(request.covenant_address, &redeem_script)?;
        Ok(Self {
            execution: execution_for(&redeem_script, SpendPath::Key(1))?,
            script: address::address_to_script_pubkey(request.covenant_address)?,
            coins,
            redeem_script,
        })
    }
}

/// The wallet's mixing coins as signed inputs, and where its change goes.
struct WalletSide {
    inputs: Vec<PlannedInput>,
    shape: SignedInputShape,
    change: Vec<u8>,
}

/// Each coin at the mixing address, smallest first, plus every other coin
/// there when the wallet is hidden-key: spending one reveals the address's
/// key. The candidates end with the first that spends every coin at the
/// address, since no later one can differ from it.
fn mixing_candidates(
    wallet: &WalletData,
    mut at_address: Vec<UtxoEntry>,
) -> impl Iterator<Item = Vec<UtxoEntry>> + '_ {
    at_address.sort_by_key(|utxo| utxo.amount);
    let pool = at_address.clone();
    let mut exhausted = false;
    at_address.into_iter().map_while(move |coin| {
        let coins = (!exhausted).then(|| with_address_siblings(wallet, vec![coin], &pool))?;
        exhausted = coins.len() == pool.len();
        Some(coins)
    })
}

/// Where the wallet's change goes: back to the mixing address for a standard
/// wallet, and to a fresh change address for a hidden-key wallet, whose
/// mixing address has just revealed its key.
fn change_address<'a>(wallet: &'a WalletData, mixing_address: &'a str) -> Result<&'a str, String> {
    if wallet.format == AddressFormat::Standard {
        return Ok(mixing_address);
    }
    wallet
        .change_addresses
        .get(wallet.next_change_index)
        .map(String::as_str)
        .ok_or_else(|| "No more change addresses. Extend the wallet's addresses.".to_string())
}

struct ClaimAmounts {
    total: u64,
    send: u64,
    change: u64,
    fee: u64,
}

/// Each pass raises the fee to pay for the storage mass of the outputs the
/// previous fee left. Near storage-dust the steps shrink, so the bound is
/// generous; every pass is arithmetic only.
const MAX_FEE_PASSES: usize = 256;

/// The amounts once the fee pays for both the compute mass (`floor`) and the
/// KIP-9 storage mass of the outputs it leaves, as Portal prices other sends.
fn settle_amounts(
    covenant: &CovenantSide,
    wallet: &WalletSide,
    destination: &[u8],
    floor: u64,
) -> Result<ClaimAmounts, String> {
    let mut fee = floor;
    for _ in 0..MAX_FEE_PASSES {
        let amounts = calculate_amounts(covenant, wallet, fee)?;
        let storage_fee = storage_mass(covenant, wallet, destination, &amounts)?
            .checked_mul(FEE_PER_MASS)
            .ok_or("PayJoin fee overflow")?;
        if storage_fee <= fee {
            return Ok(amounts);
        }
        fee = storage_fee;
    }
    Err("PayJoin storage-mass fee did not settle".to_string())
}

/// The claim's KIP-9 storage mass; an output small enough to push it past
/// the consensus limit is refused here rather than by the node.
fn storage_mass(
    covenant: &CovenantSide,
    wallet: &WalletSide,
    destination: &[u8],
    amounts: &ClaimAmounts,
) -> Result<u64, String> {
    let inputs = covenant
        .coins
        .iter()
        .chain(wallet.inputs.iter().map(|input| &input.utxo))
        .map(|utxo| {
            let plurality =
                utxo_plurality(utxo.script_public_key.len(), utxo.covenant_id.is_some());
            (utxo.amount, plurality)
        })
        .collect::<Vec<_>>();
    let outputs = build_outputs(wallet, destination, amounts)
        .iter()
        .map(|output| {
            let plurality = utxo_plurality(output.script_public_key.len(), false);
            (output.amount, plurality)
        })
        .collect::<Vec<_>>();
    within_storage_mass_limit(storage_mass_estimate(&inputs, &outputs)?)
}

/// A storage mass the network accepts; consensus allows exactly the maximum.
fn within_storage_mass_limit(mass: u64) -> Result<u64, String> {
    if mass > MAX_STORAGE_MASS {
        return Err("PayJoin would leave an output too small to spend (storage mass)".to_string());
    }
    Ok(mass)
}

fn calculate_amounts(
    covenant: &CovenantSide,
    wallet: &WalletSide,
    fee: u64,
) -> Result<ClaimAmounts, String> {
    let covenant_total = sum(&covenant.coins).ok_or("Covenant balance overflows u64")?;
    let mixing_total =
        sum(wallet.inputs.iter().map(|input| &input.utxo)).ok_or("Mixing balance overflows u64")?;
    let total = covenant_total
        .checked_add(mixing_total)
        .ok_or("PayJoin total overflows u64")?;
    if total <= fee {
        return Err("Balance too low to cover fee".to_string());
    }
    let (send, change) = split_fee(covenant_total, mixing_total, fee)?;
    Ok(ClaimAmounts {
        total,
        send,
        change,
        fee,
    })
}

/// The covenant pays three quarters of the fee and the wallet's coins the
/// rest; what remains goes to the destination and back as change.
fn split_fee(covenant_total: u64, mixing_total: u64, fee: u64) -> Result<(u64, u64), String> {
    let covenant_fee = fee.checked_mul(3).ok_or("PayJoin fee split overflow")? / 4;
    let mixing_fee = fee
        .checked_sub(covenant_fee)
        .ok_or("PayJoin fee split underflow")?;
    let send = covenant_total
        .checked_sub(covenant_fee)
        .filter(|value| *value > 0)
        .ok_or("Covenant balance too low")?;
    let change = mixing_total
        .checked_sub(mixing_fee)
        .ok_or("Mixing coins are too small to cover their fee share")?;
    Ok((send, change))
}

fn sum<'a>(utxos: impl IntoIterator<Item = &'a UtxoEntry>) -> Option<u64> {
    utxos
        .into_iter()
        .try_fold(0u64, |total, utxo| total.checked_add(utxo.amount))
}

/// Compute mass per covenant or P2PK input; a wallet input pays for its
/// longer signature script on top.
const MASS_PER_INPUT: u64 = 1_300;
const BASE_MASS: u64 = 429;
const FEE_PER_MASS: u64 = 115;

fn required_fee(
    covenant_inputs: usize,
    wallet_inputs: usize,
    wallet_input: SignedInputShape,
) -> Result<u64, String> {
    let count = |value: usize| u64::try_from(value).map_err(|error| error.to_string());
    let wallet_input_mass = wallet_input
        .signature_script_len
        .checked_sub(SignedInputShape::P2PK.signature_script_len)
        .and_then(|extra| extra.checked_add(MASS_PER_INPUT))
        .ok_or("PayJoin mass overflow".to_string())?;
    let compute_mass = count(covenant_inputs)?
        .checked_mul(MASS_PER_INPUT)
        .zip(count(wallet_inputs)?.checked_mul(wallet_input_mass))
        .and_then(|(covenant, wallet)| covenant.checked_add(wallet))
        .and_then(|value| value.checked_add(BASE_MASS))
        .ok_or("PayJoin mass overflow".to_string())?;
    compute_mass
        .checked_mul(FEE_PER_MASS)
        .ok_or("PayJoin fee overflow".to_string())
}

/// The covenant inputs with the wallet's inputs placed second, where the
/// covenant looks for a distinct script owner.
fn build_inputs(covenant: &CovenantSide, wallet_inputs: &[PlannedInput]) -> Vec<PskbInputPlan> {
    let mut inputs = covenant
        .coins
        .iter()
        .map(|utxo| {
            PskbInputPlan::covenant(
                utxo.clone(),
                &covenant.script,
                &covenant.redeem_script,
                CovenantInputPolicy {
                    sequence: 0,
                    sig_op_count: 1,
                    minimum_signatures: 1,
                    proprietaries: serde_json::json!({}),
                    min_time: Some(0),
                    execution: Some(covenant.execution),
                },
            )
        })
        .collect::<Vec<_>>();
    inputs.splice(1..1, wallet_inputs.iter().map(PskbInputPlan::wallet));
    inputs
}

fn build_outputs(
    wallet: &WalletSide,
    destination: &[u8],
    amounts: &ClaimAmounts,
) -> Vec<PskbOutputPlan> {
    let mut outputs = vec![PskbOutputPlan::plain(amounts.send, destination)];
    if amounts.change > 0 {
        outputs.push(PskbOutputPlan::plain(amounts.change, &wallet.change));
    }
    outputs
}

#[cfg(test)]
mod unit_tests;
