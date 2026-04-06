<script>
  import { switchToDevIdentity } from "$lib/auth.js";

  let { backend, onrefresh } = $props();

  let open = $state(true);
  let status = $state("");
  let switching = $state(false);
  let testMode = $state(false);
  let regCategory = $state("design");

  const users = [
    "Creator", "Alice", "Bob", "Charlie", "Dave",
    "Eve", "Frank", "Grace", "Heidi", "Ivan", "Judy"
  ];

  const userColors = {
    Creator: "#e8a230", Alice: "#34c759", Bob: "#f0b240",
    Charlie: "#eaeaea", Dave: "#e84040", Eve: "#68b5b5",
    Frank: "#e8c840", Grace: "#34c759", Heidi: "#f0b240",
    Ivan: "#68b5b5", Judy: "#e84040",
  };

  let currentUser = $state("—");
  let currentPid = $state("");

  // Check test mode on load
  async function checkTestMode() {
    try { testMode = await backend.is_test_mode(); } catch {}
  }
  $effect(() => { checkTestMode(); });

  function show(msg) {
    status = msg;
    setTimeout(() => status = "", 3000);
  }

  async function switchUser(name) {
    switching = true;
    try {
      const pid = await switchToDevIdentity(`bobounty-dev-${name}`);
      currentUser = name;
      currentPid = pid.slice(0, 10) + "...";
      show(`→ ${name}`);
      if (onrefresh) onrefresh();
    } catch (e) { show(`Error: ${e.message || e}`); }
    switching = false;
  }

  async function toggleTestMode() {
    try {
      await backend.set_test_mode(!testMode);
      testMode = !testMode;
      show(testMode ? "Test mode ON" : "Test mode OFF");
    } catch (e) { show(`Error: ${e.message || e}`); }
  }

  async function doReset() {
    try {
      await backend.reset_state();
      show("State wiped");
      if (onrefresh) onrefresh();
    } catch (e) { show(`${e.message || e}`.slice(0, 60)); }
  }

  async function doSeedBounty() {
    try {
      const id = await backend.seed_test_bounty("BestOfPool", "Test bounty — evaluate this design", "design", BigInt(500_000_000), 3);
      show(`Bounty #${id} seeded`);
      if (onrefresh) onrefresh();
    } catch (e) { show(`${e.message || e}`.slice(0, 60)); }
  }

  async function doExpire(id) {
    try {
      await backend.expire_bounty_deadline(BigInt(id));
      show(`Bounty #${id} deadline expired`);
      if (onrefresh) onrefresh();
    } catch (e) { show(`${e.message || e}`.slice(0, 60)); }
  }

  async function doRegEval() {
    try {
      await backend.register_as_evaluator(regCategory);
      show(`Evaluator registered: "${regCategory}"`);
    } catch (e) { show(`${e.message || e}`.slice(0, 60)); }
  }

  let expireId = $state("0");
  let faucetAmount = $state("10");
  let faucetLoading = $state(false);

  async function doFaucet() {
    faucetLoading = true;
    try {
      const e8s = BigInt(Math.floor(parseFloat(faucetAmount) * 1e8));
      await backend.dev_faucet("ICP", e8s);
      show(`+${faucetAmount} ICP`);
      if (onrefresh) onrefresh();
    } catch (e) { show(`${e.message || e}`.slice(0, 60)); }
    faucetLoading = false;
  }
</script>

<div class="dev-panel" class:collapsed={!open}>
  <button class="toggle" onclick={() => open = !open}>
    DEV
    {#if testMode}<span class="test-badge">TEST</span>{/if}
    {#if currentUser !== "—"}<span class="toggle-user">{currentUser}</span>{/if}
  </button>

  {#if open}
    <div class="panel-content">
      <!-- Test Mode Toggle -->
      <div class="panel-section">
        <button class="mode-btn" class:active={testMode} onclick={toggleTestMode}>
          {testMode ? "● Test Mode ON" : "○ Test Mode OFF"}
        </button>
      </div>

      <!-- Identity Switching -->
      <div class="panel-section">
        <span class="panel-label">Switch Identity</span>
        <div class="user-grid">
          {#each users as u}
            <button
              class="user-btn"
              class:active={currentUser === u}
              style="--uc: {userColors[u]}"
              onclick={() => switchUser(u)}
              disabled={switching}
            >{u}</button>
          {/each}
        </div>
      </div>

      <!-- Quick Actions -->
      <div class="panel-section">
        <span class="panel-label">Quick Actions</span>
        <div class="action-grid">
          <button class="action-btn" onclick={doSeedBounty} title="Create bounty with 3 fake submissions">Seed Bounty</button>
          <button class="action-btn" onclick={doRegEval} title="Register current user as evaluator">Reg Evaluator</button>
          <button class="action-btn red" onclick={doReset} title="Wipe all data (test mode only)">Reset All</button>
        </div>
        <div class="reg-row">
          <input type="text" bind:value={regCategory} placeholder="category" />
        </div>
      </div>

      <!-- Faucet -->
      <div class="panel-section">
        <span class="panel-label">Faucet (Test ICP)</span>
        <div class="reg-row">
          <input type="number" bind:value={faucetAmount} placeholder="ICP" min="0.01" step="0.1" />
          <button class="action-btn sm faucet" onclick={doFaucet} disabled={faucetLoading || !testMode}>
            {faucetLoading ? '...' : 'Faucet'}
          </button>
        </div>
      </div>

      <!-- Expire Deadline -->
      <div class="panel-section">
        <span class="panel-label">Expire Deadline</span>
        <div class="reg-row">
          <input type="number" bind:value={expireId} placeholder="Bounty ID" min="0" />
          <button class="action-btn sm" onclick={() => doExpire(expireId)}>Expire</button>
        </div>
      </div>

      {#if status}
        <div class="panel-status">{status}</div>
      {/if}

      <div class="panel-footer">
        <span class="current-id" title={currentPid}>{currentUser} {currentPid ? `(${currentPid})` : ""}</span>
        <button class="refresh-btn" onclick={onrefresh}>↻</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .dev-panel {
    position: fixed; bottom: 16px; left: 16px;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); z-index: 200;
    overflow: hidden; min-width: 52px;
    box-shadow: 0 8px 32px rgba(0,0,0,0.4);
  }
  .dev-panel.collapsed { border-radius: var(--radius); }

  .toggle {
    background: var(--accent); color: #000;
    font-size: 10px; font-weight: 700; letter-spacing: 1px;
    padding: 6px 12px; width: 100%; text-align: left;
    display: flex; align-items: center; gap: 6px;
  }
  .toggle-user {
    font-size: 9px; background: rgba(0,0,0,0.2);
    padding: 1px 6px; border-radius: 4px;
  }
  .test-badge {
    font-size: 8px; background: #22c55e; color: #000;
    padding: 1px 5px; border-radius: 3px; font-weight: 800;
  }

  .panel-content { padding: 10px; width: 280px; }
  .panel-section { margin-bottom: 10px; }

  .panel-label {
    display: block; font-size: 9px; font-weight: 600;
    color: var(--text-muted); text-transform: uppercase;
    letter-spacing: 0.5px; margin-bottom: 6px;
  }

  .mode-btn {
    width: 100%; padding: 7px 12px;
    background: rgba(232,185,49,0.03); border: 1px solid var(--border);
    border-radius: 8px; font-size: 11px; font-weight: 600;
    color: var(--text-muted); transition: all 0.15s; cursor: pointer;
  }
  .mode-btn.active {
    background: rgba(34,197,94,0.08); border-color: rgba(34,197,94,0.3);
    color: #4ade80;
  }
  .mode-btn:hover { border-color: rgba(255,255,255,0.15); }

  .user-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 3px; }

  .user-btn {
    background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 5px; padding: 4px 0; font-size: 10px;
    font-weight: 500; color: var(--uc); transition: all 0.12s;
    text-align: center;
  }
  .user-btn:hover:not(:disabled) { background: var(--bg-hover); border-color: var(--uc); }
  .user-btn:disabled { opacity: 0.5; }
  .user-btn.active { background: color-mix(in srgb, var(--uc) 15%, transparent); border-color: var(--uc); }

  .action-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 3px; margin-bottom: 6px; }

  .action-btn {
    background: rgba(168,85,247,0.06); border: 1px solid rgba(168,85,247,0.15);
    border-radius: 5px; padding: 5px 4px; font-size: 10px;
    font-weight: 500; color: #c084fc; transition: all 0.12s;
  }
  .action-btn:hover { background: rgba(168,85,247,0.12); border-color: rgba(168,85,247,0.3); }
  .action-btn.red {
    background: rgba(239,68,68,0.06); border-color: rgba(239,68,68,0.15); color: #f87171;
  }
  .action-btn.red:hover { background: rgba(239,68,68,0.12); border-color: rgba(239,68,68,0.3); }
  .action-btn.sm { padding: 5px 10px; }
  .action-btn.faucet {
    background: rgba(34,197,94,0.08); border-color: rgba(34,197,94,0.2); color: #4ade80;
  }
  .action-btn.faucet:hover { background: rgba(34,197,94,0.15); border-color: rgba(34,197,94,0.35); }
  .action-btn.faucet:disabled { opacity: 0.35; }

  .reg-row { display: flex; gap: 4px; }
  .reg-row input {
    flex: 1; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 5px; padding: 5px 8px; font-size: 11px; color: var(--text);
  }
  .reg-row input:focus { border-color: rgba(168,85,247,0.4); }

  .panel-status { font-size: 10px; color: var(--green); padding: 4px 0; word-break: break-all; }

  .panel-footer {
    display: flex; justify-content: space-between; align-items: center;
    padding-top: 6px; border-top: 1px solid var(--border); margin-top: 6px;
  }
  .current-id {
    font-size: 9px; color: var(--text-muted); font-family: monospace;
    overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 200px;
  }
  .refresh-btn {
    background: none; color: var(--text-muted); font-size: 14px;
    padding: 2px 6px; border-radius: 4px; transition: color 0.12s;
  }
  .refresh-btn:hover { color: var(--text); }
</style>
