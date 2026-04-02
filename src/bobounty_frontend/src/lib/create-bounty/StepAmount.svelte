<script>
  import {
    validateAmount, calcProposerBond, calcTotalCost, calcMinEvaluators,
    calcChallengerBond, calcEvaluatorBond, formatICP, PROPOSER_BOND_PCT
  } from './bounty-utils.js';
  import { TOKENS, TOKEN_LIST } from '$lib/tokens.js';
  import { tokenPrices, humanAmountToUsd, fiatCurrency, FIAT_CURRENCIES } from '$lib/utils.js';
  import { balance, formatBalance, refreshBalance } from '$lib/wallet.js';
  import { onDestroy, onMount } from 'svelte';

  let { draft, onvalidate } = $props();

  let prices = $state({});
  let fiat = $state('usd');
  const unsubPrices = tokenPrices.subscribe(v => prices = v);
  const unsubFiat = fiatCurrency.subscribe(v => fiat = v);

  let userBalance = $state(null);
  const unsubBalance = balance.subscribe(v => { userBalance = v; });

  onMount(() => { refreshBalance(); });
  onDestroy(() => { unsubPrices(); unsubBalance(); unsubFiat(); });
  let fiatCode = $derived((FIAT_CURRENCIES[fiat] || FIAT_CURRENCIES.usd).code);

  let touched = $state(false);
  let tokenId = $derived(draft.token || 'ICP');
  let amountResult = $derived(validateAmount(draft.amount, tokenId));
  let bond = $derived(calcProposerBond(draft.amount || 0));
  let total = $derived(calcTotalCost(draft.amount || 0));
  let minEval = $derived(calcMinEvaluators(draft.amount || 0));
  let isSmall = $derived(draft.amount > 0 && draft.amount < 1);
  const FEE_BUFFER_ICP = 0.0003; // approve + transfer_from fees
  let balanceIcp = $derived(userBalance != null ? userBalance / 1e8 : null);
  let totalWithFees = $derived(total + FEE_BUFFER_ICP);
  let insufficient = $derived(balanceIcp != null && total > 0 && totalWithFees > balanceIcp);
  let shortfall = $derived(insufficient ? (totalWithFees - balanceIcp).toFixed(4) : 0);

  $effect(() => { onvalidate(amountResult.valid); });
</script>

<div class="step">
  <div class="field">
    <label for="amt">Bounty Token</label>
    <div class="token-selector">
      {#each TOKEN_LIST as tk}
        <button
          class="token-btn"
          class:active={tokenId === tk}
          onclick={() => draft.token = tk}
        >{TOKENS[tk].symbol}</button>
      {/each}
    </div>

    <label for="amt">Bounty Amount</label>
    <div class="amount-wrap">
      <input
        id="amt"
        type="number"
        step="0.01"
        min="0.01"
        bind:value={draft.amount}
        placeholder="0.00"
        class="amount-input"
        onfocus={() => touched = true}
      />
      <span class="icp-label">{TOKENS[tokenId].symbol}</span>
    </div>
    {#if touched && amountResult.error}
      <span class="error">{amountResult.error}</span>
    {/if}
    {#if draft.amount > 0 && humanAmountToUsd(draft.amount, tokenId, prices) != null}
      <span class="usd-live">{humanAmountToUsd(draft.amount, tokenId, prices)} {fiatCode}</span>
    {/if}
  </div>

  {#if balanceIcp != null}
    <div class="balance-row">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12V7H5a2 2 0 0 1 0-4h14v4"/><path d="M3 5v14a2 2 0 0 0 2 2h16v-5"/><path d="M18 12a2 2 0 0 0 0 4h4v-4z"/></svg>
      <span>Your balance:</span>
      <strong>{balanceIcp.toFixed(4)} {TOKENS[tokenId].symbol}</strong>
      {#if userBalance != null && humanAmountToUsd(balanceIcp, tokenId, prices) != null}
        <span class="bal-fiat">{humanAmountToUsd(balanceIcp, tokenId, prices)}</span>
      {/if}
    </div>
  {/if}

  {#if draft.amount > 0}
    <div class="breakdown">
      <div class="breakdown-row">
        <span>Bounty Amount</span>
        <span>{formatICP(draft.amount)} {TOKENS[tokenId].symbol} {#if humanAmountToUsd(draft.amount, tokenId, prices) != null}<span class="usd-hint">{humanAmountToUsd(draft.amount, tokenId, prices)}</span>{/if}</span>
      </div>
      <div class="breakdown-row dim">
        <span>Proposer Bond ({PROPOSER_BOND_PCT}%)</span>
        <span>{formatICP(bond)} {TOKENS[tokenId].symbol} {#if humanAmountToUsd(bond, tokenId, prices) != null}<span class="usd-hint">{humanAmountToUsd(bond, tokenId, prices)}</span>{/if}</span>
      </div>
      <div class="breakdown-divider"></div>
      <div class="breakdown-row total">
        <span>Total Cost</span>
        <span>{formatICP(total)} {TOKENS[tokenId].symbol} {#if humanAmountToUsd(total, tokenId, prices) != null}<span class="usd-hint">{humanAmountToUsd(total, tokenId, prices)}</span>{/if}</span>
      </div>
    </div>

    <div class="info-box">
      <p>The proposer bond ({PROPOSER_BOND_PCT}%) is returned if your evaluation is accepted or deemed accurate by the BTS mechanism.</p>
      <p class="info-detail">Min evaluators for this amount: <strong>{minEval}</strong></p>
    </div>

    {#if isSmall}
      <div class="warning-box">
        Small bounties may attract fewer submissions.
      </div>
    {/if}

    {#if insufficient}
      <div class="danger-box">
        <strong>Insufficient balance.</strong> You need {shortfall} more {TOKENS[tokenId].symbol}. Use the "Top Up" button in the header to add funds.
      </div>
    {/if}
  {/if}
</div>

<style>
  .step {
    animation: fadeIn 0.2s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .field { margin-bottom: 20px; }

  .token-selector {
    display: flex;
    gap: 6px;
    margin-bottom: 16px;
  }

  .token-btn {
    padding: 6px 16px;
    border-radius: 20px;
    font-size: 13px;
    font-weight: 600;
    background: var(--bg-input);
    color: var(--text-dim);
    border: 1px solid var(--border);
    cursor: pointer;
    transition: all 0.15s;
  }

  .token-btn:hover {
    border-color: var(--accent);
    color: var(--text);
  }

  .token-btn.active {
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    border-color: var(--accent);
    color: var(--accent);
  }

  label {
    display: block;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 6px;
  }

  .amount-wrap {
    position: relative;
    display: flex;
    align-items: center;
  }

  .amount-input {
    width: 100%;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 14px 60px 14px 18px;
    color: var(--text);
    font-size: 24px;
    font-weight: 600;
    transition: border-color 0.15s;
  }

  .amount-input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-glow);
  }

  .amount-input::placeholder { color: var(--text-muted); }

  /* hide spinner */
  .amount-input::-webkit-inner-spin-button,
  .amount-input::-webkit-outer-spin-button { -webkit-appearance: none; margin: 0; }
  .amount-input { -moz-appearance: textfield; }

  .icp-label {
    position: absolute;
    right: 18px;
    font-size: 14px;
    font-weight: 600;
    color: var(--text-dim);
    pointer-events: none;
  }

  .error {
    display: block;
    font-size: 12px;
    color: var(--red);
    margin-top: 6px;
  }

  .breakdown {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 16px 20px;
    margin-bottom: 16px;
  }

  .breakdown-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 6px 0;
    font-size: 14px;
    color: var(--text);
  }

  .breakdown-row.dim { color: var(--text-dim); font-size: 13px; }

  .breakdown-row.total {
    font-weight: 700;
    font-size: 15px;
    color: var(--accent);
  }

  .breakdown-divider {
    height: 1px;
    background: var(--border);
    margin: 8px 0;
  }

  .info-box {
    background: color-mix(in srgb, var(--cyan) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--cyan) 20%, transparent);
    border-radius: var(--radius);
    padding: 14px 16px;
    margin-bottom: 12px;
  }

  .info-box p {
    font-size: 13px;
    color: var(--cyan);
    line-height: 1.5;
  }

  .info-detail { margin-top: 6px; }
  .info-detail strong { color: var(--text); }

  .balance-row {
    display: flex; align-items: center; gap: 6px;
    font-size: 13px; color: var(--text-dim); margin-bottom: 16px;
  }
  .balance-row strong { color: var(--text); margin-left: 2px; }
  .bal-fiat { font-size: 11px; color: var(--text-muted); margin-left: 4px; }

  .warning-box {
    background: color-mix(in srgb, var(--orange) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--orange) 20%, transparent);
    border-radius: var(--radius);
    padding: 12px 16px;
    font-size: 13px;
    color: var(--orange);
  }

  .danger-box {
    background: color-mix(in srgb, var(--red) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--red) 20%, transparent);
    border-radius: var(--radius);
    padding: 12px 16px;
    font-size: 13px;
    color: var(--red);
    margin-top: 12px;
  }
  .danger-box strong { font-weight: 700; }

  .usd-live {
    display: block;
    font-size: 13px;
    color: var(--text-muted);
    margin-top: 6px;
  }

  .usd-hint {
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 400;
    margin-left: 4px;
  }
</style>
