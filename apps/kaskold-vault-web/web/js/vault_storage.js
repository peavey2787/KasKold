const DATABASE = 'KasKoldVaultEncryptedStore';
const VERSION = 2;
const STORE = 'wallets';
const DESCRIPTOR_STORE = 'multisigDescriptors';
const ACTIVE = 'active';
const INPUT_CLAIMS = 'inputClaims';

function database() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DATABASE, VERSION);
    request.onupgradeneeded = () => {
      if (!request.result.objectStoreNames.contains(STORE)) request.result.createObjectStore(STORE);
      if (!request.result.objectStoreNames.contains(DESCRIPTOR_STORE)) request.result.createObjectStore(DESCRIPTOR_STORE);
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error || new Error('Encrypted browser storage is unavailable.'));
  });
}

// A write counts only once its transaction commits, flushed to disk first
// (strict durability). A failed request, or a quota or disk error at commit,
// aborts the transaction and rejects, so a wallet is never reported saved
// when it was not.
async function transaction(mode, operation, storeName = STORE) {
  const db = await database();
  try {
    return await new Promise((resolve, reject) => {
      const tx = db.transaction(storeName, mode, { durability: 'strict' });
      const request = operation(tx.objectStore(storeName));
      tx.oncomplete = () => resolve(request.result);
      tx.onabort = () => reject(tx.error || request.error || new Error('Encrypted browser storage operation failed.'));
    });
  } finally { db.close(); }
}

function walletId() {
  const browserCrypto = globalThis.crypto;
  if (!browserCrypto?.getRandomValues) throw new Error('Secure browser randomness is unavailable.');
  if (typeof browserCrypto.randomUUID === 'function') return `wallet-${browserCrypto.randomUUID()}`;
  const bytes = new Uint8Array(16);
  browserCrypto.getRandomValues(bytes);
  return `wallet-${Array.from(bytes, byte => byte.toString(16).padStart(2, '0')).join('')}`;
}

function normalizedWallet(wallet, fallbackId, savedAt) {
  if (!wallet?.ciphertext) return null;
  return {
    id: String(wallet.id || fallbackId),
    name: String(wallet.name || 'Wallet'),
    ciphertext: wallet.ciphertext,
    fingerprint: wallet.fingerprint ? String(wallet.fingerprint) : '',
    kind: wallet.kind ? String(wallet.kind) : '',
    savedAt: Number(wallet.savedAt) || savedAt,
  };
}

function normalizeRecord(record) {
  if (record?.schema !== 3 || !Array.isArray(record.wallets)) return null;
  const savedAt = Number(record.savedAt) || 0;
  const wallets = record.wallets
    .map((wallet, index) => normalizedWallet(wallet, `saved-${savedAt}-${index}`, savedAt))
    .filter(Boolean);
  return { schema: 3, wallets, savedAt };
}

function identityMatches(saved, fingerprint, kind) {
  return Boolean(fingerprint) && saved.fingerprint === fingerprint && (!kind || !saved.kind || saved.kind === kind);
}

async function writeRecord(record) {
  await transaction('readwrite', store => store.put(record, ACTIVE));
}

function walletIdentityFields(wallet) {
  const fingerprint = wallet.fingerprint ? String(wallet.fingerprint) : '';
  const kind = wallet.kind ? String(wallet.kind) : '';
  return { fingerprint, kind };
}

function buildSavedWalletEntry(wallet, previous, identity, savedAt) {
  return {
    id: previous?.id || walletId(),
    name: String(wallet.name || previous?.name || 'Wallet'),
    ciphertext: new Uint8Array(wallet.ciphertext),
    fingerprint: identity.fingerprint,
    kind: identity.kind,
    savedAt,
  };
}

function upsertWalletEntry(wallets, entry, matchingIndex) {
  if (matchingIndex >= 0) wallets[matchingIndex] = entry;
  else wallets.push(entry);
}

export async function saveEncryptedWallet(wallet) {
  if (!wallet?.ciphertext) throw new Error('No encrypted wallet is available to save.');
  const current = await loadEncryptedWallet();
  const wallets = current?.wallets ? [...current.wallets] : [];
  const identity = walletIdentityFields(wallet);
  const matchingIndex = wallets.findIndex(saved => identityMatches(saved, identity.fingerprint, identity.kind));
  const previous = matchingIndex >= 0 ? wallets[matchingIndex] : null;
  const savedAt = Date.now();
  const entry = buildSavedWalletEntry(wallet, previous, identity, savedAt);
  upsertWalletEntry(wallets, entry, matchingIndex);
  await writeRecord({ schema: 3, wallets, savedAt });
  requestPersistentStorage();
  return entry.id;
}

// A browser may clear a site's storage on its own, when the disk runs low for
// example, unless the site holds persistent storage, so ask for it once a
// wallet is saved. The browser may grant it, refuse, or ask the user first;
// the save neither waits on nor depends on the answer, and the recovery words
// remain the backup either way.
function requestPersistentStorage() {
  const storageManager = globalThis.navigator?.storage;
  if (typeof storageManager?.persist !== 'function') return;
  storageManager.persist().catch(() => false);
}

export async function loadEncryptedWallet() {
  return normalizeRecord(await transaction('readonly', store => store.get(ACTIVE)));
}

export async function updateEncryptedWalletIdentity(id, identity) {
  const current = await loadEncryptedWallet();
  if (!current?.wallets?.length) return;
  const index = current.wallets.findIndex(wallet => wallet.id === id);
  if (index < 0) return;
  const wallet = current.wallets[index];
  current.wallets[index] = {
    ...wallet,
    name: identity?.name ? String(identity.name) : wallet.name,
    fingerprint: identity?.fingerprint ? String(identity.fingerprint) : wallet.fingerprint,
    kind: identity?.kind ? String(identity.kind) : wallet.kind,
  };
  await writeRecord({ schema: 3, wallets: current.wallets, savedAt: Date.now() });
}

// Erase every saved ciphertext for one wallet identity; returns how many were removed.
export async function deleteSavedWalletIdentity(identity) {
  const fingerprint = identity?.fingerprint ? String(identity.fingerprint) : '';
  const kind = identity?.kind ? String(identity.kind) : '';
  const current = await loadEncryptedWallet();
  const wallets = current?.wallets || [];
  const remaining = wallets.filter(saved => !identityMatches(saved, fingerprint, kind));
  if (remaining.length === wallets.length) return 0;
  await writeRecord({ schema: 3, wallets: remaining, savedAt: Date.now() });
  return wallets.length - remaining.length;
}

export async function deleteEncryptedWallet() {
  await transaction('readwrite', store => store.delete(ACTIVE));
}

// The Vault's record of the input amounts it signed under (see
// workflows/vault_input_claims.js) shares the wallet store under its own key,
// so adding it needed no schema upgrade that could lock an older Vault build
// out of saved wallets. It holds only tags keyed by each wallet's secret, and
// erasing saved wallets keeps it: a wallet restored later still refuses an
// amount that contradicts one it signed.
export async function loadInputClaims() {
  const saved = await transaction('readonly', store => store.get(INPUT_CLAIMS));
  return saved instanceof Uint8Array ? saved : null;
}

export async function saveInputClaims(encoded) {
  await transaction('readwrite', store => store.put(new Uint8Array(encoded), INPUT_CLAIMS));
}

export async function saveMultisigDescriptor(ownerKpub, record) {
  if (!ownerKpub || !record?.descriptor) throw new Error('Descriptor ownership metadata is incomplete.');
  const key = `${ownerKpub}\n${record.descriptor}`;
  const value = {
    ownerKpub,
    descriptor: record.descriptor,
    address: record.address || '',
    network: record.network || 'mainnet',
    chain: Number(record.chain) || 0,
    index: Number(record.index) || 0,
    savedAt: Date.now(),
  };
  await transaction('readwrite', store => store.put(value, key), DESCRIPTOR_STORE);
}

export async function listMultisigDescriptors(ownerKpub) {
  if (!ownerKpub) return [];
  const records = await transaction('readonly', store => store.getAll(), DESCRIPTOR_STORE);
  return (records || []).filter(record => record?.ownerKpub === ownerKpub);
}

export async function deleteMultisigDescriptor(ownerKpub, descriptor) {
  if (!ownerKpub || !descriptor) return;
  const key = `${ownerKpub}\n${descriptor}`;
  await transaction('readwrite', store => store.delete(key), DESCRIPTOR_STORE);
}
