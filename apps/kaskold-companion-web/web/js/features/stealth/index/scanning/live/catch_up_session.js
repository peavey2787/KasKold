// @ts-check
import { networkState, stealthState } from '../../../boundary.js';
import { STEALTH_LOOKBACK_BLUE_SCORE, STEALTH_MAX_R } from '../../config.js';
import { kaspaRestApiBase } from '../../../../../core/config/network.js';
import { stealthRestCatchUp } from '../catch_up.js';
import { byId, elementById } from '../../../../../core/dom.js';
export async function runHistoricalCatchUp() {
    stealthState._stealthCatchupRunning = true;
    try {
        const apiBase = kaspaRestApiBase(networkState.network);
        elementById('stealth-scan-status').textContent =
            'Scanning recent blocks in-browser… (live also running)';
        const recent = await stealthRestCatchUp(apiBase);
        const result = mergeCandidates(recent);
        showResult(result.added, result.capHit);
    } catch (error) {
        console.log('[Companion] Stealth REST catch-up skipped:', error);
        const status = byId('stealth-scan-status');
        if (status) {
            status.textContent =
                'Recent announcement scan is unavailable right now. Live scan is still watching for new payments.';
        }
    } finally {
        stealthState._stealthCatchupRunning = false;
    }
}

function mergeCandidates(candidates) {
    let added = 0;
    let capHit = false;
    for (const candidate of candidates) {
        if (typeof candidate !== 'string' || candidate.length !== 64) continue;
        if (stealthState.stealthAnnouncementsR.includes(candidate)) continue;
        if (stealthState.stealthAnnouncementsR.length >= STEALTH_MAX_R) {
            capHit = true;
            break;
        }
        stealthState.stealthAnnouncementsR.push(candidate);
        added++;
    }
    return { added, capHit };
}

function showResult(added, capHit) {
    if (capHit) {
        console.log('[Companion] Stealth catch-up hit STEALTH_MAX_R cap (' +
            STEALTH_MAX_R + ')');
    }
    if (stealthState.stealthAnnouncementsR.length > 0) {
        const list = byId('stealth-r-list');
        if (list) list.textContent = stealthState.stealthAnnouncementsR.length + ' R value(s) loaded';
        elementById('btn-stealth-show-scan-qr').classList.remove('hidden');
        elementById('stealth-scan-status').textContent =
            'Found ' + stealthState.stealthAnnouncementsR.length +
            ' candidate R (lane + live). Tap "Show QR for Device".';
    } else {
        const approximateMinutes = Number(STEALTH_LOOKBACK_BLUE_SCORE / 10n / 60n);
        elementById('stealth-scan-status').textContent =
            'No payments in the last ~' + approximateMinutes +
            ' min. Live scan now watching for new ones while this stays open…';
    }
    console.log('[Companion] Stealth REST catch-up: +' + added + ' R (total ' +
        stealthState.stealthAnnouncementsR.length + ')');
}
