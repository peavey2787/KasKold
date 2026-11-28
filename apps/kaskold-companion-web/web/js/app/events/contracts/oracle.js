// @ts-check
import { walletSession } from '../../state/index.js';
import { navigateBack, showScreen } from '../../navigation.js';
import { covShowPanel } from '../../../features/covenants/generation/panel_keys.js';
import { covScanAddress } from '../../../features/covenants/scanning/pubkeys.js';
import {
    buildOracleV1Claim, openOracleV1Attest, publishOracleV1Beacon,
    scanOracleV1BindingResponse, scanOracleV1ClaimAttestation, scanOracleV1KeyResponse, scanOracleV1CovenantSignResponse,
    showOracleV1AttestationQr, showOracleV1BindingRequest, showOracleV1KeyRequest, showOracleV1SignRequest,
} from '../../../features/oracle/v1/controller.js';
// KasKold Companion Web — app/events/contracts/oracle
// Binds covenant navigation and oracle-v1 controls.

import { byId, elementById } from '../../../core/dom.js';


const ORACLE_V1_CLICK_BINDINGS = [
    ['btn-cov-scan-oracle-v1-bene', () => covScanAddress('cov-oracle-v1-bene', 'Scan beneficiary address', true)],
    ['btn-cov-oracle-v1-key-request', () => showOracleV1KeyRequest()],
    ['btn-cov-scan-oracle-v1-key', () => scanOracleV1KeyResponse()],
    ['btn-cov-res-oracle-v1-bind', () => showOracleV1BindingRequest()],
    ['btn-cov-res-oracle-v1-scan-binding', () => scanOracleV1BindingResponse()],
    ['btn-cov-res-oracle-v1-attest', () => openOracleV1Attest()],
    ['btn-cov-oracle-v1-scan-attestation', () => scanOracleV1ClaimAttestation()],
    ['btn-cov-scan-oracle-v1-claim-dest', () => covScanAddress('cov-oracle-v1-claim-dest', 'Scan claim destination', true)],
    ['btn-cov-oracle-v1-claim-create', () => buildOracleV1Claim()],
    ['btn-cov-oracle-v1-claim-back', () => covShowPanel('result')],
    ['btn-cov-oracle-v1-sign-request', () => showOracleV1SignRequest()],
    ['btn-cov-oracle-v1-scan-signed', () => scanOracleV1CovenantSignResponse()],
    ['btn-cov-oracle-v1-beacon', () => publishOracleV1Beacon()],
    ['btn-cov-oracle-v1-share', () => showOracleV1AttestationQr()],
    ['btn-cov-oracle-v1-attest-back', () => covShowPanel('result')],
];

function bindGuardedClicks(bindings) {
    for (const [buttonId, onClick] of bindings) {
        const button = byId(buttonId);
        if (button) button.onclick = onClick;
    }
}

export function bindOracleEvents() {
    // ─── Covenant++ handlers ───
    elementById('btn-covenant').onclick = () => {
        document.querySelectorAll('#cov-menu .cov-category').forEach(category => category.classList.add('collapsed'));
        covShowPanel('menu');
        showScreen('covenant');
    };
    elementById('btn-cov-back').onclick = () => navigateBack(walletSession.hasWallet() ? 'dashboard' : 'welcome');
    bindGuardedClicks(ORACLE_V1_CLICK_BINDINGS);
}
