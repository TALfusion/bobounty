<script>
  import {
    validateAmount, calcProposerBond, calcTotalCost, calcMinEvaluators,
    calcChallengerBond, calcEvaluatorBond, formatICP, PROPOSER_BOND_PCT
  } from './bounty-utils.js';
  import { icpPrice, icpToUsd } from '$lib/utils.js';
  import { balance, formatBalance } from '$lib/wallet.js';

  let { draft, onvalidate } = $props();

  let price = $state(null);
  icpPrice.subscribe(v => price = v);

  let userBalance = $state(null);
  balance.subscribe(v => { userBalance = v; });

  let touched = $state(false);
  let amountResult = $derived(validateAmount(draft.amount));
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
      <span class="icp-label">ICP</span>
    </div>
    {#if touched && amountResult.error}
      <span class="error">{amountResult.error}</span>
    {/if}
    {#if draft.amount > 0 && price != null}
      <span class="usd-live">{icpToUsd(draft.amount, price)} USD</span>
    {/if}
  </div>

  {#if balanceIcp != null}
    <div class="balance-row">
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12V7H5a2 2 0 0 1 0-4h14v4"/><path d="M3 5v14a2 2 0 0 0 2 2h16v-5"/><path d="M18 12a2 2 0 0 0 0 4h4v-4z"/></svg>
      <span>Your balance:</span>
      <strong>{balanceIcp.toFixed(4)} ICP</strong>
    </div>
  {/if}

  {#if draft.amount > 0}
    <div class="breakdown">
      <div class="breakdown-row">
        <span>Bounty Amount</span>
        <span>{formatICP(draft.amount)} ICP {#if price != null}<span class="usd-hint">{icpToUsd(draft.amount, price)}</span>{/if}</span>
      </div>
      <div class="breakdown-row dim">
        <span>Proposer Bond ({PROPOSER_BOND_PCT}%)</span>
        <span>{formatICP(bond)} ICP {#if price != null}<span class="usd-hint">{icpToUsd(bond, price)}</span>{/if}</span>
      </div>
      <div class="breakdown-divider"></div>
      <div class="breakdown-row total">
        <span>Total Cost</span>
        <span>{formatICP(total)} ICP {#if price != null}<span class="usd-hint">{icpToUsd(total, price)}</span>{/if}</span>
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
        <strong>Insufficient balance.</strong> You need {shortfall} more ICP. Use the "Top Up" button in the header to add funds.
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
