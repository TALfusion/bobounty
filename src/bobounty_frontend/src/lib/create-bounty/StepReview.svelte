<script>
  import {
    formatICP, formatDateTime, PROPOSER_BOND_PCT, CHALLENGER_BOND_PCT,
    EVALUATOR_BOND_PCT, CHALLENGE_WINDOW_HOURS, calcChallengerBond, calcEvaluatorBond,
    calcProposerBond, calcTotalCost
  } from './bounty-utils.js';
  import { TOKENS } from '$lib/tokens.js';
  import { tokenPrices, humanAmountToUsd } from '$lib/utils.js';
  import { onDestroy } from 'svelte';

  let { draft, resolvedCategory, proposerBond, totalCost, minEvaluators, submitError, selectedType, needsDeadline, onEditStep } = $props();

  let prices = $state({});
  const unsubPrices = tokenPrices.subscribe(v => prices = v);
  onDestroy(() => unsubPrices());

  let tokenId = $derived(draft.token || 'ICP');

  // Inline editing state
  let editing = $state(null); // null | 'title' | 'amount' | 'deadline'

  let editTitle = $state('');
  let editDesc = $state('');
  let editAmount = $state(0);

  function startEdit(section) {
    if (section === 'title') { editTitle = draft.title; editDesc = draft.description; }
    if (section === 'amount') { editAmount = draft.amount; }
    editing = section;
  }

  function saveEdit() {
    if (editing === 'title') { draft.title = editTitle; draft.description = editDesc; }
    if (editing === 'amount') { draft.amount = editAmount; }
    editing = null;
  }

  function cancelEdit() { editing = null; }

  // Reactive bonds after inline amount edit
  let liveBond = $derived(calcProposerBond(draft.amount || 0));
  let liveTotal = $derived(calcTotalCost(draft.amount || 0));

  let phases = $derived.by(() => {
    if (!draft.deadlineDate) return [];
    const dl = draft.deadlineDate;
    const challengeEnd = new Date(dl.getTime() + CHALLENGE_WINDOW_HOURS * 3600000);
    return [
      { label: "Now", date: new Date(), color: "var(--text-dim)" },
      { label: "Deadline", date: dl, color: "var(--cyan)" },
      { label: "Challenge", date: challengeEnd, color: "var(--yellow)" },
      { label: "Settled", date: new Date(challengeEnd.getTime() + 6 * 3600000), color: "var(--green)" },
    ];
  });
</script>

<div class="step">
  {#if submitError}
    <div class="error-box">{submitError}</div>
  {/if}

  <!-- Bounty Type (not editable inline — too complex) -->
  <div class="section">
    <div class="section-header">
      <span class="section-title">Bounty Type</span>
      <button class="edit-link" onclick={() => onEditStep(1)}>Change</button>
    </div>
    <div class="type-badge">
      <span class="type-name">{selectedType?.label || draft.bountyType}</span>
      <span class="type-desc-inline">{selectedType?.description || ''}</span>
    </div>
  </div>

  <!-- Bounty details — inline editable -->
  <div class="section">
    <div class="section-header">
      <span class="section-title">Bounty Details</span>
      {#if editing !== 'title'}
        <button class="edit-link" onclick={() => startEdit('title')}>Edit</button>
      {/if}
    </div>
    {#if editing === 'title'}
      <div class="inline-edit">
        <div class="ie-field">
          <label>Title</label>
          <input type="text" bind:value={editTitle} maxlength="120" />
        </div>
        <div class="ie-field">
          <label>Description</label>
          <textarea bind:value={editDesc} rows="3"></textarea>
        </div>
        <div class="ie-actions">
          <button class="ie-cancel" onclick={cancelEdit}>Cancel</button>
          <button class="ie-save" onclick={saveEdit}>Save</button>
        </div>
      </div>
    {:else}
      <h3 class="review-title">{draft.title}</h3>
      <p class="review-desc">{draft.description}</p>
      <span class="cat-badge">{resolvedCategory}</span>
    {/if}
  </div>

  <!-- Financials — inline editable amount -->
  <div class="section">
    <div class="section-header">
      <span class="section-title">Cost Breakdown</span>
      {#if editing !== 'amount'}
        <button class="edit-link" onclick={() => startEdit('amount')}>Edit</button>
      {/if}
    </div>
    {#if editing === 'amount'}
      <div class="inline-edit">
        <div class="ie-field">
          <label>Bounty Amount ({TOKENS[tokenId].symbol})</label>
          <input type="number" step="0.01" min="0.01" bind:value={editAmount} />
        </div>
        <div class="ie-preview">
          <span>+ Bond ({PROPOSER_BOND_PCT}%): {formatICP(calcProposerBond(editAmount || 0))} {TOKENS[tokenId].symbol}</span>
          <span>= Total: {formatICP(calcTotalCost(editAmount || 0))} {TOKENS[tokenId].symbol}</span>
        </div>
        <div class="ie-actions">
          <button class="ie-cancel" onclick={cancelEdit}>Cancel</button>
          <button class="ie-save" onclick={saveEdit}>Save</button>
        </div>
      </div>
    {:else}
      <div class="finance-grid">
        <div class="fin-row">
          <span>Bounty Amount</span>
          <span class="fin-val">{formatICP(draft.amount)} {TOKENS[tokenId].symbol} {#if humanAmountToUsd(draft.amount, tokenId, prices) != null}<span class="fin-usd">{humanAmountToUsd(draft.amount, tokenId, prices)}</span>{/if}</span>
        </div>
        <div class="fin-row dim">
          <span>Proposer Bond ({PROPOSER_BOND_PCT}%)</span>
          <span>{formatICP(liveBond)} {TOKENS[tokenId].symbol}</span>
        </div>
        <div class="fin-divider"></div>
        <div class="fin-row total">
          <span>Total Cost</span>
          <span>{formatICP(liveTotal)} {TOKENS[tokenId].symbol} {#if humanAmountToUsd(liveTotal, tokenId, prices) != null}<span class="fin-usd">{humanAmountToUsd(liveTotal, tokenId, prices)}</span>{/if}</span>
        </div>
        <div class="fin-row dim small">
          <span>Challenger Bond ({CHALLENGER_BOND_PCT}%)</span>
          <span>{formatICP(calcChallengerBond(draft.amount))} {TOKENS[tokenId].symbol}</span>
        </div>
        <div class="fin-row dim small">
          <span>Evaluator Bond ({EVALUATOR_BOND_PCT}%)</span>
          <span>{formatICP(calcEvaluatorBond(draft.amount))} {TOKENS[tokenId].symbol}</span>
        </div>
        <div class="fin-row dim small">
          <span>Min Evaluators</span>
          <span>{minEvaluators}</span>
        </div>
      </div>
    {/if}
  </div>

  <!-- Timeline -->
  {#if needsDeadline && phases.length > 0}
    <div class="section">
      <div class="section-header">
        <span class="section-title">Timeline</span>
        <button class="edit-link" onclick={() => onEditStep(5)}>Change</button>
      </div>
      <div class="timeline">
        {#each phases as phase, i}
          <div class="tl-node">
            <div class="tl-dot" style="background: {phase.color}; box-shadow: 0 0 8px {phase.color}40;"></div>
            <span class="tl-label">{phase.label}</span>
            <span class="tl-date">{formatDateTime(phase.date)}</span>
          </div>
          {#if i < phases.length - 1}
            <div class="tl-line"></div>
          {/if}
        {/each}
      </div>
    </div>
  {:else if !needsDeadline}
    <div class="section">
      <div class="section-header">
        <span class="section-title">Duration</span>
      </div>
      <p class="review-desc">Open-ended — stays active until pool is exhausted.</p>
    </div>
  {/if}
</div>

<style>
  .step { animation: fadeIn 0.2s ease-out; }
  @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }

  .error-box {
    background: color-mix(in srgb, var(--red) 10%, transparent);
    color: var(--red); padding: 12px 16px; border-radius: var(--radius);
    font-size: 13px; margin-bottom: 20px;
  }

  .section { margin-bottom: 24px; padding-bottom: 20px; border-bottom: 1px solid var(--border); }
  .section:last-child { border-bottom: none; padding-bottom: 0; }
  .section-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
  .section-title { font-size: 11px; font-weight: 600; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.5px; }

  .edit-link { background: none; color: var(--accent); font-size: 12px; font-weight: 500; padding: 2px 8px; border-radius: 4px; transition: opacity 0.15s; }
  .edit-link:hover { opacity: 0.7; }

  .type-badge { display: flex; align-items: center; gap: 12px; }
  .type-name { font-size: 14px; font-weight: 600; color: var(--accent); }
  .type-desc-inline { font-size: 12px; color: var(--text-muted); }

  .review-title { font-size: 18px; font-weight: 600; margin-bottom: 8px; color: var(--text); }
  .review-desc { font-size: 14px; color: var(--text-dim); line-height: 1.6; margin-bottom: 12px; }
  .cat-badge { display: inline-block; font-size: 12px; color: var(--text-dim); background: var(--bg-input); padding: 4px 12px; border-radius: 20px; border: 1px solid var(--border); }

  /* Inline editing */
  .inline-edit {
    background: rgba(232,185,49,0.03); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius); padding: 14px;
  }
  .ie-field { margin-bottom: 10px; }
  .ie-field label { display: block; font-size: 11px; font-weight: 600; color: var(--text-muted); text-transform: uppercase; margin-bottom: 4px; }
  .ie-field input, .ie-field textarea {
    width: 100%; padding: 8px 12px; background: var(--bg); border: 1px solid var(--border);
    border-radius: 8px; color: var(--text); font-size: 14px; font-family: inherit;
  }
  .ie-field input:focus, .ie-field textarea:focus { outline: none; border-color: var(--accent); }
  .ie-field textarea { resize: vertical; min-height: 60px; }
  .ie-preview { font-size: 12px; color: var(--text-dim); display: flex; flex-direction: column; gap: 2px; margin-bottom: 10px; }
  .ie-actions { display: flex; justify-content: flex-end; gap: 8px; }
  .ie-cancel { background: none; color: var(--text-muted); font-size: 13px; padding: 6px 12px; border-radius: 6px; }
  .ie-cancel:hover { color: var(--text); }
  .ie-save { background: var(--accent); color: #0c0c0e; font-size: 13px; font-weight: 600; padding: 6px 16px; border-radius: 6px; border: none; cursor: pointer; }
  .ie-save:hover { opacity: 0.9; }

  /* Finance grid */
  .finance-grid { background: var(--bg-input); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px 18px; }
  .fin-row { display: flex; justify-content: space-between; padding: 5px 0; font-size: 14px; color: var(--text); }
  .fin-row.dim { color: var(--text-dim); font-size: 13px; }
  .fin-row.small { font-size: 12px; }
  .fin-row.total { font-weight: 700; color: var(--accent); font-size: 15px; }
  .fin-val { font-weight: 500; }
  .fin-usd { color: var(--text-muted); font-size: 12px; font-weight: 400; margin-left: 4px; }
  .fin-divider { height: 1px; background: var(--border); margin: 8px 0; }

  /* Timeline */
  .timeline { display: flex; align-items: flex-start; overflow-x: auto; }
  .tl-node { display: flex; flex-direction: column; align-items: center; min-width: 80px; gap: 6px; }
  .tl-dot { width: 12px; height: 12px; border-radius: 50%; }
  .tl-label { font-size: 11px; font-weight: 600; color: var(--text-dim); }
  .tl-date { font-size: 10px; color: var(--text-muted); text-align: center; }
  .tl-line { flex: 1; height: 2px; background: var(--border); min-width: 30px; margin-top: 5px; }
</style>
