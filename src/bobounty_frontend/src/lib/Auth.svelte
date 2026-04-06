<script>
  import { get } from 'svelte/store';
  import { isAuthenticated, actor, login, loginWithGoogle, loginWithMnemonic, generateMnemonic, validateMnemonic, logout, needsPasswordSetup, setSessionPassword, saveEncryptedMnemonic, isPasswordSet, authMethod, pendingRegistration } from '$lib/auth.js';
  import { toastSuccess } from '$lib/toast.svelte.js';
  import CropModal from '$lib/CropModal.svelte';

  let { onauthenticated } = $props();

  // Registration multi-step: 1=profile, 2=avatar, 3=auth, 4=password
  let regStep = $state(1);
  let regNickname = $state('');
  let regBio = $state('');
  let regPromoCode = $state(typeof localStorage !== 'undefined' ? (localStorage.getItem('bobounty_referrer') || '') : '');
  let regAvatarPreview = $state('');
  let regAvatarBytes = $state(null);
  let cropSrc = $state('');
  let pwdInput = $state('');
  let pwdConfirm = $state('');
  let pwdError = $state('');
  let pwdSaving = $state(false);

  let mode = $state('login');
  let showMnemonic = $state(false);
  let mnemonicInput = $state('');
  let mnemonicGenerated = $state('');
  let mnemonicLoading = $state(false);
  let mnemonicStep = $state('choice');
  let warningAccepted = $state(false);
  let verifyInput = $state('');
  let verifyError = $state('');
  let mnemonicRevealed = $state(false);
  let mnemonicCopied = $state(false);
  let error = $state('');

  let iiLoading = $state(false);
  let googleLoading = $state(false);

  let animKey = $state(0);

  // Stash registration data BEFORE login/identity creation, so that when
  // the actor.subscribe in +page.svelte fires ensureProfile(), the data is
  // already available — preventing the race that creates an auto-nick first.
  function stashRegistrationIfNeeded() {
    if (mode === 'register' && regNickname.trim()) {
      pendingRegistration.set({
        nickname: regNickname.trim(),
        bio: regBio.trim(),
        avatarBytes: regAvatarBytes ? [...regAvatarBytes] : null,
        promoCode: regPromoCode.trim() || null,
      });
    }
  }

  // Called after successful login/register auth
  async function onAuthSuccess() {
    if (mode === 'register' && get(authMethod) === 'mnemonic') {
      regStep = 4; return;
    }
    if (onauthenticated) onauthenticated();
  }

  function switchMode(newMode) {
    mode = newMode;
    error = '';
    showMnemonic = false;
    mnemonicStep = 'choice';
    mnemonicGenerated = '';
    mnemonicInput = '';
    warningAccepted = false;
    verifyInput = '';
    verifyError = '';
    mnemonicRevealed = false;
    mnemonicCopied = false;
    regStep = 1; regNickname = ''; regBio = ''; regPromoCode = '';
    regAvatarPreview = ''; regAvatarBytes = null;
    pwdInput = ''; pwdConfirm = ''; pwdError = '';
    animKey++;
  }

  // Step navigation
  function goToAvatar() {
    if (!regNickname.trim()) { error = 'Nickname is required'; return; }
    if (regNickname.trim().length > 50) { error = 'Max 50 characters'; return; }
    error = ''; regStep = 2;
  }
  function goToAuth() { regStep = 3; }

  // Avatar crop
  function handleAvatarSelect(e) {
    const file = e.target?.files?.[0];
    if (!file || !file.type.startsWith('image/')) return;
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = URL.createObjectURL(file);
    if (e.target) e.target.value = '';
  }
  function handleCropReupload(e) {
    const file = e.target?.files?.[0];
    if (!file) return;
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = URL.createObjectURL(file);
    if (e.target) e.target.value = '';
  }
  async function handleCropConfirm(blob) {
    if (cropSrc) URL.revokeObjectURL(cropSrc);
    cropSrc = '';
    regAvatarBytes = new Uint8Array(await blob.arrayBuffer());
    if (regAvatarPreview) URL.revokeObjectURL(regAvatarPreview);
    regAvatarPreview = URL.createObjectURL(blob);
  }
  function handleCropCancel() { if (cropSrc) URL.revokeObjectURL(cropSrc); cropSrc = ''; }
  function removeAvatar() { if (regAvatarPreview) URL.revokeObjectURL(regAvatarPreview); regAvatarPreview = ''; regAvatarBytes = null; }

  // Password step
  async function submitPassword(e) {
    e?.preventDefault();
    pwdError = '';
    if (pwdInput.length < 4) { pwdError = 'Min 4 characters'; return; }
    if (pwdInput !== pwdConfirm) { pwdError = 'Passwords do not match'; return; }
    pwdSaving = true;
    await setSessionPassword(pwdInput);
    const pending = sessionStorage.getItem('bobounty_pending_mnemonic') || localStorage.getItem('bobounty_pending_mnemonic');
    if (pending) {
      await saveEncryptedMnemonic(pending, pwdInput);
      sessionStorage.removeItem('bobounty_pending_mnemonic');
      localStorage.removeItem('bobounty_pending_mnemonic');
    }
    pwdInput = ''; pwdConfirm = ''; pwdSaving = false;
    // Mark step done so form doesn't show again even if navigation fails
    regStep = 99;
    if (onauthenticated) onauthenticated();
  }

  function openMnemonicFlow() {
    showMnemonic = true;
    mnemonicStep = mode === 'register' ? 'warning' : 'enter';
  }

  async function acceptWarningAndGenerate() {
    if (!warningAccepted) return;
    mnemonicLoading = true;
    try {
      mnemonicGenerated = await generateMnemonic();
      mnemonicStep = 'show';
    } catch (e) { error = 'Failed to generate phrase.'; }
    mnemonicLoading = false;
  }

  async function copyMnemonic() {
    const { copyToClipboard } = await import('$lib/utils.js');
    const ok = await copyToClipboard(mnemonicGenerated);
    if (ok) toastSuccess('Copied!');
  }

  function proceedToVerify() {
    verifyInput = '';
    verifyError = '';
    mnemonicStep = 'verify';
  }

  async function verifyAndLogin() {
    const normalized = verifyInput.trim().toLowerCase().replace(/\s+/g, ' ');
    if (normalized !== mnemonicGenerated) {
      verifyError = 'Phrases don\'t match. Please try again.';
      return;
    }
    mnemonicLoading = true;
    try {
      stashRegistrationIfNeeded();
      await loginWithMnemonic(mnemonicGenerated);
      await onAuthSuccess();
    }
    catch (e) { error = 'Authentication failed.'; }
    mnemonicLoading = false;
  }

  async function handleMnemonicLogin() {
    const phrase = mnemonicInput.trim().toLowerCase().replace(/\s+/g, ' ');
    if (!phrase) { error = 'Enter your mnemonic phrase.'; return; }
    const valid = await validateMnemonic(phrase);
    if (!valid) { error = 'Invalid mnemonic (must be 12 valid BIP39 words).'; return; }
    error = '';
    mnemonicLoading = true;
    try { stashRegistrationIfNeeded(); await loginWithMnemonic(phrase); await onAuthSuccess(); }
    catch (e) { error = 'Authentication failed.'; }
    mnemonicLoading = false;
  }

  async function handleII() {
    iiLoading = true; error = '';
    try { stashRegistrationIfNeeded(); await login(); await onAuthSuccess(); } catch (e) { error = 'Internet Identity authentication failed.'; }
    iiLoading = false;
  }

  async function handleGoogle() {
    googleLoading = true; error = '';
    try { stashRegistrationIfNeeded(); await loginWithGoogle(); await onAuthSuccess(); } catch (e) { error = 'Google authentication failed.'; }
    googleLoading = false;
  }

  function anyLoading() { return iiLoading || googleLoading || mnemonicLoading; }
</script>

<div class="auth-page">
  <div class="auth-glow"></div>

  <div class="auth-card">
      {#key animKey}
        <div class="card-content fade-in">
          {#if mode === 'register'}
            <div class="reg-steps">
              {#each [1,2,3,4] as s, i}
                {#if i > 0}<span class="reg-line" class:done={regStep > s - 1}></span>{/if}
                <span class="reg-dot" class:active={regStep === s} class:done={regStep > s}>{s}</span>
              {/each}
            </div>
          {/if}

          <div class="card-icon"><img src="/logo.png" alt="BoBounty" width="72" height="72" /></div>

          <!-- REGISTER STEP 1: Profile -->
          {#if mode === 'register' && regStep === 1}
            <h2>Create your profile</h2>
            <p class="subtitle">How should others see you?</p>
            {#if error}<div class="error-msg">{error}</div>{/if}
            <div class="field"><label>Nickname</label><input type="text" bind:value={regNickname} maxlength="50" placeholder="Your nickname" onkeydown={(e) => { if (e.key === 'Enter') goToAvatar(); }} /></div>
            <div class="field"><label>Bio (optional)</label><textarea class="mnemonic-textarea" bind:value={regBio} maxlength="200" placeholder="Short bio..." rows="2" style="font-family:inherit;"></textarea></div>
            <div class="field"><label>Promo code (optional)</label><input type="text" bind:value={regPromoCode} maxlength="20" placeholder="e.g. DOMINIC" /></div>
            <button class="method-btn ii-btn" onclick={goToAvatar} disabled={!regNickname.trim()}>Continue</button>
            <div class="toggle-mode"><span>Already have an account?</span><button class="link-btn" onclick={() => switchMode('login')}>Sign in</button></div>

          <!-- REGISTER STEP 2: Avatar -->
          {:else if mode === 'register' && regStep === 2}
            <h2>Add a photo</h2>
            <p class="subtitle">Upload a profile picture (optional).</p>
            {#if error}<div class="error-msg">{error}</div>{/if}
            <div style="display:flex;justify-content:center;margin-bottom:1rem;">
              {#if regAvatarPreview}
                <div style="position:relative;">
                  <img src={regAvatarPreview} alt="Avatar" style="width:120px;height:120px;border-radius:50%;object-fit:cover;border:2px solid var(--accent);" />
                  <button style="position:absolute;top:-4px;right:-4px;width:24px;height:24px;background:var(--bg-card);border:1px solid var(--border);border-radius:50%;display:flex;align-items:center;justify-content:center;cursor:pointer;color:var(--text-muted);" onclick={removeAvatar}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
                  </button>
                </div>
              {:else}
                <label style="width:120px;height:120px;border-radius:50%;border:2px dashed rgba(232,185,49,0.2);display:flex;flex-direction:column;align-items:center;justify-content:center;gap:4px;cursor:pointer;color:var(--text-muted);transition:border-color 0.2s;">
                  <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4M17 8l-5-5-5 5M12 3v12"/></svg>
                  <span style="font-size:0.72rem;">Upload</span>
                  <input type="file" accept="image/*" onchange={handleAvatarSelect} hidden />
                </label>
              {/if}
            </div>
            <button class="method-btn ii-btn" onclick={goToAuth}>{regAvatarPreview ? 'Continue' : 'Skip'}</button>
            <button class="mnemonic-back" onclick={() => regStep = 1}>Back</button>

          <!-- REGISTER STEP 4: Password -->
          {:else if mode === 'register' && regStep === 4}
            <h2>Set session password</h2>
            <p class="subtitle">Protects your account on this device.</p>
            {#if pwdError}<div class="error-msg">{pwdError}</div>{/if}
            <form onsubmit={submitPassword}>
              <div class="field"><label>Password</label><input type="password" bind:value={pwdInput} placeholder="Min 4 characters" required minlength="4" /></div>
              <div class="field"><label>Confirm</label><input type="password" bind:value={pwdConfirm} placeholder="Confirm password" required /></div>
              <button type="submit" class="method-btn ii-btn" disabled={pwdSaving}>{pwdSaving ? 'Setting...' : 'Complete Setup'}</button>
            </form>

          <!-- REGISTER STEP 3 (auth) or LOGIN -->
          {:else}
          {#if mode === 'register' && regStep === 3}
            <h2>Secure your account</h2>
            <p class="subtitle">Choose how you want to sign in.</p>
          {:else}
            <h2>Welcome Back</h2>
            <p class="subtitle">Sign in to your account.</p>
          {/if}

          {#if error}<div class="error-msg">{error}</div>{/if}

          <div class="auth-methods">
            <div class="ii-wrapper">
              <button class="method-btn ii-btn" onclick={handleII} disabled={anyLoading()}>
                {#if iiLoading}
                  <div class="spinner-sm"></div> Connecting...
                {:else}
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                    <rect x="3" y="11" width="18" height="11" rx="2"/>
                    <path d="M7 11V7a5 5 0 0 1 10 0v4"/>
                  </svg>
                  Internet Identity
                {/if}
              </button>
              <span class="recommended-hint">
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5"/><path d="M5 12l7-7 7 7"/></svg>
                Recommended
              </span>
            </div>

            <button class="method-btn google-btn" onclick={handleGoogle} disabled={anyLoading()}>
              {#if googleLoading}
                <div class="spinner-sm google-spinner"></div> Connecting...
              {:else}
                <svg viewBox="0 0 24 24" width="20" height="20">
                  <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92a5.06 5.06 0 0 1-2.2 3.32v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.1z"/>
                  <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
                  <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l2.85-2.22.81-.62z"/>
                  <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/>
                </svg>
                Continue with Google
              {/if}
            </button>

            <div class="divider"><span>or use mnemonic phrase</span></div>

            {#if showMnemonic}
              {#if mnemonicStep === 'warning'}
                <div class="mnemonic-warning fade-in">
                  <div class="warning-icon">
                    <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="#f0c840" stroke-width="2"><path d="M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"/><line x1="12" y1="9" x2="12" y2="13"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>
                  </div>
                  <h3>Important Security Warning</h3>
                  <ul class="warning-list">
                    <li>Your mnemonic phrase is the <strong>ONLY</strong> way to access your account. There is no password reset or recovery.</li>
                    <li>If you lose your phrase, your account and all funds are <strong>permanently lost</strong>. No one can help you recover them.</li>
                    <li><strong>Never</strong> share your phrase with anyone. Never enter it on any other website or app.</li>
                    <li>Write it down on paper and store it in a safe place. Do not take a screenshot or save it digitally.</li>
                  </ul>
                  <label class="warning-checkbox">
                    <input type="checkbox" bind:checked={warningAccepted} />
                    <span>I understand that if I lose my mnemonic phrase, I will permanently lose access to my account and funds.</span>
                  </label>
                  <button class="method-btn ii-btn" disabled={!warningAccepted || mnemonicLoading} onclick={acceptWarningAndGenerate}>
                    {mnemonicLoading ? 'Generating...' : 'Generate My Phrase'}
                  </button>
                  <button class="mnemonic-back" onclick={() => { showMnemonic = false; mnemonicStep = 'choice'; }}>Back</button>
                </div>

              {:else if mnemonicStep === 'show'}
                <div class="mnemonic-show fade-in">
                  <h3>Your Secret Phrase</h3>
                  <p class="mnemonic-subtitle">Write down these 12 words in order. This is your only backup.</p>
                  <div class="mnemonic-grid" class:blurred={!mnemonicRevealed}>
                    {#each mnemonicGenerated.split(' ') as word, i}
                      <div class="mnemonic-word">
                        <span class="word-num">{i + 1}</span>
                        <span class="word-text">{word}</span>
                      </div>
                    {/each}
                    {#if !mnemonicRevealed}
                      <button class="reveal-btn" onclick={() => mnemonicRevealed = true}>
                        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>
                        Tap to reveal
                      </button>
                    {/if}
                  </div>
                  <div class="mnemonic-actions">
                    <button class="btn-outline btn-sm" onclick={copyMnemonic}>
                      Copy to clipboard
                    </button>
                  </div>
                  <button class="method-btn ii-btn" onclick={proceedToVerify} disabled={!mnemonicRevealed}>
                    I've saved my phrase
                  </button>
                </div>

              {:else if mnemonicStep === 'verify'}
                <div class="mnemonic-verify fade-in">
                  <h3>Verify Your Phrase</h3>
                  <p class="mnemonic-subtitle">Paste your mnemonic phrase to confirm you saved it correctly.</p>
                  <textarea
                    class="mnemonic-textarea"
                    bind:value={verifyInput}
                    placeholder="Enter your 12 words..."
                    rows="3"
                    spellcheck="false"
                    autocomplete="off"
                    autocapitalize="off"
                  ></textarea>
                  {#if verifyError}<div class="error-msg">{verifyError}</div>{/if}
                  <button class="method-btn ii-btn" onclick={verifyAndLogin} disabled={mnemonicLoading || !verifyInput.trim()}>
                    {mnemonicLoading ? 'Creating account...' : 'Confirm & Create Account'}
                  </button>
                  <button class="mnemonic-back" onclick={() => mnemonicStep = 'show'}>Back</button>
                </div>

              {:else if mnemonicStep === 'enter'}
                <div class="mnemonic-enter fade-in">
                  <h3>Enter Mnemonic Phrase</h3>
                  <p class="mnemonic-subtitle">Enter your 12-word recovery phrase to sign in.</p>
                  <textarea
                    class="mnemonic-textarea"
                    bind:value={mnemonicInput}
                    placeholder="word1 word2 word3 ..."
                    rows="3"
                    spellcheck="false"
                    autocomplete="off"
                    autocapitalize="off"
                  ></textarea>
                  <button class="method-btn ii-btn" onclick={handleMnemonicLogin} disabled={mnemonicLoading || !mnemonicInput.trim()}>
                    {mnemonicLoading ? 'Signing in...' : 'Sign in'}
                  </button>
                  <p class="mnemonic-note">Your phrase never leaves your device.</p>
                  <button class="mnemonic-back" onclick={() => { showMnemonic = false; mnemonicStep = 'choice'; }}>Back</button>
                </div>
              {/if}
            {:else}
              <button class="method-btn mnemonic-btn" onclick={openMnemonicFlow}>
                <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
                  <rect x="3" y="3" width="18" height="18" rx="2"/>
                  <path d="M7 7h.01M11 7h.01M15 7h.01M7 11h.01M11 11h.01M15 11h.01M7 15h.01M11 15h.01M15 15h.01"/>
                </svg>
                Use Mnemonic Phrase
              </button>
            {/if}
          </div>

          {#if mode === 'register' && regStep === 3}
            <button class="mnemonic-back" onclick={() => regStep = 2}>Back</button>
          {/if}

          <div class="toggle-mode">
            {#if mode === 'login'}
              <span>Don't have an account?</span>
              <button class="link-btn" onclick={() => switchMode('register')}>Create one</button>
            {:else if mode === 'register' && regStep === 3}
              <span>Already have an account?</span>
              <button class="link-btn" onclick={() => switchMode('login')}>Sign in</button>
            {/if}
          </div>

          {/if}<!-- close steps -->
        </div>
      {/key}
    </div>
</div>

{#if cropSrc}
  <CropModal imageSrc={cropSrc} onConfirm={handleCropConfirm} onCancel={handleCropCancel} onReupload={handleCropReupload} />
{/if}

<style>
  .auth-page {
    display: flex; align-items: center; justify-content: center;
    min-height: calc(100vh - 200px); padding: 2rem; position: relative;
  }
  .auth-glow {
    position: absolute; top: 0; left: 50%; transform: translateX(-50%);
    width: 500px; height: 400px;
    background: radial-gradient(ellipse, rgba(232,185,49,0.08) 0%, transparent 70%);
    pointer-events: none;
  }
  .auth-card {
    position: relative; background: #1a1a1f;
    border: 1px solid rgba(232,185,49,0.15); border-radius: 20px;
    padding: 2.5rem; width: 100%; max-width: 420px; backdrop-filter: blur(10px);
    box-shadow: 0 0 40px rgba(232,185,49,0.06), 0 20px 60px rgba(0,0,0,0.5);
  }
  .fade-in { animation: fadeSlideIn 0.3s ease-out; }
  @keyframes fadeSlideIn { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: translateY(0); } }

  .card-icon { text-align: center; font-size: 2rem; margin-bottom: 1rem; }
  .auth-card h2 { text-align: center; margin-bottom: 0.4rem; font-size: 1.5rem; font-weight: 700; color: var(--accent); letter-spacing: -0.02em; }
  .subtitle { text-align: center; color: var(--text-dim); font-size: 0.88rem; margin-bottom: 1.5rem; }

  .loading { text-align: center; padding: 3rem 0; display: flex; flex-direction: column; align-items: center; gap: 1rem; }
  .loading p { color: var(--text-dim); font-size: 0.9rem; }
  .spinner { width: 32px; height: 32px; border: 3px solid rgba(232,185,49,0.2); border-top-color: var(--accent); border-radius: 50%; animation: spin 0.8s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .spinner-sm { width: 18px; height: 18px; border: 2px solid rgba(255,255,255,0.3); border-top-color: currentColor; border-radius: 50%; animation: spin 0.8s linear infinite; }
  .google-spinner { border-color: rgba(0,0,0,0.15); border-top-color: #333; }

  .auth-methods { display: flex; flex-direction: column; gap: 0.65rem; }
  .method-btn {
    width: 100%; padding: 0.8rem 1.25rem; border-radius: 12px; font-size: 0.9rem; font-weight: 600;
    cursor: pointer; border: 1px solid rgba(232,185,49,0.08); display: flex; align-items: center;
    justify-content: center; gap: 0.7rem; transition: all 0.25s cubic-bezier(0.4,0,0.2,1);
  }
  .method-btn:disabled { opacity: 0.6; cursor: not-allowed; transform: none !important; box-shadow: none !important; }
  .google-btn { background: #fff; color: #333; border-color: rgba(232,185,49,0.08); }
  .google-btn:hover:not(:disabled) { background: #f5f5f5; transform: translateY(-2px); box-shadow: 0 4px 15px rgba(0,0,0,0.15); }
  .ii-btn { background: var(--accent); color: #0c0c0e; border-color: transparent; box-shadow: 0 2px 10px rgba(232,185,49,0.15); }
  .ii-btn:hover:not(:disabled) { transform: translateY(-2px); box-shadow: 0 6px 20px rgba(232,185,49,0.35); }
  .mnemonic-btn { background: var(--bg); color: #ccc; border-color: rgba(232,185,49,0.08); }
  .mnemonic-btn:hover:not(:disabled) { background: rgba(232,185,49,0.05); color: var(--accent); transform: translateY(-2px); box-shadow: 0 0 12px rgba(232,185,49,0.08); }

  .ii-wrapper { display: flex; flex-direction: column; gap: 0; }
  .recommended-hint {
    display: flex; align-items: center; justify-content: center; gap: 0.3rem;
    font-size: 0.68rem; font-weight: 600; color: var(--accent); letter-spacing: 0.04em; padding: 0.35rem 0 0;
  }
  .recommended-hint svg { animation: bounce-up 1.5s ease-in-out infinite; }
  @keyframes bounce-up { 0%, 100% { transform: translateY(0); } 50% { transform: translateY(-3px); } }

  .divider { display: flex; align-items: center; gap: 1rem; margin: 0.5rem 0; }
  .divider::before, .divider::after { content: ''; flex: 1; height: 1px; background: rgba(232,185,49,0.08); }
  .divider span { color: var(--text-muted); font-size: 0.78rem; }

  .mnemonic-warning, .mnemonic-show, .mnemonic-verify, .mnemonic-enter { display: flex; flex-direction: column; gap: 0.75rem; }
  .mnemonic-warning h3, .mnemonic-show h3, .mnemonic-verify h3, .mnemonic-enter h3 { font-size: 1rem; font-weight: 700; color: var(--accent); text-align: center; margin: 0; }
  .mnemonic-subtitle { font-size: 0.82rem; color: var(--text-dim); text-align: center; margin: 0; }
  .warning-icon { text-align: center; }
  .warning-list { list-style: none; padding: 0; margin: 0; display: flex; flex-direction: column; gap: 0.5rem; }
  .warning-list li { font-size: 0.82rem; color: #ccc; padding: 0.6rem 0.85rem; background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.12); border-radius: 8px; line-height: 1.4; }
  .warning-list li strong { color: var(--text); }
  .warning-checkbox {
    display: flex; align-items: flex-start; gap: 0.6rem; cursor: pointer;
    padding: 0.75rem; border-radius: 10px; border: 1px solid rgba(232,185,49,0.08);
    background: var(--bg); transition: all 0.2s;
  }
  .warning-checkbox:has(input:checked) { border-color: rgba(34,197,94,0.4); background: rgba(34,197,94,0.06); }
  .warning-checkbox input[type="checkbox"] { width: 18px; height: 18px; margin-top: 1px; flex-shrink: 0; accent-color: #22c55e; cursor: pointer; }
  .warning-checkbox span { font-size: 0.82rem; color: #ccc; line-height: 1.4; }

  .mnemonic-grid {
    display: grid; grid-template-columns: repeat(3, 1fr); gap: 0.5rem;
    padding: 1rem; border-radius: 12px; border: 1px solid rgba(232,185,49,0.08);
    background: rgba(0,0,0,0.3); position: relative; transition: filter 0.3s;
  }
  .mnemonic-grid.blurred { filter: blur(6px); user-select: none; }
  .mnemonic-word { display: flex; align-items: center; gap: 0.4rem; padding: 0.35rem 0.5rem; border-radius: 6px; background: rgba(232,185,49,0.04); }
  .word-num { font-size: 0.65rem; color: var(--text-muted); font-weight: 600; min-width: 16px; }
  .word-text { font-size: 0.85rem; color: #e0e0e0; font-family: 'SF Mono','Fira Code',monospace; }
  .reveal-btn {
    position: absolute; inset: 0; display: flex; align-items: center; justify-content: center; gap: 0.5rem;
    background: transparent; border: none; color: var(--accent); font-size: 0.9rem; font-weight: 600; cursor: pointer; z-index: 2; filter: none;
  }
  .mnemonic-actions { display: flex; justify-content: center; }
  .btn-outline { background: transparent; border: 1px solid rgba(232,185,49,0.08); color: #aaa; padding: 0.4rem 1rem; border-radius: 8px; font-size: 0.82rem; cursor: pointer; transition: all 0.2s; }
  .btn-outline:hover { border-color: rgba(232,185,49,0.15); color: var(--accent); background: rgba(232,185,49,0.05); }
  .btn-sm { font-size: 0.78rem; padding: 0.35rem 0.85rem; }
  .mnemonic-textarea {
    width: 100%; padding: 0.75rem 1rem; background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08); border-radius: 10px;
    color: #e0e0e0; font-size: 0.9rem; font-family: 'SF Mono','Fira Code',monospace; resize: none; line-height: 1.6;
  }
  .mnemonic-textarea:focus { outline: none; border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1), 0 0 15px rgba(232,185,49,0.05); }
  .mnemonic-textarea::placeholder { color: #444; }
  .mnemonic-note { font-size: 0.72rem; color: var(--text-muted); text-align: center; margin: 0; }
  .mnemonic-back { background: none; border: none; color: #666; font-size: 0.82rem; cursor: pointer; padding: 0.25rem; text-align: center; transition: all 0.2s; }
  .mnemonic-back:hover { color: var(--accent); }

  .field { display: flex; flex-direction: column; gap: 0.35rem; margin-bottom: 0.65rem; }
  .field label { font-size: 0.82rem; color: var(--accent); opacity: 0.6; font-weight: 500; text-transform: uppercase; letter-spacing: 0.04em; }
  .field input {
    padding: 0.75rem 1rem; background: var(--bg); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 10px; color: #e0e0e0; font-size: 0.95rem; transition: all 0.2s;
  }
  .field input:focus { outline: none; border-color: var(--accent); background: rgba(232,185,49,0.04); box-shadow: 0 0 0 3px rgba(232,185,49,0.1), 0 0 15px rgba(232,185,49,0.05); }
  .field input::placeholder { color: #444; }

  .error-msg {
    color: #f87171; font-size: 0.85rem; padding: 0.65rem 0.85rem;
    background: rgba(248,113,113,0.08); border: 1px solid rgba(248,113,113,0.15);
    border-radius: 10px; margin-bottom: 0.75rem; animation: fadeSlideIn 0.25s ease-out;
  }

  .toggle-mode {
    text-align: center; margin-top: 1.5rem; padding-top: 1.5rem;
    border-top: 1px solid rgba(232,185,49,0.08); font-size: 0.88rem; color: #666;
    display: flex; gap: 0.4rem; justify-content: center;
  }
  .link-btn { background: none; border: none; color: var(--accent); font-size: 0.88rem; font-weight: 600; cursor: pointer; padding: 0; transition: color 0.2s; }
  .link-btn:hover { color: #fcd34d; }

  /* Registration steps */
  .reg-steps { display: flex; align-items: center; justify-content: center; margin-bottom: 1rem; }
  .reg-dot {
    width: 28px; height: 28px; border-radius: 50%; display: flex; align-items: center; justify-content: center;
    font-size: 0.72rem; font-weight: 700; border: 2px solid rgba(232,185,49,0.2); color: var(--text-muted);
  }
  .reg-dot.active { border-color: var(--accent); color: var(--accent); background: rgba(232,185,49,0.1); }
  .reg-dot.done { border-color: #22c55e; color: #22c55e; background: rgba(34,197,94,0.1); }
  .reg-line { width: 32px; height: 2px; background: rgba(232,185,49,0.15); }
  .reg-line.done { background: #22c55e; }
</style>
