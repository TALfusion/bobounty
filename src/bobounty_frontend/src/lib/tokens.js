// ── Supported token registry ──
// Mirrors backend TokenId enum. All tokens are ICRC-1/ICRC-2 compliant on ICP.

export const TOKENS = {
  ICP: {
    id: 'ICP',
    symbol: 'ICP',
    name: 'Internet Computer',
    decimals: 8,
    fee: 10_000n,
    ledgerId: 'ryjl3-tyaaa-aaaaa-aaaba-cai',
    coingeckoId: 'internet-computer',
  },
  ckBTC: {
    id: 'ckBTC',
    symbol: 'ckBTC',
    name: 'Chain-Key Bitcoin',
    decimals: 8,
    fee: 10n,
    ledgerId: 'mxzaz-hqaaa-aaaar-qaada-cai',
    coingeckoId: 'bitcoin',
  },
  ckETH: {
    id: 'ckETH',
    symbol: 'ckETH',
    name: 'Chain-Key Ethereum',
    decimals: 18,
    fee: 2_000_000_000_000n,
    ledgerId: 'ss2fx-dyaaa-aaaar-qacoq-cai',
    coingeckoId: 'ethereum',
  },
  ckUSDT: {
    id: 'ckUSDT',
    symbol: 'ckUSDT',
    name: 'Chain-Key Tether',
    decimals: 6,
    fee: 10_000n,
    ledgerId: 'cngnf-vqaaa-aaaar-qag4q-cai',
    coingeckoId: 'tether',
  },
};

export const TOKEN_LIST = Object.keys(TOKENS);
export const DEFAULT_TOKEN = 'ICP';

/**
 * Map backend Candid TokenId variant to our string key.
 * Backend returns: { ICP: null } or { CkBTC: null } etc.
 */
export function parseTokenId(candidToken) {
  if (!candidToken) return 'ICP';
  if (candidToken.ICP !== undefined) return 'ICP';
  if (candidToken.CkBTC !== undefined) return 'ckBTC';
  if (candidToken.CkETH !== undefined) return 'ckETH';
  if (candidToken.CkUSDT !== undefined) return 'ckUSDT';
  return 'ICP';
}

/**
 * Convert our string key to Candid TokenId variant for backend calls.
 */
export function toCandidToken(tokenId) {
  switch (tokenId) {
    case 'ckBTC': return { CkBTC: null };
    case 'ckETH': return { CkETH: null };
    case 'ckUSDT': return { CkUSDT: null };
    default: return { ICP: null };
  }
}

/**
 * Format a raw amount (smallest unit) to human-readable with appropriate decimals.
 */
export function formatTokenAmount(raw, tokenId) {
  const token = TOKENS[tokenId] || TOKENS.ICP;
  const num = Number(raw) / Math.pow(10, token.decimals);
  if (token.decimals <= 8) {
    return num.toFixed(Math.min(token.decimals, 4));
  }
  // For high-decimal tokens like ckETH (18 decimals), show up to 6 significant digits
  if (num === 0) return '0.000000';
  if (num < 0.0001) return num.toExponential(2);
  return num.toFixed(6);
}

/**
 * Convert human-readable amount to smallest unit (BigInt).
 */
export function toSmallestUnit(humanAmount, tokenId) {
  const token = TOKENS[tokenId] || TOKENS.ICP;
  return BigInt(Math.floor(Number(humanAmount) * Math.pow(10, token.decimals)));
}
