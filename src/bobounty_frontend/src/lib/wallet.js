import { writable, derived, get } from 'svelte/store';
import { httpAgent, actor as actorStore } from './auth.js';
import { createLedgerActorForToken } from './ledger.js';
import { Principal } from '@icp-sdk/core/principal';
import { TOKENS, TOKEN_LIST } from './tokens.js';

// Balances for all tokens: { ICP: 123456, ckBTC: 500, ... } or null per token
export const balances = writable({});
export const balanceLoading = writable(false);

// Backward compat: single ICP balance
export const balance = derived(balances, $b => $b.ICP ?? null);

let pollInterval = null;
let pollGeneration = 0;

export async function refreshBalance(tokenId = 'ICP', backendOverride = null) {
  const gen = pollGeneration;
  const backendActor = backendOverride || get(actorStore);
  if (!backendActor) {
    balances.update(b => ({ ...b, [tokenId]: null }));
    return;
  }

  balanceLoading.set(true);
  try {
    const result = await backendActor.get_deposit_balance(tokenId);
    if (gen === pollGeneration) {
      balances.update(b => ({ ...b, [tokenId]: Number(result) }));
    }
  } catch (e) {
    if (gen === pollGeneration) {
      console.error(`Failed to fetch ${tokenId} balance:`, e);
    }
  }
  if (gen === pollGeneration) {
    balanceLoading.set(false);
  }
}

export async function refreshAllBalances() {
  await Promise.all(TOKEN_LIST.map(t => refreshBalance(t)));
}

export function startBalancePolling() {
  stopBalancePolling();
  refreshAllBalances();
  pollInterval = setInterval(() => {
    if (!document.hidden) refreshAllBalances();
  }, 15_000);
}

export function stopBalancePolling() {
  pollGeneration++;
  if (pollInterval) {
    clearInterval(pollInterval);
    pollInterval = null;
  }
  balances.set({});
}

/**
 * Approve the bounty canister to spend `amount` from the user's account.
 * @param {number|bigint} amount - amount in smallest unit
 * @param {string} spenderPrincipalText - backend canister principal
 * @param {string} tokenId - token key ('ICP', 'ckBTC', etc.)
 */
export async function approveSpend(amount, spenderPrincipalText, tokenId = 'ICP') {
  const agent = get(httpAgent);
  if (!agent) throw new Error('Not authenticated');

  const actor = createLedgerActorForToken(agent, tokenId);
  if (!actor) throw new Error('Cannot create ledger actor');

  const token = TOKENS[tokenId] || TOKENS.ICP;
  const expiresAt = BigInt(Date.now()) * 1_000_000n + 5n * 60n * 1_000_000_000n; // 5 minutes

  const result = await actor.icrc2_approve({
    from_subaccount: [],
    spender: {
      owner: Principal.fromText(spenderPrincipalText),
      subaccount: [],
    },
    amount: BigInt(amount),
    expected_allowance: [],
    expires_at: [expiresAt],
    fee: [],
    memo: [],
    created_at_time: [],
  });

  if (result.Err) {
    const err = result.Err;
    const key = Object.keys(err)[0];
    const detail = err[key];
    if (key === 'InsufficientFunds') {
      const bal = Number(detail.balance) / Math.pow(10, token.decimals);
      throw new Error(`Insufficient ${token.symbol} balance (have ${bal.toFixed(4)} ${token.symbol})`);
    }
    throw new Error(`Approve failed: ${key}${detail?.message ? ': ' + detail.message : ''}`);
  }

  return result.Ok;
}

export function formatBalance(amount, tokenId = 'ICP') {
  if (amount == null) return '---';
  const token = TOKENS[tokenId] || TOKENS.ICP;
  return (amount / Math.pow(10, token.decimals)).toFixed(4);
}
