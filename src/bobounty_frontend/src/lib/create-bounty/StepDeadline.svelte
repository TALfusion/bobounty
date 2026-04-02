<script>
  import { DEADLINE_PRESETS, CHALLENGE_WINDOW_HOURS, validateDeadline, formatDateTime } from './bounty-utils.js';

  let { draft, onvalidate } = $props();

  let touched = $state(false);
  let dlResult = $derived(validateDeadline(draft.deadlineDate));
  let isShort = $derived(draft.deadlineDate && (draft.deadlineDate.getTime() - Date.now()) < 24 * 3600000);
  let isLong = $derived(draft.deadlineDate && (draft.deadlineDate.getTime() - Date.now()) > 30 * 24 * 3600000);

  $effect(() => { onvalidate(dlResult.valid); });

  function selectPreset(hours) {
    draft.deadlinePreset = hours;
    draft.deadlineDate = new Date(Date.now() + hours * 3600000);
    draft.deadlineCustom = "";
    touched = true;
  }

  // Custom date/time state
  let customDate = $state("");
  let customHour = $state(12);
  let customMinute = $state(0);

  function selectCustom() {
    draft.deadlinePreset = null;
    // Pre-fill with tomorrow
    const tomorrow = new Date(Date.now() + 24 * 3600000);
    customDate = tomorrow.toISOString().slice(0, 10);
    customHour = 12;
    customMinute = 0;
    applyCustom();
    touched = true;
  }

  function applyCustom() {
    if (!customDate) { draft.deadlineDate = null; return; }
    const [y, m, d] = customDate.split('-').map(Number);
    const dt = new Date(y, m - 1, d, customHour, customMinute);
    draft.deadlineDate = dt;
    draft.deadlineCustom = dt.toISOString();
  }

  function getMinDate() {
    const d = new Date();
    return d.toISOString().slice(0, 10);
  }

  // Timeline phases
  let phases = $derived.by(() => {
    if (!draft.deadlineDate) return [];
    const dl = draft.deadlineDate;
    const challengeStart = new Date(dl.getTime());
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
  <div class="field">
    <label for="dl-presets">Deadline</label>
    <div class="preset-row" id="dl-presets" role="radiogroup">
      {#each DEADLINE_PRESETS as preset}
        <button
          class="preset-chip"
          class:active={draft.deadlinePreset === preset.hours}
          onclick={() => selectPreset(preset.hours)}
        >{preset.label}</button>
      {/each}
      <button
        class="preset-chip"
        class:active={draft.deadlinePreset === null && touched}
        onclick={selectCustom}
      >Custom</button>
    </div>
  </div>

  {#if draft.deadlinePreset === null && touched}
    <div class="field">
      <label>Date</label>
      <input
        type="date"
        value={customDate}
        min={getMinDate()}
        oninput={(e) => { customDate = e.target.value; applyCustom(); }}
        class="datetime-input"
      />
    </div>
    <div class="field">
      <label>Time</label>
      <div class="time-row">
        <div class="time-select-wrap">
          <select class="time-select" value={customHour} onchange={(e) => { customHour = parseInt(e.target.value); applyCustom(); }}>
            {#each Array.from({length: 24}, (_, i) => i) as h}
              <option value={h}>{String(h).padStart(2, '0')}</option>
            {/each}
          </select>
          <span class="time-label">h</span>
        </div>
        <span class="time-colon">:</span>
        <div class="time-select-wrap">
          <select class="time-select" value={customMinute} onchange={(e) => { customMinute = parseInt(e.target.value); applyCustom(); }}>
            {#each [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55] as m}
              <option value={m}>{String(m).padStart(2, '0')}</option>
            {/each}
          </select>
          <span class="time-label">min</span>
        </div>
      </div>
    </div>
  {/if}

  {#if touched && dlResult.error}
    <span class="error">{dlResult.error}</span>
  {/if}

  {#if draft.deadlineDate && dlResult.valid}
    <div class="deadline-display">
      Deadline: <strong>{formatDateTime(draft.deadlineDate)}</strong>
    </div>

    <!-- Timeline visualization -->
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

    {#if isShort}
      <div class="warning-box">
        Short deadline — submitters may not have enough time to deliver quality work.
      </div>
    {/if}

    {#if isLong}
      <div class="note-box">
        Long-running bounties may lose participant attention over time.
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

  .field { margin-bottom: 16px; }

  label {
    display: block;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 6px;
  }

  .preset-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .preset-chip {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: 20px;
    padding: 8px 18px;
    color: var(--text-dim);
    font-size: 13px;
    font-weight: 500;
    transition: all 0.15s;
  }

  .preset-chip:hover {
    color: var(--text);
    border-color: var(--text-muted);
  }

  .preset-chip.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #000;
    font-weight: 600;
  }

  .datetime-input {
    width: 100%;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 10px 14px;
    color: var(--text);
    font-size: 14px;
    transition: border-color 0.15s;
  }

  .datetime-input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-glow);
  }

  .time-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .time-select-wrap {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .time-select {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 10px 14px;
    color: var(--text);
    font-size: 14px;
    cursor: pointer;
    transition: border-color 0.15s;
    min-width: 70px;
  }

  .time-select:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-glow);
  }

  .time-select option {
    background: var(--bg-card, #1a1b26);
    color: var(--text);
  }

  .time-label {
    font-size: 12px;
    color: var(--text-muted);
    font-weight: 500;
  }

  .time-colon {
    font-size: 18px;
    font-weight: 700;
    color: var(--text-dim);
  }

  .error {
    display: block;
    font-size: 12px;
    color: var(--red);
    margin-bottom: 12px;
  }

  .deadline-display {
    font-size: 14px;
    color: var(--text-dim);
    margin-bottom: 20px;
  }

  .deadline-display strong { color: var(--text); }

  /* Timeline */
  .timeline {
    display: flex;
    align-items: flex-start;
    padding: 16px 0;
    overflow-x: auto;
  }

  .tl-node {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 80px;
    gap: 6px;
  }

  .tl-dot {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }

  .tl-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-dim);
  }

  .tl-date {
    font-size: 10px;
    color: var(--text-muted);
    text-align: center;
  }

  .tl-line {
    flex: 1;
    height: 2px;
    background: var(--border);
    min-width: 30px;
    margin-top: 5px;
  }

  .warning-box {
    background: color-mix(in srgb, var(--orange) 8%, transparent);
    border: 1px solid color-mix(in srgb, var(--orange) 20%, transparent);
    border-radius: var(--radius);
    padding: 12px 16px;
    font-size: 13px;
    color: var(--orange);
    margin-top: 12px;
  }

  .note-box {
    background: color-mix(in srgb, var(--text-dim) 8%, transparent);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px 16px;
    font-size: 13px;
    color: var(--text-dim);
    margin-top: 12px;
  }
</style>
