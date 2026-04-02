import { Principal } from '@icp-sdk/core/principal';
import { writable, derived, get } from 'svelte/store';
import { TOKENS } from './tokens.js';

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

const storedFiat = (typeof localStorage !== 'undefined' && localStorage.getItem('bobounty_fiat')) || 'usd';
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
export function relativeTime(ns) {
  const diff = Date.now() - Number(ns) / 1e6;
  if (diff < 0) return 'just now';
  if (diff < 60_000) return 'just now';
  if (diff < 3_600_000) return `${Math.floor(diff / 60_000)}m ago`;
  if (diff < 86_400_000) return `${Math.floor(diff / 3_600_000)}h ago`;
  if (diff < 604_800_000) return `${Math.floor(diff / 86_400_000)}d ago`;
  return new Date(Number(ns) / 1e6).toLocaleDateString();
}
