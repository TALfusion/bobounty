import { Principal } from '@icp-sdk/core/principal';
import { writable, get } from 'svelte/store';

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
 * Format e8s (nat64) to ICP string with 2 decimals.
 */
export function formatICP(e8s) {
  return (Number(e8s) / 1e8).toFixed(2);
}

// ── ICP Price Store (CoinGecko) ──

export const icpPrice = writable(null);       // USD price per 1 ICP
export const icpPriceChange = writable(null);  // 24h change %
export const icpPriceLoading = writable(false);

let lastFetch = 0;
const CACHE_MS = 60_000; // refresh at most every 60s

export async function fetchICPPrice() {
  const now = Date.now();
  if (now - lastFetch < CACHE_MS && get(icpPrice) !== null) return get(icpPrice);

  icpPriceLoading.set(true);
  try {
    const res = await fetch(
      'https://api.coingecko.com/api/v3/simple/price?ids=internet-computer&vs_currencies=usd&include_24hr_change=true'
    );
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    const price = data['internet-computer']?.usd ?? null;
    const change = data['internet-computer']?.usd_24h_change ?? null;
    icpPrice.set(price);
    icpPriceChange.set(change);
    lastFetch = now;
    return price;
  } catch (e) {
    console.warn('Failed to fetch ICP price:', e);
    return get(icpPrice);
  } finally {
    icpPriceLoading.set(false);
  }
}

/**
 * Convert e8s to USD string. Returns null if price unavailable.
 */
export function e8sToUsd(e8s, price) {
  if (price == null) return null;
  const icp = Number(e8s) / 1e8;
  const usd = icp * price;
  if (usd < 0.01) return '<$0.01';
  return '$' + usd.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

/**
 * Convert ICP amount (not e8s) to USD string.
 */
export function icpToUsd(icpAmount, price) {
  if (price == null) return null;
  const usd = Number(icpAmount) * price;
  if (usd < 0.01) return '<$0.01';
  return '$' + usd.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}
