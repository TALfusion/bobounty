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
      <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
        <rect x="3" y="11" width="18" height="11" rx="2" ry="2"/>
        <path d="M7 11V7a5 5 0 0110 0v4"/>
      </svg>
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
    background: var(--bg);
    position: relative;
  }

  .lock-glow {
    position: absolute;
    top: 30%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: 500px;
    height: 400px;
    background: radial-gradient(ellipse, rgba(245,158,11,0.05) 0%, transparent 70%);
    pointer-events: none;
  }

  .lock-card {
    position: relative;
    text-align: center;
    width: 360px;
    max-width: 90vw;
  }

  .lock-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 64px;
    height: 64px;
    background: rgba(245,158,11,0.08);
    border: 1px solid rgba(245,158,11,0.15);
    border-radius: 18px;
    color: var(--accent);
    margin-bottom: 20px;
  }

  .lock-card h1 {
    font-size: 1.5rem;
    font-weight: 700;
    letter-spacing: -0.03em;
    margin-bottom: 6px;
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
    background: rgba(255,255,255,0.03);
    border: 1px solid var(--border);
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
    box-shadow: 0 0 0 3px var(--accent-glow);
    outline: none;
  }
  .lock-field input::placeholder {
    color: var(--text-muted);
    letter-spacing: normal;
  }

  .lock-btn {
    width: 100%;
    background: linear-gradient(135deg, var(--accent), var(--accent-dark));
    color: #000;
    padding: 14px;
    border-radius: 12px;
    font-size: 1rem;
    font-weight: 700;
    transition: all 0.2s;
    box-shadow: 0 4px 20px rgba(245,158,11,0.2);
    margin-bottom: 16px;
  }
  .lock-btn:hover:not(:disabled) {
    transform: translateY(-1px);
    box-shadow: 0 6px 25px rgba(245,158,11,0.3);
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
    transition: color 0.2s;
  }
  .lock-signout:hover {
    color: var(--red, #ef4444);
  }
</style>
