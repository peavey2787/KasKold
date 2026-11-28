// @ts-check
import {
    networkState,
    transactionState,
    pskt_summary,
} from '../boundary.js';
import { BROADCAST_ENABLED } from '../../../core/config/runtime.js';
import { hideLoading, showLoading, showScreen } from '../../../app/navigation.js';
import { toast } from '../../../core/ui/toast.js';
import { showBroadcastError, showBroadcastSuccess } from '../send/broadcast.js';
import { broadcastOrReplace, confirmReplacement } from '../send/replacement.js';
import { withNodeRetry } from '../../wallet/core.js';

function logPsktOutputs() {
  try {
    const summary = JSON.parse(pskt_summary(transactionState._psktReviewHex, networkState.network));
    (summary.outputs || []).forEach((output, index) => {
      const script = output.script_hex || output.scriptHex || '';
      console.log(
        '[Companion] OUT#' + index
        + ' kind=' + (output.script_kind || output.scriptKind)
        + ' spk_len=' + (script.length / 2) + 'B'
        + ' spk=' + script.slice(0, 24) + '…' + script.slice(-12),
      );
    });
    console.log('[Companion] full outputs JSON:', JSON.stringify(summary.outputs));
  } catch (error) {
    console.log('[Companion] pre-broadcast dump failed:', error);
  }
}

async function finalizeStandardPskt() {
  console.log('[Companion] PSKT-native finalize + broadcast — PSKB hex length:', transactionState._psktReviewHex.length);
  logPsktOutputs();
  showLoading('Broadcasting...');
  try {
    const txId = await withNodeRetry(
      wsUrl => broadcastOrReplace(transactionState._psktReviewHex, wsUrl, confirmReplacement),
    );
    transactionState._lastBroadcastTime = Date.now();
    transactionState._psktReviewHex = null;
    hideLoading();
    showScreen('broadcast');
    showBroadcastSuccess(txId);
  } catch (error) {
    hideLoading();
    showBroadcastError(error);
    console.error('[Companion] Broadcast failed (full):', error?.message || String(error));
  }
}

export function createPsktFinalizer() {
  return async function handlePsktFinalize() {
    if (!transactionState._psktReviewHex) {
      toast('No PSKT loaded', 'error');
      return;
    }
    if (!BROADCAST_ENABLED) {
      toast('Broadcast disabled in this version — testing only', 'error', 5000);
      return;
    }
    await finalizeStandardPskt();
  };
}
