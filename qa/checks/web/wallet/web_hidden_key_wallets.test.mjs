import assert from 'node:assert/strict';
import {
  setupDeepHarness, cleanupDeepHarness, moduleUrl, element, setValue, setConfirmResult, setFetchHook, tick,
  rendered, wallet,
} from '../support/web_runtime_deep_harness.mjs';

// Hidden-key (KIP-22) wallets in Companion: pairing with KasKold, saved paired
// wallets, the hkpub1 watch-key warning, fresh-address rules and the privacy
// indicator.
const ACCOUNT = 'ab'.repeat(16);
const OTHER_ACCOUNT = 'cd'.repeat(16);
const HKPUB = 'hkpub1:' + '44'.repeat(78);
const REQUEST_HEX = '4b535052' + '03' + '01' + '00'.repeat(26);
const RESPONSE = Uint8Array.from([0x4b, 0x53, 0x50, 0x42, 0x03, 0x01, 0x07]);

function pairedWallet(receiveCount, accountId = ACCOUNT) {
  const receive = Array.from({ length: receiveCount }, (_, index) => `kaspa:p-receive-${index}`);
  return {
    kpub: '', format: 'hidden_key', account_id: accountId,
    receive_addresses: receive, change_addresses: ['kaspa:p-change-0'],
    receive_keys: receive.map(() => '11'.repeat(32)), change_keys: ['22'.repeat(32)],
    next_receive_index: 0, next_change_index: 0,
  };
}

function memoryStorage() {
  const values = new Map();
  return {
    getItem: key => (values.has(key) ? values.get(key) : null),
    setItem: (key, value) => values.set(key, String(value)),
    values,
  };
}

function label() {
  return rendered(element('privacy-indicator-label'));
}

function isHidden(id) {
  return element(id).classList.contains('hidden');
}

const { state, response } = await setupDeepHarness();
try {
  const stubs = globalThis.__COMPANION_WASM_STUBS__;
  const { walletSession, walletState, networkState, scannerState } = state;
  const qrPayload = await import(moduleUrl('features/wallet/core/kpub_qr_payload.js'));
  const kpubImport = await import(moduleUrl('features/wallet/core/kpub_import.js'));
  const { createKpubRepository, kpubRepository } = await import(moduleUrl('features/wallet/kpub_manager/repository.js'));
  const ctrl = await import(moduleUrl('features/wallet/kpub_manager/controller.js'));
  const pairing = await import(moduleUrl('features/wallet/kpub_manager/pairing.js'));
  const paired = await import(moduleUrl('features/wallet/core/paired_wallet.js'));
  const addressState = await import(moduleUrl('features/wallet/core/address_state.js'));
  const privacyState = await import(moduleUrl('features/wallet/privacy/state.js'));
  const indicator = await import(moduleUrl('features/wallet/privacy/indicator.js'));
  for (const entry of kpubRepository.list()) kpubRepository.remove(entry.id);

  // hkpub1 text is a canonical watch key, but only after an explicit warning.
  assert.equal(qrPayload.isCanonicalKpubText(HKPUB), true);
  assert.equal(qrPayload.isHiddenKeyWatchKeyText(` "${HKPUB}" `), true);
  assert.equal(qrPayload.isHiddenKeyWatchKeyText(wallet.kpub), false);
  assert.equal(qrPayload.isHiddenKeyWatchKeyText('hkpub1:00'), false);
  setConfirmResult(false);
  assert.equal(kpubImport.acceptWatchKeyText(HKPUB), false);
  assert.equal(kpubImport.acceptWatchKeyText(wallet.kpub), true, 'a standard kpub never asks');
  assert.match(kpubImport.HIDDEN_KEY_WATCH_KEY_WARNING, /link every address/);
  setValue('input-managed-kpub', HKPUB); setValue('input-kpub-friendly-name', 'Declined');
  assert.equal(ctrl.saveManagedKpub(), false, 'declining the warning saves nothing');
  assert.equal(ctrl.useKpubOnce(), false, 'declining the warning loads nothing');
  assert.equal(kpubRepository.list().length, 0);
  setConfirmResult(true);
  assert.equal(kpubImport.acceptWatchKeyText(HKPUB), true);

  // The repository keeps a paired wallet's addresses, not a key, under its
  // signer account, and refuses a wallet that is not a paired one.
  const storage = memoryStorage();
  let nextId = 0;
  const repository = createKpubRepository(storage, () => `id-${++nextId}`);
  const first = repository.save({ name: 'Hidden', kpub: '', network: 'mainnet', wallet: pairedWallet(2) });
  assert.equal(first.kpub, '');
  assert.equal(first.wallet.account_id, ACCOUNT);
  const grown = repository.save({ name: '', kpub: '', network: 'mainnet', wallet: pairedWallet(4) });
  assert.equal(grown.id, first.id, 'a re-pairing updates the same saved wallet');
  assert.equal(grown.name, 'Hidden');
  assert.equal(repository.get(first.id).wallet.receive_addresses.length, 4);
  const other = repository.save({ name: '', kpub: '', network: 'mainnet', wallet: pairedWallet(2, OTHER_ACCOUNT) });
  assert.notEqual(other.id, first.id);
  assert.throws(() => repository.save({ name: 'Hidden', kpub: '', network: 'mainnet', wallet: pairedWallet(2, 'ef'.repeat(16)) }),
    /already uses that friendly name/);
  assert.throws(() => repository.save({ name: 'Keyed', kpub: '', network: 'mainnet', wallet: { ...pairedWallet(2), kpub: wallet.kpub } }),
    /Not a wallet paired with KasKold/);
  assert.throws(() => repository.save({ name: 'Standard', kpub: '', network: 'mainnet', wallet: { ...pairedWallet(2), format: 'standard' } }),
    /Not a wallet paired with KasKold/);
  assert.throws(() => repository.save({ name: 'Empty', kpub: '', network: 'mainnet', wallet: pairedWallet(0) }),
    /Not a wallet paired with KasKold/);
  const stored = JSON.parse(storage.getItem('companion-kpub-manager-v1'));
  stored.entries.push({ id: 'forged', name: 'Forged', network: 'mainnet', kpub: '', wallet: { format: 'standard' } });
  storage.setItem('companion-kpub-manager-v1', JSON.stringify(stored));
  assert.equal(repository.get('forged'), null, 'a stored entry that is not a paired wallet is dropped');
  assert.equal(repository.list().length, 2);

  // Pairing shows one request QR for the first batch of each chain.
  const requests = [];
  const answers = [];
  stubs.kaskold_pairing_request = (...args) => { requests.push(args); return REQUEST_HEX; };
  stubs.kaskold_pairing_wallet = (hex, network, walletJson) => {
    answers.push({ hex, network, walletJson });
    return JSON.stringify(walletJson ? pairedWallet(JSON.parse(walletJson).receive_addresses.length + 20) : pairedWallet(20));
  };
  const frames = stubs.generate_qr_frames;
  stubs.generate_qr_frames = () => JSON.stringify([{ svg: '<svg>pairing</svg>' }, { svg: '<svg>2</svg>' }]);
  assert.equal(pairing.startKasKoldPairing(), false, 'a request needing two QR frames is refused');
  assert.match(element('toast').textContent, /Could not start pairing/);
  stubs.generate_qr_frames = () => JSON.stringify([{ svg: '<svg>pairing</svg>' }]);
  ctrl.showKpubManager('welcome', { openImport: true });
  assert.equal(pairing.startKasKoldPairing(), true);
  assert.deepEqual(requests.at(-1), [0, pairing.PAIRING_BATCH, 0, pairing.PAIRING_BATCH]);
  assert.equal(isHidden('kpub-pairing-panel'), false);
  assert.equal(element('kpub-pairing-qr').children.length, 1);

  // KasKold's answer becomes a saved, loaded paired wallet.
  setValue('input-kpub-friendly-name', 'Hidden Vault');
  element('chk-new-kpub-auto-load').checked = true;
  pairing.scanKasKoldPairing();
  scannerState.scanCallback(RESPONSE);
  assert.equal(answers.at(-1).hex, '4b53504203' + '0107');
  assert.equal(answers.at(-1).network, networkState.network);
  assert.equal(answers.at(-1).walletJson, '', 'a new pairing starts a new wallet');
  let loaded = walletSession.current();
  assert.equal(paired.isPairedWallet(loaded), true);
  assert.equal(loaded.receive_addresses.length, 20);
  assert.equal(walletSession.profile().name, 'Hidden Vault');
  const savedEntry = kpubRepository.list().find(entry => entry.name === 'Hidden Vault');
  assert.equal(savedEntry.wallet.account_id, ACCOUNT);
  assert.equal(kpubRepository.autoLoadId(), savedEntry.id);
  assert.equal(isHidden('kpub-pairing-panel'), true);

  // The manager offers more addresses for the paired wallet and shows no key.
  ctrl.renderKpubManager();
  assert.equal(isHidden('btn-extend-paired'), false);
  const card = element('kpub-saved-list').children.find(item => item.title.includes('Hidden Vault'));
  assert.match(card.children[1].textContent, /Paired with KasKold · 20 receive addresses/);
  assert.equal(ctrl.showCurrentKpub(), false);
  assert.match(element('toast').textContent, /no watch key to show/);

  // Adding addresses asks for the batches after the wallet's own and updates
  // the saved wallet in place.
  assert.equal(pairing.extendPairedWallet(), true);
  assert.deepEqual(requests.at(-1), [20, pairing.PAIRING_BATCH, 1, pairing.PAIRING_BATCH]);
  pairing.scanKasKoldPairing();
  scannerState.scanCallback(RESPONSE);
  assert.equal(answers.at(-1).walletJson, JSON.stringify(loaded));
  loaded = walletSession.current();
  assert.equal(loaded.receive_addresses.length, 40);
  assert.equal(kpubRepository.get(savedEntry.id).wallet.receive_addresses.length, 40);
  assert.match(element('toast').textContent, /fresh receive addresses added/);

  // A refused answer leaves the wallet as it was.
  assert.equal(pairing.extendPairedWallet(), true);
  stubs.kaskold_pairing_wallet = () => { throw new Error('This address batch is from a different signer account'); };
  pairing.scanKasKoldPairing();
  scannerState.scanCallback(RESPONSE);
  assert.match(element('toast').textContent, /Pairing failed: This address batch is from a different signer account/);
  assert.equal(walletSession.current().receive_addresses.length, 40);
  pairing.cancelKasKoldPairing();
  assert.equal(isHidden('kpub-pairing-panel'), true);

  // A paired wallet never reuses an address: once KasKold's batch is used,
  // only a new pairing gives fresh ones.
  walletState.usedReceiveIndices = new Set(loaded.receive_addresses.map((_, index) => index));
  walletState.fundedReceiveIndices = [];
  assert.equal(addressState.expandAddressesIfNeeded(), false);
  assert.throws(() => addressState.getNextReceiveIndex(), new RegExp(paired.PAIRED_ADDRESSES_USED.slice(0, 40)));
  walletState.usedReceiveIndices = new Set([0]);
  assert.equal(addressState.getNextReceiveIndex(), 1);

  // A saved paired wallet loads from its stored addresses.
  walletSession.replace(structuredClone(wallet));
  walletSession.setProfile(null);
  assert.equal(ctrl.loadSavedKpub(savedEntry.id), true);
  assert.equal(walletSession.current().account_id, ACCOUNT);
  assert.equal(walletSession.profile().id, savedEntry.id);

  // A standard wallet has nothing to extend.
  walletSession.replace(structuredClone(wallet));
  assert.equal(pairing.extendPairedWallet(), false);
  ctrl.renderKpubManager();
  assert.equal(isHidden('btn-extend-paired'), true);

  // Privacy findings: coins at a spent-from address first, then a shared key.
  const coin = (address, index) => ({ tx_id: 'ee'.repeat(32), index, amount: '100000000', address });
  const holdings = privacyState.holdingsByAddress(
    [coin('kaspa:p-receive-0', 0), coin('kaspa:p-receive-0', 1), coin('kaspa:p-receive-1', 2), { tx_id: 'x', index: 9 }],
    utxo => utxo.address,
  );
  assert.equal(holdings.get('kaspa:p-receive-0').length, 2);
  assert.equal(holdings.size, 2, 'a coin with no address is left out');
  assert.deepEqual(privacyState.privacyFindings(pairedWallet(2), holdings, new Set()), []);
  const findings = privacyState.privacyFindings({ ...pairedWallet(2), kpub: HKPUB }, holdings, new Set(['kaspa:p-receive-0']));
  assert.deepEqual(findings.map(finding => finding.kind), [privacyState.PRIVACY.COINS_EXPOSED, privacyState.PRIVACY.WATCH_KEY_SHARED]);
  assert.equal(findings[0].utxos.length, 2);

  // The indicator reads each funded address's history once per holding.
  const historyReads = [];
  setFetchHook(async url => {
    const text = String(url);
    if (text.includes('kaspa:p-receive-') && text.includes('/full-transactions-page')) historyReads.push(text);
    if (text.includes('p-receive-0/full-transactions-page')) {
      return response({ json: [{ inputs: [{ previous_outpoint_address: 'kaspa:p-receive-0' }] }] });
    }
    if (text.includes('p-receive-2/full-transactions-page')) return response({ status: 503 });
    return response({ json: [{ inputs: [{ previous_outpoint_address: 'kaspa:someone-else' }] }] });
  });
  walletSession.replace(JSON.stringify(pairedWallet(3)));
  walletState.spentAddresses = new Set();
  walletState.exposureChecks = new Map();
  const held = [coin('kaspa:p-receive-0', 0), coin('kaspa:p-receive-1', 1), coin('kaspa:p-receive-2', 2)];
  await indicator.refreshPrivacyIndicator(held);
  assert.equal(isHidden('privacy-indicator'), false);
  assert.equal(label(), '🔓? Coins exposed');
  assert.equal(element('privacy-indicator').dataset.privacy, privacyState.PRIVACY.COINS_EXPOSED);
  assert.equal(historyReads.length, 3);
  assert.ok(historyReads.every(url => url.includes('resolve_previous_outpoints=light')));
  const readsAfterFirst = historyReads.length;
  await indicator.refreshPrivacyIndicator(held);
  assert.equal(historyReads.length, readsAfterFirst + 1, 'only the unread address is read again');
  indicator.togglePrivacyHelp();
  assert.equal(isHidden('privacy-help-panel'), false);
  assert.equal(element('btn-privacy-help').getAttribute('aria-expanded'), 'true');
  indicator.togglePrivacyHelp();
  assert.equal(isHidden('privacy-help-panel'), true);

  // A spend seen this session counts without a lookup; a clean wallet is private.
  walletState.exposureChecks = new Map();
  walletState.spentAddresses = new Set(['kaspa:p-receive-1']);
  setFetchHook(async () => response({ json: [] }));
  await indicator.refreshPrivacyIndicator([coin('kaspa:p-receive-1', 5)]);
  assert.equal(label(), '🔓? Coins exposed');
  walletState.spentAddresses = new Set();
  await indicator.refreshPrivacyIndicator([coin('kaspa:p-receive-1', 6)]);
  assert.equal(label(), '🔒 Private');

  // A wallet watched by its hkpub is flagged; a standard wallet shows nothing.
  walletSession.replace(JSON.stringify({ ...pairedWallet(2), kpub: HKPUB }));
  await indicator.refreshPrivacyIndicator([]);
  assert.equal(label(), '🔓? Watch key shared');
  walletSession.replace(structuredClone(wallet));
  await indicator.refreshPrivacyIndicator([coin('kaspa:p-receive-0', 0)]);
  assert.equal(isHidden('privacy-indicator'), true);
  await tick();

  // Coin control takes a hidden-key address whole: one tap selects every coin there.
  const { renderUtxoSelector } = await import(moduleUrl('features/transactions/shared/utxo_selector.js'));
  const spendable = (address, index) => ({ ...coin(address, index), amount: 100000000n });
  const pool = [spendable('kaspa:p-receive-0', 1), spendable('kaspa:p-receive-1', 2), spendable('kaspa:p-receive-0', 3)];
  const outpoint = utxo => `${utxo.tx_id}:${utxo.index}`;
  const list = element('send-utxo-list');
  let chosen = [];
  const tap = id => list.querySelectorAll('.utxo-item').find(item => item.dataset.id === id).onclick();
  renderUtxoSelector(list, pool, [], { limit: 8, wholeAddresses: true }, ids => { chosen = ids; });
  tap(outpoint(pool[0]));
  assert.deepEqual(chosen.sort(), [outpoint(pool[0]), outpoint(pool[2])].sort());
  tap(outpoint(pool[2]));
  assert.deepEqual(chosen, []);
  renderUtxoSelector(list, pool, [], { limit: 1, wholeAddresses: true }, ids => { chosen = ids; });
  tap(outpoint(pool[0]));
  assert.deepEqual(chosen, [], 'an address over the limit is not split');
  renderUtxoSelector(list, pool, [], { limit: 1 }, ids => { chosen = ids; });
  tap(outpoint(pool[0]));
  assert.deepEqual(chosen, [outpoint(pool[0])], 'a standard wallet still picks single coins');

  stubs.generate_qr_frames = frames;
} finally {
  await cleanupDeepHarness();
}
console.log('PASS: hidden-key wallets pair with KasKold, warn before an hkpub, and show their privacy');
