// @ts-check
import { networkState, script_public_key_address } from '../boundary.js';
import { bytesToHex } from '../../../core/bytes.js';

function scriptHex(script) {
    return typeof script === 'string' ? script : bytesToHex(Uint8Array.from(script || []));
}

/** The address a UTXO pays: the one its source named, else its script's, of any kind. */
export function utxoAddress(utxo) {
    if (utxo?.address) return String(utxo.address);
    try {
        return script_public_key_address(scriptHex(utxo?.script_public_key), networkState.network) || '';
    } catch {
        return '';
    }
}
