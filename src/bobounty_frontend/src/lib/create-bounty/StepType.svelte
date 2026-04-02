<script>
  import { BOUNTY_TYPES } from './bounty-utils.js';

  let { draft, onvalidate } = $props();

  let isValid = $derived(!!draft.bountyType && !BOUNTY_TYPES.find(t => t.value === draft.bountyType)?.comingSoon);

  $effect(() => { onvalidate(isValid); });

  function select(value) {
    const type = BOUNTY_TYPES.find(t => t.value === value);
    if (type?.comingSoon) return;
    draft.bountyType = draft.bountyType === value ? "" : value;
  }

  const icons = {
    trophy: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6 9H4.5a2.5 2.5 0 0 1 0-5H6"/><path d="M18 9h1.5a2.5 2.5 0 0 0 0-5H18"/><path d="M4 22h16"/><path d="M10 14.66V17c0 .55-.47.98-.97 1.21C7.85 18.75 7 20.24 7 22"/><path d="M14 14.66V17c0 .55.47.98.97 1.21C16.15 18.75 17 20.24 17 22"/><path d="M18 2H6v7a6 6 0 0 0 12 0V2Z"/></svg>`,
    zap: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/></svg>`,
    repeat: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m17 2 4 4-4 4"/><path d="M3 11v-1a4 4 0 0 1 4-4h14"/><path d="m7 22-4-4 4-4"/><path d="M21 13v1a4 4 0 0 1-4 4H3"/></svg>`,
    flag: `<svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z"/><line x1="4" x2="4" y1="22" y2="15"/></svg>`,
  };
</script>

<div class="step">
  <p class="step-intro">How should submissions be evaluated?</p>

  <div class="type-grid">
    {#each BOUNTY_TYPES as type}
      <button
        class="type-card"
        class:active={draft.bountyType === type.value}
        class:disabled={type.comingSoon}
        onclick={() => select(type.value)}
      >
        <div class="type-header">
          <span class="type-icon">{@html icons[type.icon]}</span>
          <span class="type-label">{type.label}</span>
          {#if type.comingSoon}
            <span class="coming-soon">Soon</span>
          {/if}
        </div>
        <p class="type-desc">{type.description}</p>
        {#if draft.bountyType === type.value}
          <p class="type-detail">{type.detail}</p>
        {/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .step {
    animation: fadeIn 0.2s ease-out;
  }

  @keyframes fadeIn {
    from { opacity: 0; }
    to { opacity: 1; }
  }

  .step-intro {
    font-size: 15px;
    color: var(--text-dim);
    margin-bottom: 20px;
  }

  .type-grid {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .type-card {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 18px 20px;
    text-align: left;
    width: 100%;
    transition: all 0.15s;
  }

  .type-card:hover:not(.disabled) {
    border-color: var(--text-muted);
  }

  .type-card.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 5%, var(--bg-input));
    box-shadow: 0 0 20px var(--accent-glow);
  }

  .type-card.disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .type-header {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
  }

  .type-icon {
    color: var(--text-dim);
    display: flex;
    align-items: center;
  }

  .type-card.active .type-icon { color: var(--accent); }

  .type-label {
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
  }

  .coming-soon {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-muted);
    background: var(--bg);
    padding: 2px 8px;
    border-radius: 10px;
    border: 1px solid var(--border);
    margin-left: auto;
  }

  .type-desc {
    font-size: 13px;
    color: var(--text-dim);
    line-height: 1.4;
  }

  .type-detail {
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.5;
    margin-top: 10px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
</style>
