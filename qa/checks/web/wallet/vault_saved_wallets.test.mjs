// Behavioural tests for Web Vault saved-wallet storage, the new-credential policy,
// and the saved record of the input amounts the Vault signed under.
import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

const STORES = new Map();
const TRANSACTIONS = [];
let failNextCommit = null;

function request(operation, settle = () => {}) {
  const pending = { result: undefined, error: null, onsuccess: null, onerror: null };
  queueMicrotask(() => {
    try {
      pending.result = operation();
      pending.onsuccess?.();
    } catch (error) {
      pending.error = error;
      pending.onerror?.();
    }
    settle(pending.error);
  });
  return pending;
}

// Like a browser transaction: it commits after its request, or aborts and
// rolls back when the request fails or a commit failure is armed for a write.
function transaction(_names, mode, options) {
  TRANSACTIONS.push({ mode, durability: options?.durability });
  const before = new Map([...STORES].map(([name, rows]) => [name, new Map(rows)]));
  const tx = { error: null, oncomplete: null, onabort: null };
  const settle = requestError => {
    const commitError = mode === 'readwrite' ? failNextCommit : null;
    if (commitError) failNextCommit = null;
    tx.error = requestError || commitError;
    if (!tx.error) {
      tx.oncomplete?.();
      return;
    }
    for (const [name, rows] of before) STORES.set(name, rows);
    tx.onabort?.();
  };
  tx.objectStore = name => objectStore(name, settle);
  return tx;
}

function objectStore(name, settle) {
  const rows = STORES.get(name);
  return {
    get: key => request(() => structuredClone(rows.get(key)), settle),
    getAll: () => request(() => [...rows.values()].map(value => structuredClone(value)), settle),
    put: (value, key) => request(() => { rows.set(key, structuredClone(value)); return key; }, settle),
    delete: key => request(() => { rows.delete(key); }, settle),
  };
}

globalThis.indexedDB = {
  open: () => {
    const db = {
      objectStoreNames: { contains: name => STORES.has(name) },
      createObjectStore: name => STORES.set(name, new Map()),
      transaction,
      close() {},
    };
    const pending = request(() => db);
    queueMicrotask(() => pending.onupgradeneeded?.());
    return pending;
  },
};

const { meetsCredentialPolicy, requireMatchingCredentials } = await import('../../../../apps/kaskold-vault-web/web/js/vault_bytes.js');
const storage = await import('../../../../apps/kaskold-vault-web/web/js/vault_storage.js');
const claims = await import('../../../../apps/kaskold-vault-web/web/js/workflows/vault_input_claims.js');

const ACTIVE = 'active';
const walletRows = () => STORES.get('wallets');

beforeEach(() => {
  STORES.clear();
  STORES.set('wallets', new Map());
  STORES.set('multisigDescriptors', new Map());
  TRANSACTIONS.length = 0;
  failNextCommit = null;
});

test('a new PIN needs 4-12 digits and a new password 6-128 characters', () => {
  assert.equal(meetsCredentialPolicy('1234'), true);
  assert.equal(meetsCredentialPolicy('123'), false);
  assert.equal(meetsCredentialPolicy('abcdef'), true);
  assert.equal(meetsCredentialPolicy('abc12'), false);
  assert.equal(meetsCredentialPolicy('a'.repeat(128)), true);
  assert.equal(meetsCredentialPolicy('a'.repeat(129)), false);
  assert.equal(requireMatchingCredentials('1234', '1234'), '1234');
  assert.throws(() => requireMatchingCredentials('', ''), /Enter a PIN or password/);
  assert.throws(() => requireMatchingCredentials('abcdef', 'abcdeg'), /do not match/);
  assert.throws(() => requireMatchingCredentials('abc', 'abc'), /at least 4 digits or a password of at least 6/);
});

test('saving replaces the entry for the same wallet identity', async () => {
  const first = await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' });
  const other = await storage.saveEncryptedWallet({ name: 'B', ciphertext: [2], fingerprint: 'f2', kind: 'mnemonic' });
  const replaced = await storage.saveEncryptedWallet({ name: 'A2', ciphertext: [3], fingerprint: 'f1', kind: 'mnemonic' });
  assert.equal(replaced, first);
  const { wallets } = await storage.loadEncryptedWallet();
  assert.deepEqual(wallets.map(wallet => [wallet.id, wallet.name, [...wallet.ciphertext]]),
    [[first, 'A2', [3]], [other, 'B', [2]]]);
});

test('a save the browser fails to commit is an error, not a saved wallet', async () => {
  await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' });
  failNextCommit = new DOMException('The quota has been exceeded.', 'QuotaExceededError');
  await assert.rejects(
    storage.saveEncryptedWallet({ name: 'B', ciphertext: [2], fingerprint: 'f2', kind: 'mnemonic' }),
    /quota has been exceeded/,
  );
  const { wallets } = await storage.loadEncryptedWallet();
  assert.deepEqual(wallets.map(wallet => wallet.fingerprint), ['f1']);
});

test('wallet writes ask the browser to flush them to disk before reporting them saved', async () => {
  await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' });
  assert.deepEqual(TRANSACTIONS.filter(tx => tx.mode === 'readwrite').map(tx => tx.durability), ['strict']);
});

async function withStorageManager(storageManager, run) {
  const original = Object.getOwnPropertyDescriptor(globalThis, 'navigator');
  Object.defineProperty(globalThis, 'navigator', { value: { storage: storageManager }, configurable: true });
  try {
    await run();
  } finally {
    if (original) Object.defineProperty(globalThis, 'navigator', original);
    else delete globalThis.navigator;
  }
}

test('saving a wallet asks the browser to keep its storage from automatic clearing', async () => {
  let requests = 0;
  await withStorageManager({ persist: async () => { requests += 1; return true; } }, () =>
    storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' }));
  assert.equal(requests, 1);
});

test('a save stands when the browser refuses persistent storage', async () => {
  const refused = () => Promise.reject(new DOMException('Persistent storage was denied.', 'NotAllowedError'));
  await withStorageManager({ persist: refused }, () =>
    storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' }));
  const { wallets } = await storage.loadEncryptedWallet();
  assert.deepEqual(wallets.map(wallet => wallet.fingerprint), ['f1']);
});

test('a save does not wait for the user to answer a persistent-storage prompt', { timeout: 5000 }, async () => {
  await withStorageManager({ persist: () => new Promise(() => {}) }, () =>
    storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' }));
  const { wallets } = await storage.loadEncryptedWallet();
  assert.deepEqual(wallets.map(wallet => wallet.fingerprint), ['f1']);
});

test('deleting a wallet erases only that identity from browser storage', async () => {
  await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' });
  await storage.saveEncryptedWallet({ name: 'B', ciphertext: [2], fingerprint: 'f2', kind: 'mnemonic' });
  assert.equal(await storage.deleteSavedWalletIdentity({ fingerprint: 'f1', kind: 'xprv' }), 0);
  assert.equal(await storage.deleteSavedWalletIdentity({ fingerprint: '', kind: '' }), 0);
  assert.equal(await storage.deleteSavedWalletIdentity({ fingerprint: 'f1', kind: 'mnemonic' }), 1);
  const { wallets } = await storage.loadEncryptedWallet();
  assert.deepEqual(wallets.map(wallet => wallet.fingerprint), ['f2']);
  await storage.deleteEncryptedWallet();
  assert.equal(await storage.loadEncryptedWallet(), null);
});

test('records from retired storage schemas are not read', async () => {
  await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1' });
  for (const legacy of [
    { schema: 1, ciphertext: [9], walletName: 'Old', savedAt: 1 },
    { schema: 2, wallets: [{ ciphertext: [9] }], savedAt: 1 },
  ]) {
    walletRows().set(ACTIVE, legacy);
    assert.equal(await storage.loadEncryptedWallet(), null);
  }
});

// A stand-in for the Vault's wasm exports that records each call in order.
function fakeVault({ approve = () => '[]', load = () => {}, record = [7, 7] } = {}) {
  const calls = [];
  const exports = {
    kaskold_vault_load_input_claims: saved => { calls.push(['load', [...saved]]); load(saved); },
    kaskold_vault_approve: nowUnix => { calls.push(['approve', nowUnix]); return approve(); },
    kaskold_vault_input_claims: () => { calls.push(['record']); return new Uint8Array(record); },
    kaskold_vault_reject: () => { calls.push(['reject']); },
  };
  return { calls, api: name => exports[name] };
}

test('an approval resolves only once the record of its input amounts is saved', async () => {
  const vault = fakeVault({ approve: () => '["frame"]', record: [1, 2, 3] });
  assert.equal(await claims.approveRecordingInputClaims(vault.api, 42), '["frame"]');
  assert.deepEqual(vault.calls, [['approve', 42], ['record']]);
  assert.deepEqual([...await storage.loadInputClaims()], [1, 2, 3]);
  assert.deepEqual(TRANSACTIONS.filter(tx => tx.mode === 'readwrite').map(tx => tx.durability), ['strict']);
});

test('an approval starts from the saved record, so signings in another tab count', async () => {
  await storage.saveInputClaims([9, 9]);
  const vault = fakeVault();
  await claims.approveRecordingInputClaims(vault.api, 1);
  assert.deepEqual(vault.calls, [['load', [9, 9]], ['approve', 1], ['record']]);
});

test('a saved record no Vault could have written does not block an approval', async () => {
  await storage.saveInputClaims([1]);
  const vault = fakeVault({ load: () => { throw new Error('InvalidInputClaims'); }, record: [5] });
  await claims.approveRecordingInputClaims(vault.api, 1);
  assert.deepEqual([...await storage.loadInputClaims()], [5]);
});

test('a record the browser fails to save withholds the signature', async () => {
  const vault = fakeVault();
  failNextCommit = new Error('QuotaExceededError');
  await assert.rejects(claims.approveRecordingInputClaims(vault.api, 1), { message: claims.RECORD_UNAVAILABLE });
  assert.deepEqual(vault.calls, [['approve', 1], ['record'], ['reject']]);
  assert.equal(await storage.loadInputClaims(), null);
});

test('a record the browser cannot read stops the approval before it signs', async () => {
  const vault = fakeVault();
  const working = globalThis.indexedDB;
  globalThis.indexedDB = {
    open: () => {
      const pending = {};
      queueMicrotask(() => pending.onerror?.());
      return pending;
    },
  };
  try {
    await assert.rejects(claims.approveRecordingInputClaims(vault.api, 1), { message: claims.RECORD_UNAVAILABLE });
  } finally {
    globalThis.indexedDB = working;
  }
  assert.deepEqual(vault.calls, []);
});

test('a refused contradicting amount explains the risk; other failures keep their text', () => {
  assert.equal(
    claims.approvalFailureMessage('KasKold Vault error: Custody(InputClaimConflict(ClaimConflict { input_index: 0 }))'),
    claims.INPUT_CLAIM_CONFLICT,
  );
  assert.equal(claims.approvalFailureMessage(new Error('Locked')), 'Error: Locked');
});

test('erasing saved wallets keeps the record of signed amounts', async () => {
  await storage.saveEncryptedWallet({ name: 'A', ciphertext: [1], fingerprint: 'f1', kind: 'mnemonic' });
  await storage.saveInputClaims([4]);
  await storage.deleteEncryptedWallet();
  assert.equal(await storage.loadEncryptedWallet(), null);
  assert.deepEqual([...await storage.loadInputClaims()], [4]);
});
