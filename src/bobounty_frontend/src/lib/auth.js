import { writable, get } from 'svelte/store';
import { AuthClient } from '@icp-sdk/auth/client';
import { Ed25519KeyIdentity } from '@icp-sdk/core/identity';
import { HttpAgent } from '@icp-sdk/core/agent';
import { createActor, canisterId } from 'declarations/bobounty_backend';
import { building } from '$app/environment';
import { startBalancePolling, stopBalancePolling } from './wallet.js';

export const isAuthenticated = writable(false);
export const principal = writable(null);
export const authClient = writable(null);
export const actor = writable(null);
export const httpAgent = writable(null);
export const authMethod = writable(null); // 'ii' | 'nfid' | 'mnemonic' | 'dev'
export const hasSessionPassword = writable(false);
export const needsPasswordSetup = writable(false);
export const isUnlocked = writable(false); // true only after password verified
export const hasSavedSession = writable(false); // true if there's a saved identity to unlock

// Pending registration data — set by Auth.svelte before identity is created,
// consumed by +page.svelte ensureProfile() once the actor is ready.
// This prevents a race between ensureProfile (auto-create) and Auth.svelte (real data).
export const pendingRegistration = writable(null); // { nickname, bio, avatarBytes, promoCode } | null

const buildingOrTesting = building || process.env.NODE_ENV === 'test';

let iiUrl;
let nfidUrl;
if (process.env.DFX_NETWORK === 'local') {
  iiUrl = null; // resolved at runtime in loginWith()
  nfidUrl = null;
} else {
  iiUrl = 'https://identity.ic0.app';
  nfidUrl = 'https://nfid.one/authenticate/?applicationName=BoBounty#authorize';
}

// ============================================================
// Init — check for saved session
// ============================================================

export async function initAuth() {
  if (buildingOrTesting) return;

  // Check for saved mnemonic-derived identity — DON'T auto-login, require password
  const savedIdentity = localStorage.getItem('bobounty_identity');
  if (savedIdentity) {
    hasSavedSession.set(true);
    // Don't setIdentity — wait for unlock
    return;
  }

  // Check AuthClient (II / NFID)
  const client = await AuthClient.create();
  authClient.set(client);

  if (await client.isAuthenticated()) {
    const savedMethod = localStorage.getItem('bobounty_auth_method') || 'ii';
    // If user has set a password, require it before unlocking
    if (isPasswordSet()) {
      hasSavedSession.set(true);
      // Store that this is an II/NFID session waiting for unlock
      sessionStorage.setItem('bobounty_pending_ii', 'true');
      // Don't auto-login — wait for password unlock
    } else {
      await handleAuthenticated(client, savedMethod);
      isUnlocked.set(true);
      // Prompt password setup only if not already set
      if (!isPasswordSet()) needsPasswordSetup.set(true);
    }
  }
}

/// Unlock with password — verifies password then loads identity
export async function unlockWithPassword(password) {
  // Verify password against stored hash
  const storedHash = localStorage.getItem('bobounty_pwd_hash');
  if (storedHash) {
    const hash = await hashPassword(password);
    if (hash !== storedHash) return false;
  } else {
    // No password set yet — try decrypting mnemonic to verify
    const encrypted = localStorage.getItem('bobounty_encrypted_mnemonic');
    if (encrypted) {
      try {
        await decryptData(encrypted, password);
      } catch {
        return false;
      }
    }
    const hash = await hashPassword(password);
    localStorage.setItem('bobounty_pwd_hash', hash);
  }

  // Check if this is an II/NFID session waiting for unlock
  const pendingII = sessionStorage.getItem('bobounty_pending_ii');
  if (pendingII) {
    sessionStorage.removeItem('bobounty_pending_ii');
    const client = get(authClient) || await AuthClient.create();
    authClient.set(client);
    if (await client.isAuthenticated()) {
      const savedMethod = localStorage.getItem('bobounty_auth_method') || 'ii';
      await handleAuthenticated(client, savedMethod);
      hasSessionPassword.set(true);
      isUnlocked.set(true);
      return true;
    }
    return false;
  }

  // Mnemonic identity unlock
  const savedIdentity = localStorage.getItem('bobounty_identity');
  if (!savedIdentity) return false;

  try {
    const identity = Ed25519KeyIdentity.fromJSON(savedIdentity);
    await setIdentity(identity, 'mnemonic');
    hasSessionPassword.set(true);
    isUnlocked.set(true);
    return true;
  } catch {
    return false;
  }
}

// ============================================================
// Set identity from any source
// ============================================================

async function setIdentity(identity, method) {
  const p = identity.getPrincipal();

  const host = process.env.DFX_NETWORK === 'local'
    ? window.location.origin
    : 'https://ic0.app';

  const agent = new HttpAgent({ identity, host });

  if (process.env.DFX_NETWORK !== 'ic') {
    await agent.fetchRootKey();
  }

  const act = createActor(canisterId, { agent });

  principal.set(p.toText());
  actor.set(act);
  httpAgent.set(agent);
  authMethod.set(method);
  isAuthenticated.set(true);  // LAST — this is the trigger for all subscribers
  startBalancePolling();
}

async function handleAuthenticated(client, method = 'ii') {
  const identity = client.getIdentity();
  await setIdentity(identity, method);
}

// ============================================================
// Internet Identity / NFID login
// ============================================================

async function loginWith(provider) {
  let client = get(authClient);

  if (!client) {
    client = await AuthClient.create();
    authClient.set(client);
  }

  let url = provider === 'nfid' ? nfidUrl : iiUrl;
  // On local, resolve II URL at runtime to pick up the correct port
  if (!url && process.env.DFX_NETWORK === 'local') {
    const port = window.location.port || '8000';
    url = `http://${process.env.CANISTER_ID_INTERNET_IDENTITY}.localhost:${port}`;
  }

  await new Promise((resolve, reject) => {
    client.login({
      identityProvider: url,
      maxTimeToLive: BigInt(8) * BigInt(3_600_000_000_000),
      onSuccess: resolve,
      onError: (err) => reject(new Error(err || 'Authentication failed')),
      windowOpenerFeatures:
        `left=${window.screen.width / 2 - 250},top=${window.screen.height / 2 - 350},toolbar=0,location=0,menubar=0,width=500,height=700`,
    });
  });

  const method = provider === 'nfid' ? 'nfid' : 'ii';
  await handleAuthenticated(client, method);
  localStorage.setItem('bobounty_auth_method', method);
  isUnlocked.set(true);
  // Prompt password setup if not set yet
  if (!isPasswordSet()) {
    needsPasswordSetup.set(true);
  }
}

export async function login() {
  await loginWith('ii');
}

export async function loginWithGoogle() {
  await loginWith('nfid');
}

// ============================================================
// Mnemonic Phrase login (BIP39-compatible wordlist)
// ============================================================

// BIP39 english wordlist (2048 words) — loaded lazily
let _wordlist = null;
async function loadWordlist() {
  if (_wordlist) return _wordlist;
  // Fetch the standard BIP39 english wordlist
  const mod = await import('./bip39-wordlist.js');
  _wordlist = mod.default;
  return _wordlist;
}

async function mnemonicToSeed(mnemonic) {
  const enc = new TextEncoder();
  const normalized = mnemonic.trim().toLowerCase().replace(/\s+/g, ' ');
  // PBKDF2 with "mnemonic" as salt (BIP39 standard)
  const keyMaterial = await crypto.subtle.importKey(
    'raw',
    enc.encode(normalized),
    'PBKDF2',
    false,
    ['deriveBits']
  );
  const seedBuffer = await crypto.subtle.deriveBits(
    {
      name: 'PBKDF2',
      salt: enc.encode('mnemonic'),
      iterations: 2048,
      hash: 'SHA-512',
    },
    keyMaterial,
    256
  );
  return new Uint8Array(seedBuffer);
}

export async function generateMnemonic() {
  const wordlist = await loadWordlist();
  // Generate 128 bits of entropy for 12 words
  const entropy = new Uint8Array(16);
  crypto.getRandomValues(entropy);

  // Calculate checksum (first 4 bits of SHA-256)
  const hashBuffer = await crypto.subtle.digest('SHA-256', entropy);
  const hashBits = new Uint8Array(hashBuffer);
  const checksumBits = hashBits[0] >> 4; // 4 bits for 128-bit entropy

  // Convert entropy + checksum to 11-bit groups
  let bits = '';
  for (const byte of entropy) bits += byte.toString(2).padStart(8, '0');
  bits += checksumBits.toString(2).padStart(4, '0');

  const words = [];
  for (let i = 0; i < 12; i++) {
    const idx = parseInt(bits.slice(i * 11, (i + 1) * 11), 2);
    words.push(wordlist[idx]);
  }
  return words.join(' ');
}

export async function validateMnemonic(mnemonic) {
  const wordlist = await loadWordlist();
  const words = mnemonic.trim().toLowerCase().replace(/\s+/g, ' ').split(' ');
  if (words.length !== 12) return false;
  return words.every(w => wordlist.includes(w));
}

export async function loginWithMnemonic(mnemonic) {
  const seed = await mnemonicToSeed(mnemonic);
  const identity = Ed25519KeyIdentity.generate(seed);

  // Save identity for session persistence
  localStorage.setItem('bobounty_identity', JSON.stringify(identity.toJSON()));
  localStorage.removeItem('bobounty_email');

  // Store mnemonic temporarily so password setup can encrypt it
  sessionStorage.setItem('bobounty_pending_mnemonic', mnemonic.trim().toLowerCase().replace(/\s+/g, ' '));

  await setIdentity(identity, 'mnemonic');
  // Trigger password setup only if not already set
  if (!isPasswordSet()) needsPasswordSetup.set(true);
}

// ============================================================
// Logout
// ============================================================

export async function logout() {
  localStorage.removeItem('bobounty_identity');
  localStorage.removeItem('bobounty_auth_method');
  localStorage.removeItem('bobounty_pwd_hash');
  localStorage.removeItem('bobounty_encrypted_mnemonic');
  sessionStorage.removeItem('bobounty_pending_ii');

  const client = get(authClient);
  if (client) {
    await client.logout();
  }

  stopBalancePolling();
  isAuthenticated.set(false);
  principal.set(null);
  actor.set(null);
  httpAgent.set(null);
  authMethod.set(null);
  hasSessionPassword.set(false);
  needsPasswordSetup.set(false);
  isUnlocked.set(false);
  hasSavedSession.set(false);
}

// ============================================================
// Re-authenticate (confirm identity for sensitive actions)
// ============================================================

/**
 * Re-authenticate via Internet Identity / NFID.
 * Opens the II popup; resolves `true` if the same principal logs in, `false` otherwise.
 */
export async function reauthenticate() {
  const method = get(authMethod);
  const currentPrincipal = get(principal);
  if (!currentPrincipal) return false;

  // For dev identities, always pass
  if (method === 'dev') return true;

  // For mnemonic, fall back to password
  if (method === 'mnemonic') return null; // caller should use password

  let client = get(authClient);
  if (!client) {
    client = await AuthClient.create();
    authClient.set(client);
  }

  const provider = method === 'nfid' ? 'nfid' : 'ii';
  let url = provider === 'nfid' ? nfidUrl : iiUrl;
  if (!url && process.env.DFX_NETWORK === 'local') {
    const port = window.location.port || '8000';
    url = `http://${process.env.CANISTER_ID_INTERNET_IDENTITY}.localhost:${port}`;
  }

  try {
    await new Promise((resolve, reject) => {
      client.login({
        identityProvider: url,
        maxTimeToLive: BigInt(5) * BigInt(60_000_000_000), // 5 min
        onSuccess: resolve,
        onError: (err) => reject(new Error(err || 'Re-authentication failed')),
        windowOpenerFeatures:
          `left=${window.screen.width / 2 - 250},top=${window.screen.height / 2 - 350},toolbar=0,location=0,menubar=0,width=500,height=700`,
      });
    });

    const identity = client.getIdentity();
    const newPrincipal = identity.getPrincipal().toText();
    return newPrincipal === currentPrincipal;
  } catch {
    return false;
  }
}

// ============================================================
// Session Password System
// ============================================================

async function hashPassword(password) {
  const enc = new TextEncoder();
  const hash = await crypto.subtle.digest('SHA-256', enc.encode(password));
  return Array.from(new Uint8Array(hash)).map(b => b.toString(16).padStart(2, '0')).join('');
}

async function deriveKey(password, salt) {
  const enc = new TextEncoder();
  const keyMaterial = await crypto.subtle.importKey('raw', enc.encode(password), 'PBKDF2', false, ['deriveKey']);
  return crypto.subtle.deriveKey(
    { name: 'PBKDF2', salt: enc.encode(salt), iterations: 100000, hash: 'SHA-256' },
    keyMaterial,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt', 'decrypt']
  );
}

async function encryptData(data, password) {
  const salt = 'bobounty-mnemonic-salt';
  const key = await deriveKey(password, salt);
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const enc = new TextEncoder();
  const encrypted = await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, key, enc.encode(data));
  // Store as: iv (hex) + ':' + ciphertext (hex)
  const ivHex = Array.from(iv).map(b => b.toString(16).padStart(2, '0')).join('');
  const ctHex = Array.from(new Uint8Array(encrypted)).map(b => b.toString(16).padStart(2, '0')).join('');
  return ivHex + ':' + ctHex;
}

async function decryptData(encryptedStr, password) {
  const salt = 'bobounty-mnemonic-salt';
  const key = await deriveKey(password, salt);
  const [ivHex, ctHex] = encryptedStr.split(':');
  const iv = new Uint8Array(ivHex.match(/.{2}/g).map(b => parseInt(b, 16)));
  const ct = new Uint8Array(ctHex.match(/.{2}/g).map(b => parseInt(b, 16)));
  const decrypted = await crypto.subtle.decrypt({ name: 'AES-GCM', iv }, key, ct);
  return new TextDecoder().decode(decrypted);
}

export async function setSessionPassword(password) {
  const hash = await hashPassword(password);
  localStorage.setItem('bobounty_pwd_hash', hash);
  hasSessionPassword.set(true);
  needsPasswordSetup.set(false);
}

export async function verifySessionPassword(password) {
  const stored = localStorage.getItem('bobounty_pwd_hash');
  if (!stored) return false;
  const hash = await hashPassword(password);
  return hash === stored;
}

export function isPasswordSet() {
  return !!localStorage.getItem('bobounty_pwd_hash');
}

// Store mnemonic encrypted with password
export async function saveEncryptedMnemonic(mnemonic, password) {
  const encrypted = await encryptData(mnemonic, password);
  localStorage.setItem('bobounty_encrypted_mnemonic', encrypted);
}

// Retrieve mnemonic (requires password)
export async function getEncryptedMnemonic(password) {
  const encrypted = localStorage.getItem('bobounty_encrypted_mnemonic');
  if (!encrypted) return null;
  try {
    return await decryptData(encrypted, password);
  } catch {
    return null; // wrong password
  }
}

// ============================================================
// Dev: Deterministic identity switching (local only)
// ============================================================

export async function switchToDevIdentity(seed) {
  const enc = new TextEncoder();
  const hashBuf = await crypto.subtle.digest('SHA-256', enc.encode(seed));
  const seedBytes = new Uint8Array(hashBuf);
  const identity = Ed25519KeyIdentity.generate(seedBytes);
  await setIdentity(identity, 'dev');
  isUnlocked.set(true); // dev identities don't need password
  return identity.getPrincipal().toText();
}
