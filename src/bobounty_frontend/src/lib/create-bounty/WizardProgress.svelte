<script>
  let { step, steps, maxVisited, onStepClick } = $props();
</script>

<div class="progress">
  {#each steps as label, i}
    {@const num = i + 1}
    {@const isActive = num === step}
    {@const isDone = num < step}
    {@const isClickable = num <= maxVisited}
    <button
      class="step-item"
      class:active={isActive}
      class:done={isDone}
      class:clickable={isClickable && !isActive}
      disabled={!isClickable}
      onclick={() => isClickable && onStepClick(num)}
    >
      <div class="circle">
        {#if isDone}
          <svg width="14" height="14" viewBox="0 0 14 14" fill="none"><path d="M3 7l3 3 5-5" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>
        {:else}
          {num}
        {/if}
      </div>
      <span class="label">{label}</span>
    </button>
    {#if i < steps.length - 1}
      <div class="line" class:filled={num < step}></div>
    {/if}
  {/each}
</div>

<style>
  .progress {
    display: flex;
    align-items: center;
    margin-bottom: 32px;
    gap: 0;
  }

  .step-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    background: none;
    padding: 0;
    min-width: 64px;
  }

  .step-item:disabled { cursor: default; }
  .step-item.clickable { cursor: pointer; }

  .circle {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 13px;
    font-weight: 600;
    border: 2px solid var(--border);
    color: var(--text-muted);
    background: var(--bg);
    transition: all 0.2s;
  }

  .step-item.active .circle {
    border-color: var(--accent);
    color: #000;
    background: var(--accent);
    box-shadow: 0 0 16px var(--accent-glow);
  }

  .step-item.done .circle {
    border-color: var(--accent);
    color: var(--accent);
    background: transparent;
  }

  .step-item.clickable:hover .circle {
    border-color: var(--accent);
    color: var(--accent);
  }

  .label {
    font-size: 11px;
    color: var(--text-muted);
    font-weight: 500;
    white-space: nowrap;
  }

  .step-item.active .label { color: var(--text); }
  .step-item.done .label { color: var(--text-dim); }

  .line {
    flex: 1;
    height: 2px;
    background: var(--border);
    min-width: 24px;
    margin-bottom: 20px;
    transition: background 0.2s;
  }

  .line.filled { background: var(--accent); }
</style>
