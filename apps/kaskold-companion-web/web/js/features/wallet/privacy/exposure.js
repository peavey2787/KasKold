// @ts-check
import { networkState, walletState } from '../boundary.js';
import { kaspaRestApiBase } from '../../../core/config/network.js';

const HISTORY_PAGE_LIMIT = 50;
const LOOKUP_TIMEOUT_MS = 5000;

function holdingSignature(utxos) {
    return utxos.map(utxo => `${utxo.tx_id}:${utxo.index}`).sort().join(',');
}

async function historySpendsFrom(address) {
    const params = new URLSearchParams({ limit: String(HISTORY_PAGE_LIMIT), resolve_previous_outpoints: 'light' });
    const url = `${kaspaRestApiBase(networkState.network)}/addresses/${address}/full-transactions-page?${params}`;
    const response = await fetch(url, { signal: AbortSignal.timeout(LOOKUP_TIMEOUT_MS) });
    if (!response.ok) throw new Error(`address history lookup failed (${response.status})`);
    const transactions = await response.json();
    if (!Array.isArray(transactions)) throw new Error('address history page is not an array');
    return transactions.some(transaction =>
        (transaction.inputs || []).some(input => input.previous_outpoint_address === address));
}

async function addressSpentFrom(address, utxos) {
    if (walletState.spentAddresses.has(address)) return true;
    const signature = holdingSignature(utxos);
    const known = walletState.exposureChecks.get(address);
    if (known?.signature === signature) return known.spent;
    const spent = await historySpendsFrom(address);
    walletState.exposureChecks.set(address, { signature, spent });
    return spent;
}

/**
 * The addresses still holding coins whose key a spend already put on chain. A
 * spend seen this session counts at once; otherwise an address's newest history
 * is read again only when the coins it holds change. An address whose history
 * cannot be read is left out until a later refresh reads it.
 * @param {Map<string, any[]>} holdings
 */
export async function spentFromAddresses(holdings) {
    const spent = new Set();
    await Promise.all([...holdings].map(async ([address, utxos]) => {
        try {
            if (await addressSpentFrom(address, utxos)) spent.add(address);
        } catch { /* Unread history leaves the address unflagged until the next refresh. */ }
    }));
    return spent;
}
