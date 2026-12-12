import { showQrSvg } from '../ui/qr.js';

/** The wallet the Vault has open. */
export function activeVaultWallet(api, parse) {
  const wallet = parse(api('kaskold_vault_wallets')()).find(entry => entry.active);
  if (!wallet) throw new Error('No active wallet.');
  return wallet;
}

// Connect shows the watch key. A hidden-key wallet's watch key links every
// address it will ever use, so it is shown only after its warning.
export function installConnect({ $, api, parse, show, status }) {
  function showWatchKey() {
    const { kpub } = parse(api('kaskold_vault_export_kpub')());
    $('home-kpub').textContent = kpub;
    showQrSvg($('kpub-qr'), api('kaskold_vault_kpub_qr_svg')(), 'kpub QR');
    $('connect-hidden-warning').classList.add('hidden');
    $('connect-key-panel').classList.remove('hidden');
  }
  function renderConnect() {
    $('home-kpub').textContent = '';
    $('kpub-qr').replaceChildren();
    const hidden = activeVaultWallet(api, parse).addressType === 'hiddenKey';
    $('connect-hidden-warning').classList.toggle('hidden', !hidden);
    $('connect-key-panel').classList.toggle('hidden', hidden);
    if (!hidden) showWatchKey();
    show('connect');
  }
  $('home-connect').onclick = renderConnect;
  $('connect-show-anyway').onclick = () => {
    try { showWatchKey(); } catch (error) { status(String(error), true); }
  };
  return renderConnect;
}
