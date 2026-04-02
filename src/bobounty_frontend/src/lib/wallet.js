import { writable, get } from 'svelte/store';
import { httpAgent, principal as principalStore } from './auth.js';
import { createLedgerActor } from './ledger.js';
import { Principal } from '@icp-sdk/core/principal';

export const balance = writable(null);       // e8s or null (null = not loaded)
export const balanceLoading = writable(false);

let pollInterval = null;
let ledgerActor = null;

export async function refreshBalance() {
  const agent = get(httpAgent);
  const p = get(principalStore);
  if (!agent || !p) { balance.set(null); return; }

  if (!ledgerActor) {
    ledgerActor = createLedgerActor(agent);
  }
  if (!ledgerActor) return;

  balanceLoading.set(true);
  try {
    const result = await ledgerActor.icrc1_balance_of({
      owner: Principal.fromText(p),
      subaccount: [],
    });
    balance.set(Number(result));
  } catch (e) {
    console.error('Failed to fetch balance:', e);
  }
  balanceLoading.set(false);
}

export function startBalancePolling() {
  stopBalancePolling();
  refreshBalance();
  pollInterval = setInterval(() => {
    if (!document.hidden) refreshBalance();
  }, 15_000);
}

export function stopBalancePolling() {
  if (pollInterval) {
    clearInterval(pollInterval);
    pollInterval = null;
  }
  ledgerActor = null;
  balance.set(null);
}

/**
 * Approve the bounty canister to spend `amount_e8s` from the user's account.
 * Approval expires in 5 minutes.
 * @param {number} amount_e8s - amount in e8s to approve
 * @param {string} spenderPrincipalText - backend canister principal as text
 * @returns {Promise<bigint>} block index on success
 */
export async function approveSpend(amount_e8s, spenderPrincipalText) {
  const agent = get(httpAgent);
  if (!agent) throw new Error('Not authenticated');

  // Create a fresh actor with the current agent
  const actor = createLedgerActor(agent);
  if (!actor) throw new Error('Cannot create ledger actor');

  const expiresAt = BigInt(Date.now()) * 1_000_000n + 5n * 60n * 1_000_000_000n; // 5 minutes

  const result = await actor.icrc2_approve({
    from_subaccount: [],
    spender: {
      owner: Principal.fromText(spenderPrincipalText),
      subaccount: [],
    },
    amount: BigInt(amount_e8s),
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
      throw new Error(`Insufficient ICP balance (have ${Number(detail.balance) / 1e8} ICP)`);
    }
    throw new Error(`Approve failed: ${key}${detail?.message ? ': ' + detail.message : ''}`);
  }

  return result.Ok;
}

export function formatBalance(e8s) {
  if (e8s == null) return '---';
  return (e8s / 1e8).toFixed(4);
}
