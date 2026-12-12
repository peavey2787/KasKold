// @ts-check
import { walletSession } from '../boundary.js';
import { byId, inputById } from '../../../core/dom.js';
import { el, setContent } from '../../../core/ui/elements.js';
import { toast } from '../../../core/ui/toast.js';
import { openSendScreenWithSelectedUtxos } from '../../transactions/send/compose/send_form.js';
import { utxoId } from '../../transactions/shared/utxo_selection.js';
import { getNextReceiveIndex } from '../core/address_state.js';
import { isHiddenKeyWallet } from '../core/paired_wallet.js';
import { utxoAddress } from '../core/utxo_address.js';
import { spentFromAddresses } from './exposure.js';
import { PRIVACY, holdingsByAddress, privacyFindings } from './state.js';

const LABELS = Object.freeze({
    [PRIVACY.PRIVATE]: '🔒 Private',
    [PRIVACY.COINS_EXPOSED]: '🔓? Coins exposed',
    [PRIVACY.WATCH_KEY_SHARED]: '🔓? Watch key shared',
});

/** Open Send with the exposed coins chosen and a fresh hidden address of this wallet as the destination. */
export async function moveExposedCoins(utxos) {
    try {
        const wallet = walletSession.current();
        const destination = wallet.receive_addresses[getNextReceiveIndex()];
        await openSendScreenWithSelectedUtxos(utxos.map(utxoId));
        inputById('input-dest').value = destination;
        toast('Check the destination is your fresh address, tap Max, then review', 'info', 4000);
    } catch (error) {
        toast(`Could not prepare the move: ${error?.message || error}`, 'error', 5000);
    }
}

function exposedHelp(finding) {
    const move = el('button', { className: 'btn btn-secondary', attrs: { type: 'button' } }, 'Move these coins');
    move.onclick = () => moveExposedCoins(finding.utxos);
    const count = finding.utxos.length;
    return [
        el('p', {}, el('strong', {}, 'Coins exposed. '),
            `${count} coin${count === 1 ? '' : 's'} sit${count === 1 ? 's' : ''} at an address that has already been spent from, so its public key is on chain. `
            + 'Move them to a fresh hidden address: send them to yourself and they are hidden again.'),
        move,
    ];
}

function watchKeyHelp() {
    return el('p', {}, el('strong', {}, 'Watch key shared. '),
        'This wallet is watched with its hkpub1 watch key, and anyone who sees that key can link every address of this wallet. '
        + 'For full privacy, create a new hidden-key wallet on KasKold, add it here with “Pair with KasKold”, and move your coins to it.');
}

function privateHelp() {
    return el('p', {}, el('strong', {}, 'Private. '),
        'Every coin sits at a hidden-key address whose public key has never been on chain, and no watch key links your addresses. '
        + 'Receive each payment at a fresh address to keep it that way.');
}

function helpContent(findings) {
    if (!findings.length) return privateHelp();
    return findings.map(finding =>
        finding.kind === PRIVACY.COINS_EXPOSED ? exposedHelp(finding) : watchKeyHelp());
}

/** @param {any[] | null} findings null hides the indicator: a standard wallet's addresses never hid their keys. */
function renderFindings(findings) {
    const indicator = byId('privacy-indicator');
    const panel = byId('privacy-help-panel');
    if (!indicator || !panel) return;
    indicator.classList.toggle('hidden', findings === null);
    if (findings === null) {
        panel.classList.add('hidden');
        return;
    }
    const kind = findings[0]?.kind || PRIVACY.PRIVATE;
    indicator.dataset.privacy = kind;
    setContent(byId('privacy-indicator-label'), LABELS[kind]);
    setContent(panel, helpContent(findings));
}

/** Show how private the loaded wallet is, given the coins it holds now. */
export async function refreshPrivacyIndicator(utxos) {
    const walletJson = walletSession.json();
    const wallet = walletSession.current();
    if (!isHiddenKeyWallet(wallet)) {
        renderFindings(null);
        return;
    }
    const holdings = holdingsByAddress(utxos, utxoAddress);
    const spent = await spentFromAddresses(holdings);
    if (walletSession.json() !== walletJson) return;
    renderFindings(privacyFindings(wallet, holdings, spent));
}

export function togglePrivacyHelp() {
    const panel = byId('privacy-help-panel');
    const button = byId('btn-privacy-help');
    if (!panel || !button) return;
    const opening = panel.classList.contains('hidden');
    panel.classList.toggle('hidden', !opening);
    button.setAttribute('aria-expanded', opening ? 'true' : 'false');
}
