// @ts-check
// Pair with KasKold: Companion shows a request, KasKold answers with a batch
// of hidden-key addresses and their keys, and the answer becomes a saved
// watch-only wallet (or adds addresses to the loaded one). No watch key that
// links the wallet's addresses ever leaves KasKold.
import {
    networkState,
    walletSession,
    generate_qr_frames,
    kaskold_pairing_request,
    kaskold_pairing_wallet,
} from '../boundary.js';
import { bytesToHex } from '../../../core/bytes.js';
import { byId, elementById, inputById } from '../../../core/dom.js';
import { showQrSvg } from '../../../core/qr/svg_image.js';
import { showScreen } from '../../../app/navigation.js';
import { toast } from '../../../core/ui/toast.js';
import { startPayloadScanner } from '../../stealth/index/whole_payload.js';
import { stopScanner } from '../../stealth/index/camera.js';
import { activateKpubWallet } from '../core/kpub_import.js';
import { isPairedWallet } from '../core/paired_wallet.js';
import { clearForWalletSwitch, renderKpubManager } from './controller.js';
import { kpubRepository } from './repository.js';

/** Addresses per chain each pairing adds. */
export const PAIRING_BATCH = 20;

/** Whether the pending request adds to the loaded wallet rather than pairing a new one. */
let extending = false;

function showRequest(receiveStart, changeStart) {
    const payloadHex = kaskold_pairing_request(receiveStart, PAIRING_BATCH, changeStart, PAIRING_BATCH);
    const frames = JSON.parse(generate_qr_frames(payloadHex));
    if (frames.length !== 1) throw new Error('The pairing request does not fit one QR');
    showQrSvg(elementById('kpub-pairing-qr'), frames[0].svg, 'KasKold pairing request QR');
    elementById('kpub-pairing-panel').classList.remove('hidden');
}

function startRequest(adding, receiveStart, changeStart) {
    try {
        extending = adding;
        showRequest(receiveStart, changeStart);
        return true;
    } catch (error) {
        toast(`Could not start pairing: ${error?.message || error}`, 'error', 5000);
        return false;
    }
}

/** Show a request for a new hidden-key wallet's first addresses. */
export function startKasKoldPairing() {
    return startRequest(false, 0, 0);
}

/** Show a request for the next addresses of the loaded paired wallet. */
export function extendPairedWallet() {
    const wallet = walletSession.current();
    if (!isPairedWallet(wallet)) {
        toast('Load a wallet paired with KasKold first', 'error', 3000);
        return false;
    }
    return startRequest(true, wallet.receive_addresses.length, wallet.change_addresses.length);
}

export function cancelKasKoldPairing() {
    extending = false;
    byId('kpub-pairing-qr')?.replaceChildren();
    byId('kpub-pairing-panel')?.classList.add('hidden');
}

function saveNewPairing(walletJson) {
    const entry = kpubRepository.save({
        name: inputById('input-kpub-friendly-name').value,
        kpub: '',
        network: networkState.network,
        wallet: JSON.parse(walletJson),
    });
    if (inputById('chk-new-kpub-auto-load').checked) kpubRepository.setAutoLoad(entry.id);
    clearForWalletSwitch();
    activateKpubWallet(walletJson, { profile: entry, successScreen: 'dashboard' });
    toast(`${entry.name} paired, saved and loaded`, 'ok', 2400);
}

function saveExtension(walletJson) {
    const profile = walletSession.profile();
    if (profile) {
        kpubRepository.save({ name: profile.name, kpub: '', network: networkState.network, wallet: JSON.parse(walletJson) });
    }
    walletSession.replace(walletJson);
    renderKpubManager();
    showScreen('kpub-manager');
    toast(`${PAIRING_BATCH} fresh receive addresses added`, 'ok', 2400);
}

function finishPairing(bytes) {
    const walletJson = kaskold_pairing_wallet(
        bytesToHex(bytes),
        networkState.network,
        extending ? walletSession.json() : '',
    );
    stopScanner();
    if (extending) saveExtension(walletJson);
    else saveNewPairing(walletJson);
    cancelKasKoldPairing();
}

/** Scan KasKold's answer to the request on screen. */
export function scanKasKoldPairing() {
    startPayloadScanner('Scan KasKold pairing answer', bytes => {
        try {
            finishPairing(bytes);
        } catch (error) {
            toast(`Pairing failed: ${error?.message || error}`, 'error', 5000);
        }
    });
}
