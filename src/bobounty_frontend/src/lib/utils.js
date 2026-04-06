import { Principal } from '@icp-sdk/core/principal';
import { writable, derived, get } from 'svelte/store';
import { TOKENS } from './tokens.js';

// Copy text to clipboard with fallback for non-secure contexts.
// Returns true on success, false on failure.
export async function copyToClipboard(text) {
  if (typeof text !== 'string') text = String(text ?? '');
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {}
  // Fallback: hidden textarea + execCommand
  try {
    const ta = document.createElement('textarea');
    ta.value = text;
    ta.setAttribute('readonly', '');
    ta.style.position = 'fixed';
    ta.style.top = '0';
    ta.style.left = '0';
    ta.style.opacity = '0';
    document.body.appendChild(ta);
    ta.focus();
    ta.select();
    ta.setSelectionRange(0, text.length);
    const ok = document.execCommand('copy');
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}

// ── Fiat Currency Preference ──

export const FIAT_CURRENCIES = {
  usd: { code: 'USD', symbol: '$', name: 'US Dollar', locale: 'en-US' },
  eur: { code: 'EUR', symbol: '€', name: 'Euro', locale: 'de-DE' },
  gbp: { code: 'GBP', symbol: '£', name: 'British Pound', locale: 'en-GB' },
  cny: { code: 'CNY', symbol: '¥', name: 'Chinese Yuan', locale: 'zh-CN' },
  jpy: { code: 'JPY', symbol: '¥', name: 'Japanese Yen', locale: 'ja-JP' },
  ils: { code: 'ILS', symbol: '₪', name: 'Israeli Shekel', locale: 'he-IL' },
  rub: { code: 'RUB', symbol: '₽', name: 'Russian Ruble', locale: 'ru-RU' },
  krw: { code: 'KRW', symbol: '₩', name: 'South Korean Won', locale: 'ko-KR' },
  inr: { code: 'INR', symbol: '₹', name: 'Indian Rupee', locale: 'en-IN' },
  brl: { code: 'BRL', symbol: 'R$', name: 'Brazilian Real', locale: 'pt-BR' },
  try: { code: 'TRY', symbol: '₺', name: 'Turkish Lira', locale: 'tr-TR' },
  aud: { code: 'AUD', symbol: 'A$', name: 'Australian Dollar', locale: 'en-AU' },
  cad: { code: 'CAD', symbol: 'C$', name: 'Canadian Dollar', locale: 'en-CA' },
  chf: { code: 'CHF', symbol: 'Fr', name: 'Swiss Franc', locale: 'de-CH' },
};

const validFiats = Object.keys(FIAT_CURRENCIES);
const rawFiat = (typeof localStorage !== 'undefined' && localStorage.getItem('bobounty_fiat')) || 'usd';
const storedFiat = validFiats.includes(rawFiat) ? rawFiat : 'usd';
export const fiatCurrency = writable(storedFiat);
fiatCurrency.subscribe(v => {
  if (typeof localStorage !== 'undefined') localStorage.setItem('bobounty_fiat', v);
});

/**
 * Convert any principal representation to a string.
 */
export function principalToString(p) {
  if (!p) return "";
  if (typeof p === 'string') return p;
  if (p.toText) return p.toText();
  return String(p);
}

/**
 * Shorten a principal for display: "abc12...xyz"
 */
export function shortPrincipal(p) {
  const s = principalToString(p);
  if (s.length <= 16) return s;
  return s.slice(0, 8) + "..." + s.slice(-5);
}

/**
 * Convert a string principal to a Principal object.
 * If already a Principal object, returns as-is.
 */
export function toPrincipal(p) {
  if (!p) return null;
  if (typeof p !== 'string') return p;
  try { return Principal.fromText(p); } catch (_) { return null; }
}

/**
 * Format e8s (nat64) to ICP string with 2 decimals. (backward compat)
 */
export function formatICP(e8s) {
  return (Number(e8s) / 1e8).toFixed(2);
}

// ── Multi-Token Price Store (CoinGecko) ──

// Map of token prices: { ICP: 2.22, ckBTC: 65000, ckETH: 3500, ckUSDT: 1.0 }
export const tokenPrices = writable({});
// Map of 24h changes: { ICP: -4.8, ckBTC: 1.2, ... }
export const tokenPriceChanges = writable({});
export const priceLoading = writable(false);

// Backward compat: single ICP price
export const icpPrice = derived(tokenPrices, $p => $p.ICP ?? null);
export const icpPriceChange = derived(tokenPriceChanges, $p => $p.ICP ?? null);

let lastFetch = 0;
const CACHE_MS = 60_000;

// Build coingeckoId -> tokenKey mapping
const coingeckoToToken = {};
for (const [key, cfg] of Object.entries(TOKENS)) {
  coingeckoToToken[cfg.coingeckoId] = key;
}

let lastFiatUsed = '';

export async function fetchTokenPrices() {
  const now = Date.now();
  const fiat = get(fiatCurrency);
  const cacheValid = now - lastFetch < CACHE_MS && Object.keys(get(tokenPrices)).length > 0 && fiat === lastFiatUsed;
  if (cacheValid) return get(tokenPrices);

  priceLoading.set(true);
  try {
    const ids = Object.values(TOKENS).map(t => t.coingeckoId).join(',');
    const res = await fetch(
      `https://api.coingecko.com/api/v3/simple/price?ids=${ids}&vs_currencies=${fiat}&include_24hr_change=true`
    );
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();

    const prices = {};
    const changes = {};
    for (const [cgId, vals] of Object.entries(data)) {
      const tokenKey = coingeckoToToken[cgId];
      if (tokenKey) {
        prices[tokenKey] = vals[fiat] ?? null;
        changes[tokenKey] = vals[`${fiat}_24h_change`] ?? null;
      }
    }
    tokenPrices.set(prices);
    tokenPriceChanges.set(changes);
    lastFetch = now;
    lastFiatUsed = fiat;
    return prices;
  } catch (e) {
    console.warn('Failed to fetch token prices:', e);
    return get(tokenPrices);
  } finally {
    priceLoading.set(false);
  }
}

// Re-fetch when currency changes
fiatCurrency.subscribe(() => {
  lastFetch = 0; // invalidate cache
  fetchTokenPrices();
});

// Backward compat wrapper
export async function fetchICPPrice() {
  const prices = await fetchTokenPrices();
  return prices.ICP ?? null;
}

/** Get current fiat formatting info */
function fiatInfo() {
  const key = get(fiatCurrency);
  return FIAT_CURRENCIES[key] || FIAT_CURRENCIES.usd;
}

function formatFiat(value) {
  const fi = fiatInfo();
  if (value < 0.01 && value > 0) return `<${fi.symbol}0.01`;
  return fi.symbol + value.toLocaleString(fi.locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

/** Get the fiat code suffix (e.g. "USD", "EUR") for display */
export function fiatCode() {
  return fiatInfo().code;
}

/**
 * Convert raw amount (smallest unit) to fiat string for any token.
 */
export function tokenAmountToFiat(raw, tokenId, prices) {
  const token = TOKENS[tokenId] || TOKENS.ICP;
  const price = prices?.[tokenId];
  if (price == null) return null;
  const human = Number(raw) / Math.pow(10, token.decimals);
  return formatFiat(human * price);
}

/**
 * Convert human-readable token amount to fiat string.
 */
export function humanAmountToFiat(amount, tokenId, prices) {
  const price = prices?.[tokenId];
  if (price == null) return null;
  return formatFiat(Number(amount) * price);
}

// Backward compat aliases
export const tokenAmountToUsd = tokenAmountToFiat;
export const humanAmountToUsd = humanAmountToFiat;

export function e8sToUsd(e8s, price) {
  if (price == null) return null;
  return formatFiat((Number(e8s) / 1e8) * price);
}

export function icpToUsd(icpAmount, price) {
  if (price == null) return null;
  return formatFiat(Number(icpAmount) * price);
}

/**
 * Relative time from nanosecond timestamp: "2h ago", "3d ago", etc.
 */
/**
 * Extract a human-readable message from ICP canister errors.
 * Raw reject messages look like:
 *   "Canister bkyz2-... trapped explicitly: Bounty not found"
 *   "Call was rejected: ... message: 'Not in challenge window', ..."
 *   "Fail to decode ... \"Deserialize error: ...\""
 */
export function parseError(e) {
  const raw = (e?.message || String(e)).replace(/\s+/g, ' ').trim();

  // Pattern: "trapped explicitly: <msg>"
  const trap = raw.match(/trapped explicitly:\s*(.+?)(?:\s*$)/);
  if (trap) return friendlyMessage(trap[1]);

  // Pattern: "message: '<msg>'" (from HTTP agent)
  const msg = raw.match(/message:\s*'([^']+)'/);
  if (msg) return friendlyMessage(msg[1]);

  // Pattern: "Reject text: <msg>"
  const reject = raw.match(/Reject text:\s*(.+?)(?:\s*$)/);
  if (reject) return friendlyMessage(reject[1]);

  // Decode errors
  if (/Deserialize|decode|IDL/i.test(raw)) return "Invalid request format. Please refresh and try again.";

  // Network / timeout
  if (/fetch|network|timeout|ECONNREFUSED/i.test(raw)) return "Network error — please check your connection and try again.";

  // Fallback: truncate if too long
  return raw.length > 200 ? raw.slice(0, 200) + '…' : raw;
}

const ERROR_MAP = {
  'Bounty not found': 'This bounty no longer exists or was removed.',
  'Not in challenge window': 'The challenge window has closed.',
  'Not in evaluator acceptance phase': 'The evaluator acceptance period has ended.',
  'Not in BTS evaluation phase': 'The BTS evaluation period has ended.',
  'Phase changed': 'The bounty phase changed while processing your request. Please refresh.',
  'No commitment found': 'No commitment found for your account on this bounty.',
  'Invalid token': 'Unsupported token type.',
  'Cannot cancel bounty in current phase': 'This bounty can no longer be cancelled in its current phase.',
  'No fees to withdraw': 'There are no fees available to withdraw.',
  'Nothing to withdraw (test mode balance: 0)': 'Your test balance is empty — nothing to withdraw.',
};

function friendlyMessage(msg) {
  msg = msg.trim().replace(/\.+$/, '');
  if (ERROR_MAP[msg]) return ERROR_MAP[msg];

  // "Insufficient dev balance: have X, need Y"
  const insuf = msg.match(/Insufficient.*balance.*have\s+([\d,]+),?\s*need\s+([\d,]+)/i);
  if (insuf) return `Insufficient balance. You have ${insuf[1]} but need ${insuf[2]}.`;

  // "Bond deposit/collection failed: ..."
  const bond = msg.match(/Bond (?:deposit|collection) failed:\s*(.+)/);
  if (bond) return `Bond transaction failed: ${bond[1]}`;

  // "Deposit/Transfer/Withdraw failed: ..."
  const tx = msg.match(/(Deposit|Transfer|Withdraw|ICRC-2 collection) failed:\s*(.+)/);
  if (tx) return `${tx[1]} failed: ${tx[2]}`;

  // "Challenge no longer valid ... bond refunded"
  if (/challenge no longer valid/i.test(msg)) return 'Challenge is no longer valid (phase changed). Your bond was refunded.';

  return msg;
}

export function relativeTime(ns) {
  const diff = Date.now() - Number(ns) / 1e6;
  if (diff < 0) return 'just now';
  if (diff < 60_000) return 'just now';
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h ago`;
  if (diff < 604_800_000) return `${Math.floor(diff / 86_400_000)}d ago`;
  return new Date(Number(ns) / 1e6).toLocaleDateString();
}
