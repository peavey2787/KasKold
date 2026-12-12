// The Vault's record of the input amounts it signed under (vault-runtime's
// input_claims.rs). A Kaspa signature commits only to the amount of the input
// it signs, so a computer that states a different amount for one coin in each
// of two requests could combine the two signatures into a transaction paying a
// far larger fee than either review showed. The record refuses the second.
//
// Each approval starts from the saved record, so signings in another tab
// count, and resolves only once the updated record is saved: a record lost to
// a reload must never let a contradicting amount sign.
import { loadInputClaims, saveInputClaims } from '../vault_storage.js';

export const RECORD_UNAVAILABLE =
  "This browser could not keep the Vault's record of signed amounts, so no signature was released. "
  + 'Allow this site to store data, then scan the request again.';

export const INPUT_CLAIM_CONFLICT =
  'Signing refused: this request states a different amount for a coin than a request this Vault '
  + 'already signed. A compromised computer could use that to hide a large fee across two signings. '
  + 'Do not sign it again; check the computer running Companion.';

async function restoreSavedClaims(api) {
  let saved;
  try {
    saved = await loadInputClaims();
  } catch {
    throw new Error(RECORD_UNAVAILABLE);
  }
  if (!saved) return;
  try {
    api('kaskold_vault_load_input_claims')(saved);
  } catch {
    // A record no Vault could have saved is replaced by this approval's.
  }
}

// Approve the reviewed request; resolves to its response frames only once the
// record of its input amounts is saved.
export async function approveRecordingInputClaims(api, nowUnix) {
  await restoreSavedClaims(api);
  const frames = api('kaskold_vault_approve')(nowUnix);
  try {
    await saveInputClaims(api('kaskold_vault_input_claims')());
  } catch {
    api('kaskold_vault_reject')();
    throw new Error(RECORD_UNAVAILABLE);
  }
  return frames;
}

// The message for an approval that failed: a refused contradicting amount
// gets its explanation, anything else its own text.
export function approvalFailureMessage(error) {
  const text = String(error);
  return text.includes('InputClaimConflict') ? INPUT_CLAIM_CONFLICT : text;
}
