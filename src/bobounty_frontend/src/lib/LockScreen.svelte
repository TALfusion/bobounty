<script>
  import { unlockWithPassword, logout } from '$lib/auth.js';

  let password = $state("");
  let error = $state("");
  let loading = $state(false);

  async function unlock() {
    if (!password) return;
    error = "";
    loading = true;
    const ok = await unlockWithPassword(password);
    if (!ok) {
      error = "Wrong password";
      password = "";
    }
    loading = false;
  }

  async function signOut() {
    await logout();
    localStorage.removeItem('bobounty_identity');
    localStorage.removeItem('bobounty_pwd_hash');
    localStorage.removeItem('bobounty_encrypted_mnemonic');
    localStorage.removeItem('bobounty_auth_method');
    window.location.reload();
  }
</script>

<div class="lock">
  <div class="lock-glow"></div>
  <div class="lock-card">
    <div class="lock-icon">
      <img src="/logo.png" alt="BoBounty" width="96" height="96" />
    </div>
    <h1>Welcome back</h1>
    <p class="lock-sub">Enter your password to unlock BoBounty</p>

    {#if error}
      <div class="lock-error">{error}</div>
    {/if}

    <div class="lock-field">
      <input
        type="password"
        bind:value={password}
        placeholder="Password"
        onkeydown={(e) => e.key === "Enter" && unlock()}
        autofocus
      />
    </div>

    <button class="lock-btn" onclick={unlock} disabled={loading || !password}>
      {loading ? "Unlocking..." : "Unlock"}
    </button>

    <button class="lock-signout" onclick={signOut}>
      Sign out and start fresh
    </button>
  </div>
</div>

<style>
  .lock {
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #0c0c0e;
    position: relative;
  }

  .lock-glow {
    position: absolute;
    top: 30%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 500px;
    height: 400px;
    background: radial-gradient(ellipse, rgba(232,185,49,0.06) 0%, transparent 70%);
    pointer-events: none;
  }

  .lock-card {
    position: relative;
    text-align: center;
    width: 360px;
    max-width: 90vw;
    background: #1a1a1f;
    border: 1px solid rgba(232,185,49,0.15);
    border-radius: 20px;
    padding: 2.5rem;
    box-shadow: 0 0 40px rgba(232,185,49,0.06), 0 20px 60px rgba(0,0,0,0.5);
  }

  .lock-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 64px;
    height: 64px;
    background: rgba(232,185,49,0.08);
    border: 1px solid rgba(232,185,49,0.15);
    border-radius: 18px;
    color: var(--accent);
    margin-bottom: 20px;
  }

  .lock-card h1 {
    font-size: 1.5rem;
    font-weight: 700;
    letter-spacing: -0.03em;
    margin-bottom: 6px;
    color: var(--accent);
  }

  .lock-sub {
    font-size: 0.88rem;
    color: var(--text-muted);
    margin-bottom: 28px;
  }

  .lock-error {
    background: rgba(239,68,68,0.08);
    border: 1px solid rgba(239,68,68,0.15);
    color: #f87171;
    font-size: 0.82rem;
    padding: 10px 14px;
    border-radius: 10px;
    margin-bottom: 16px;
  }

  .lock-field {
    margin-bottom: 14px;
  }

  .lock-field input {
    width: 100%;
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: 12px;
    padding: 14px 18px;
    color: var(--text);
    font-size: 1rem;
    text-align: center;
    letter-spacing: 0.1em;
    transition: all 0.2s;
  }
  .lock-field input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px rgba(232,185,49,0.1), 0 0 15px rgba(232,185,49,0.05);
    outline: none;
  }
  .lock-field input:hover {
    border-color: rgba(232,185,49,0.15);
    box-shadow: 0 0 12px rgba(232,185,49,0.08);
  }
  .lock-field input::placeholder {
    color: var(--text-muted);
    letter-spacing: normal;
  }

  .lock-btn {
    width: 100%;
    background: var(--accent);
    color: #0c0c0e;
    padding: 14px;
    border-radius: 12px;
    font-size: 1rem;
    font-weight: 700;
    transition: all 0.2s;
    box-shadow: 0 4px 20px rgba(232,185,49,0.2);
    margin-bottom: 16px;
    border: none;
  }
  .lock-btn:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 25px rgba(232,185,49,0.3);
  }
  .lock-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .lock-signout {
    background: none;
    color: var(--text-muted);
    font-size: 0.78rem;
    padding: 8px;
    transition: all 0.2s;
    border: none;
  }
  .lock-signout:hover {
    color: var(--accent);
    background: rgba(232,185,49,0.05);
  }
</style>
