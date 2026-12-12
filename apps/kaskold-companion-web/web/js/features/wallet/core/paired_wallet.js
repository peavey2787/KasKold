// @ts-check
// Hidden-key (KIP-22) wallets. Each address commits to a key it keeps off chain
// until its first spend. A paired one was given its addresses by KasKold in
// batches and holds no watch key, so only KasKold can add more.

export const PAIRED_ADDRESSES_USED =
    'Every address KasKold paired has been used. Open Wallet Management and tap “Add addresses from KasKold” for fresh ones.';

export function isHiddenKeyWallet(wallet) {
    return wallet?.format === 'hidden_key';
}

/** A hidden-key wallet watched through KasKold's address batches, with no watch key. */
export function isPairedWallet(wallet) {
    return isHiddenKeyWallet(wallet) && !wallet?.kpub;
}
