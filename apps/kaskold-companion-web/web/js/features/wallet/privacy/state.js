// @ts-check
// What the watcher of a hidden-key (KIP-22) wallet can tell about its privacy.
// An address keeps its key off chain until its first spend, and that spend puts
// the key on chain for every coin still there. A shared watch key links every
// address of the wallet.

export const PRIVACY = Object.freeze({
    PRIVATE: 'private',
    COINS_EXPOSED: 'coins-exposed',
    WATCH_KEY_SHARED: 'watch-key-shared',
});

/**
 * The coins grouped by the address holding them.
 * @param {any[]} utxos
 * @param {(utxo: any) => string} addressOf
 * @returns {Map<string, any[]>}
 */
export function holdingsByAddress(utxos, addressOf) {
    const holdings = new Map();
    for (const utxo of utxos || []) {
        const address = addressOf(utxo);
        if (!address) continue;
        holdings.set(address, [...(holdings.get(address) || []), utxo]);
    }
    return holdings;
}

/**
 * What a hidden-key wallet's owner should act on, most urgent first; none
 * means the wallet is private.
 * @param {any} wallet
 * @param {Map<string, any[]>} holdings
 * @param {Set<string>} spentFrom addresses whose key a spend put on chain
 */
export function privacyFindings(wallet, holdings, spentFrom) {
    const findings = [];
    const exposed = [...holdings]
        .filter(([address]) => spentFrom.has(address))
        .flatMap(([, utxos]) => utxos);
    if (exposed.length) findings.push({ kind: PRIVACY.COINS_EXPOSED, utxos: exposed });
    if (wallet?.kpub) findings.push({ kind: PRIVACY.WATCH_KEY_SHARED });
    return findings;
}
