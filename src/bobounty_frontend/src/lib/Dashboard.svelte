<script>
  import { shortPrincipal, principalToString, toPrincipal, tokenPrices, tokenAmountToFiat, fiatCurrency, FIAT_CURRENCIES, relativeTime, copyToClipboard } from '$lib/utils.js';
  import { TOKENS, parseTokenId, formatTokenAmount, TOKEN_LIST } from '$lib/tokens.js';
  import { balance, refreshBalance, formatBalance } from '$lib/wallet.js';
  import { authMethod, getEncryptedMnemonic, verifySessionPassword, setSessionPassword, saveEncryptedMnemonic, isPasswordSet, logout } from '$lib/auth.js';
  import { isTelegramSubscribed, getTelegramSubscribeLink } from '$lib/notifications.js';
  import { toastSuccess, toastError } from '$lib/toast.svelte.js';
  import Profile from '$lib/Profile.svelte';
  import EvaluatorDashboard from '$lib/EvaluatorDashboard.svelte';
  import EvaluatorLanding from '$lib/EvaluatorLanding.svelte';
  import { onDestroy } from 'svelte';

  let { backend, principal, isEvaluator, nickname: nicknameProp, onback, onnavigate, onprofileupdate } = $props();

  let displayName = $derived(
    (nicknameProp && nicknameProp.trim()) ||
    (profile?.nickname && profile.nickname.trim()) ||
    shortPrincipal(principal)
  );

  let prices = $state({});
  const unsubPrice = tokenPrices.subscribe(v => prices = v);
  onDestroy(() => unsubPrice());

  let userBalance = $state(null);
  const unsubBal = balance.subscribe(v => userBalance = v);
  onDestroy(() => unsubBal());

  let loading = $state(true);
  let profile = $state(null);
  let myBounties = $state([]);
  let mySubmissions = $state([]);
  let reputationMap = $state([]);
  let allBountiesRaw = $state([]);
  let tokenBalances = $state({});

  let tab = $state("hunter-dash");
  let avatarUrl = $state(""); // dashboard | bounties | submissions | judge | settings | profile | profile-settings
  let drawerOpen = $state(false);
  let settingsOpenTab = $state("profile");

  const navItems = [
    // Bounty Hunter
    { id: "hunter-dash", label: "Hunter Dashboard", icon: "M22 11.08V12a10 10 0 11-5.93-9.14M22 4L12 14.01l-3-3", section: "hunter" },
    { id: "submissions", label: "Submissions", icon: "M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4M17 8l-5-5-5 5M12 3v12", section: "hunter" },
    // Bounty Creator
    { id: "creator-dash", label: "Creator Dashboard", icon: "M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2", section: "creator" },
    { id: "bounties", label: "My Bounties", icon: "M19 11H5M12 17l-7-7 7-7", section: "creator" },
    // Judge
    { id: "judge", label: "Judge Dashboard", icon: "M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5", section: "judge" },
    { id: "courtroom", label: "Courtroom", icon: "M3 6l9 4 9-4M3 12l9 4 9-4M3 18l9 4 9-4", section: "judge" },
    // Account
    { id: "affiliate", label: "Invite & Earn", icon: "M16 21v-2a4 4 0 00-4-4H5a4 4 0 00-4 4v2M8.5 3a4 4 0 100 8 4 4 0 000-8zM20 8v6M23 11h-6", section: "account" },
    { id: "profile", label: "Profile", icon: "M20 21v-2a4 4 0 00-4-4H8a4 4 0 00-4 4v2M12 3a4 4 0 100 8 4 4 0 000-8z", section: "account" },
    { id: "settings", label: "Settings", icon: "M12.22 2h-.44a2 2 0 00-2 2v.18a2 2 0 01-1 1.73l-.43.25a2 2 0 01-2 0l-.15-.08a2 2 0 00-2.73.73l-.22.38a2 2 0 00.73 2.73l.15.1a2 2 0 011 1.72v.51a2 2 0 01-1 1.74l-.15.09a2 2 0 00-.73 2.73l.22.38a2 2 0 002.73.73l.15-.08a2 2 0 012 0l.43.25a2 2 0 011 1.73V20a2 2 0 002 2h.44a2 2 0 002-2v-.18a2 2 0 011-1.73l.43-.25a2 2 0 012 0l.15.08a2 2 0 002.73-.73l.22-.39a2 2 0 00-.73-2.73l-.15-.08a2 2 0 01-1-1.74v-.5a2 2 0 011-1.74l.15-.09a2 2 0 00.73-2.73l-.22-.38a2 2 0 00-2.73-.73l-.15.08a2 2 0 01-2 0l-.43-.25a2 2 0 01-1-1.73V4a2 2 0 00-2-2zM12 15a3 3 0 100-6 3 3 0 000 6z", section: "account" },
  ];

  async function loadDashboard() {
    loading = true;
    try {
      const [profileRes, allBounties] = await Promise.all([
        backend.get_my_profile(),
        backend.list_bounties(),
      ]);
      let repRes = [];
      try { repRes = await backend.get_reputation_map(toPrincipal(principal)); } catch {}

      profile = profileRes.length > 0 ? profileRes[0] : null;
      // Update parent nickname if profile loaded
      if (profile?.nickname && onprofileupdate) onprofileupdate(profile.nickname);
      // Load avatar — try all possible formats
      try {
        if (profile?.avatar) {
          let raw = profile.avatar;
          // candid opt blob: [] or [Uint8Array] or [[1,2,3,...]]
          if (Array.isArray(raw) && raw.length > 0) raw = raw[0];
          if (raw && (raw.length || raw.byteLength)) {
            const bytes = new Uint8Array(raw);
            if (bytes.length > 0) {
              if (avatarUrl) URL.revokeObjectURL(avatarUrl);
              avatarUrl = URL.createObjectURL(new Blob([bytes]));
            }
          }
        }
      } catch (e) { console.warn('Avatar load failed:', e); }
      // Retry with delay if profile not found (auth may not be ready yet)
      if (!profile) {
        setTimeout(async () => {
          try {
            const retry = await backend.get_my_profile();
            if (retry.length > 0) {
              profile = retry[0];
              if (profile.visibility) privacySettings = { ...profile.visibility };
              if (profile.nickname) onprofileupdate?.(profile.nickname);
            }
          } catch {}
        }, 1500);
      }
      if (profile?.visibility) privacySettings = { ...profile.visibility };
      if (profile?.nickname) onprofileupdate?.(profile.nickname);
      reputationMap = repRes;

      const pid = principalToString(principal);
      const all = allBounties.map(([id, b]) => ({ ...b, id }));
      allBountiesRaw = all;

      myBounties = all.filter(b => principalToString(b.creator) === pid);
      mySubmissions = all.filter(b =>
        b.commitments.some(([p]) => principalToString(p) === pid)
      );

      // Load token balances
      for (const tk of TOKEN_LIST) {
        try {
          const r = await backend.get_deposit_balance(tk);
          tokenBalances = { ...tokenBalances, [tk]: Number(r) };
        } catch {}
      }
    } catch (e) {
      console.error('Dashboard load failed:', e);
    }
    loading = false;
  }

  function isSettled(b) {
    return b.phase?.Settled !== undefined || b.phase?.Cancelled !== undefined;
  }
  function isActive(b) { return !isSettled(b); }

  function getPhaseLabel(b) {
    const p = b.phase;
    if (p.Commit !== undefined) return "Open";
    if (p.Reveal !== undefined) return "Reveal";
    if (p.ChallengeWindow !== undefined || p.ProposedEvaluation !== undefined) return "Challenge";
    if (p.EvaluatorAcceptance !== undefined) return "Judges";
    if (p.BtsEvaluation !== undefined) return "BTS";
    if (p.Settled !== undefined) return "Settled";
    return "Cancelled";
  }

  function getPhaseColor(b) {
    const label = getPhaseLabel(b);
    const map = { Open: "#22c55e", Reveal: "#f97316", Challenge: "#e8b931", Judges: "#a855f7", BTS: "#ef4444", Settled: "#6b7280", Cancelled: "#6b7280" };
    return map[label] || "#6b7280";
  }

  async function copyPrincipal() {
    const ok = await copyToClipboard(principalToString(principal));
    if (ok) toastSuccess('Copied!'); else toastError('Copy failed');
  }

  // ── Settings state ──
  let settingsSection = $state("main"); // main | security | preferences
  let currentAuthMethod = $state(null);
  const unsubAuth = authMethod.subscribe(v => { currentAuthMethod = v; });
  onDestroy(() => unsubAuth());

  // Security
  let seedPassword = $state("");
  let seedPhrase = $state("");
  let seedError = $state("");
  let seedRevealed = $state(false);
  let seedLoading = $state(false);
  let currentPassword = $state("");
  let newPassword = $state("");
  let confirmPassword = $state("");
  let passwordError = $state("");
  let passwordSuccess = $state(false);
  let passwordLoading = $state(false);

  async function recoverSeed() {
    seedError = ""; seedLoading = true;
    try {
      const m = await getEncryptedMnemonic(seedPassword);
      if (m) { seedPhrase = m; seedRevealed = true; }
      else { seedError = "Wrong password or no saved seed phrase"; }
    } catch { seedError = "Decryption failed"; }
    seedLoading = false;
  }
  async function copySeed() { const ok = await copyToClipboard(seedPhrase); if (ok) toastSuccess('Seed phrase copied!'); else toastError('Copy failed'); }
  function resetSeedState() { seedPassword = ""; seedPhrase = ""; seedError = ""; seedRevealed = false; }

  async function changePassword() {
    passwordError = ""; passwordSuccess = false; passwordLoading = true;
    try {
      if (newPassword.length < 6) { passwordError = "Min 6 characters"; passwordLoading = false; return; }
      if (newPassword !== confirmPassword) { passwordError = "Passwords don't match"; passwordLoading = false; return; }
      const valid = await verifySessionPassword(currentPassword);
      if (!valid) { passwordError = "Current password is incorrect"; passwordLoading = false; return; }
      const mnemonic = await getEncryptedMnemonic(currentPassword);
      if (mnemonic) await saveEncryptedMnemonic(mnemonic, newPassword);
      await setSessionPassword(newPassword);
      passwordSuccess = true;
      setTimeout(() => { passwordSuccess = false; currentPassword = ""; newPassword = ""; confirmPassword = ""; }, 2000);
    } catch { passwordError = "Failed to change password"; }
    passwordLoading = false;
  }

  function exportData() {
    const data = { principal: principalToString(principal), profile, reputation: reputationMap, exported_at: new Date().toISOString() };
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a"); a.href = url; a.download = `bobounty-${Date.now()}.json`; a.click();
    URL.revokeObjectURL(url);
  }

  // Withdraw
  let withdrawToken = $state("");
  let withdrawAddr = $state("");
  let withdrawAmount = $state("");
  let withdrawPwd = $state("");
  let withdrawError = $state("");
  let withdrawing = $state(false);
  let withdrawStep = $state(0); // 0=closed, 1=password, 2=form

  function openWithdraw(tk) {
    withdrawToken = tk;
    withdrawAddr = "";
    withdrawAmount = "";
    withdrawPwd = "";
    withdrawError = "";
    withdrawStep = 1;
  }

  async function withdrawVerifyPwd() {
    withdrawError = "";
    if (!withdrawPwd) { withdrawError = "Enter password"; return; }
    const ok = await verifySessionPassword(withdrawPwd);
    if (!ok) { withdrawError = "Wrong password"; return; }
    withdrawStep = 2;
  }

  async function doWithdraw() {
    withdrawError = "";
    if (!withdrawAddr.trim() || withdrawAddr.trim().length < 20) { withdrawError = "Invalid address"; return; }
    const amt = parseFloat(withdrawAmount);
    if (!amt || amt <= 0) { withdrawError = "Invalid amount"; return; }
    withdrawing = true;
    try {
      const e8s = BigInt(Math.round(amt * 1e8));
      await backend.withdraw_to(withdrawAddr.trim(), e8s);
      toastSuccess(`Sent ${withdrawAmount} ${TOKENS[withdrawToken].symbol}`);
      withdrawStep = 0;
      // Refresh balance
      try {
        const r = await backend.get_deposit_balance(withdrawToken);
        tokenBalances = { ...tokenBalances, [withdrawToken]: Number(r) };
      } catch {}
    } catch (e) {
      withdrawError = (e.message || String(e)).slice(0, 120);
    }
    withdrawing = false;
  }

  // Privacy
  let privacySettings = $state({ show_total_earned: true, show_total_spent: true, show_submitted: true, show_won: true, show_win_rate: true, show_created: true, show_bounty_history: true });
  let savingPrivacy = $state(false);

  function togglePrivacy(key) {
    privacySettings = { ...privacySettings, [key]: !privacySettings[key] };
  }

  async function savePrivacy() {
    savingPrivacy = true;
    try {
      await backend.update_profile(
        profile?.nickname || displayName,
        profile?.avatar_url || "",
        profile?.bio || "",
        privacySettings
      );
      toastSuccess("Privacy settings saved");
    } catch (e) { console.error(e); }
    savingPrivacy = false;
  }

  // Affiliate
  let refStats = $state(null);
  let refLoading = $state(false);
  let refCopied = $state(false);
  let promoCodeInput = $state('');
  let promoCreating = $state(false);
  let promoError = $state('');

  let inviteLink = $derived.by(() => {
    const origin = typeof window !== 'undefined' ? window.location.origin : '';
    const raw = refStats?.promo_code;
    const code = Array.isArray(raw) ? raw[0] : raw;
    if (code) return `${origin}/?ref=${code}`;
    if (principal) return `${origin}/?ref=${principalToString(principal)}`;
    return '';
  });

  async function createPromoCode() {
    const code = promoCodeInput.trim();
    if (!code) { promoError = 'Enter a code'; return; }
    if (code.length < 3) { promoError = 'Min 3 characters'; return; }
    if (code.length > 20) { promoError = 'Max 20 characters'; return; }
    if (!/^[a-zA-Z0-9_]+$/.test(code)) { promoError = 'Only letters, numbers, underscore'; return; }
    promoCreating = true; promoError = '';
    try {
      await backend.create_promo_code(code);
      await loadReferralStats();
      promoCodeInput = '';
    } catch (e) {
      const msg = e.message || String(e);
      promoError = msg.includes('already taken') ? 'This code is already taken' : msg.includes('already have') ? 'You already have a promo code' : 'Failed to create code';
    }
    promoCreating = false;
  }

  async function loadReferralStats() {
    refLoading = true;
    try { refStats = await backend.get_my_referral_stats(); } catch { refStats = null; }
    refLoading = false;
  }
  async function copyRefLink() {
    const ok = await copyToClipboard(inviteLink);
    if (ok) {
      refCopied = true;
      toastSuccess('Referral link copied!');
      setTimeout(() => refCopied = false, 2000);
    } else { toastError('Copy failed'); }
  }

  // Telegram
  let tgSubscribed = $state(false);
  let tgChecking = $state(false);
  async function checkTg() {
    tgChecking = true;
    try { tgSubscribed = await isTelegramSubscribed(principalToString(principal)); } catch {}
    tgChecking = false;
  }

  let activeBounties = $derived(myBounties.filter(isActive));
  let settledBounties = $derived(myBounties.filter(isSettled));
  let totalEarned = $derived(profile?.total_earned ?? 0);
  let avgReputation = $derived(reputationMap.length > 0
    ? reputationMap.reduce((s, [,m]) => s + m, 0) / reputationMap.length : 0
  );

  $effect(() => { if (principal) { loadDashboard(); checkTg(); loadReferralStats(); } });
</script>

<div class="dash-full">
  <!-- Drawer overlay (mobile only) -->
  {#if drawerOpen}
    <div class="drawer-backdrop" onclick={() => drawerOpen = false}></div>
  {/if}

  <!-- Left sidebar / drawer -->
  <aside class="dash-side" class:drawer-open={drawerOpen}>
    <div class="side-header">
      <div class="side-user">
        {#if avatarUrl}
          <img class="side-avatar-img" src={avatarUrl} alt="" />
        {:else}
          <div class="side-avatar">{displayName[0].toUpperCase()}</div>
        {/if}
        <div class="side-user-text">
          <span class="side-user-name">{displayName}</span>
          <button class="side-user-pid" onclick={copyPrincipal}>
            {shortPrincipal(principal)}
            <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"/></svg>
          </button>
        </div>
      </div>
    </div>

    <nav class="side-nav">
      {#each [
        { key: 'hunter', label: 'Bounty Hunter' },
        { key: 'creator', label: 'Bounty Creator' },
        { key: 'judge', label: 'Judge' },
        { key: 'account', label: 'Account' },
      ] as group, gi}
        {#if gi > 0}<div class="side-divider"></div>{/if}
        <span class="side-label">{group.label}</span>
        {#each navItems.filter(i => i.section === group.key) as item}
          <button class="side-item" class:active={tab === item.id} onclick={() => { tab = item.id; drawerOpen = false; }}>
            <div class="side-icon"><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8"><path d="{item.icon}"/></svg></div>
            <span>{item.label}</span>
          </button>
        {/each}
      {/each}
    </nav>

    <div class="side-footer">
      <button class="side-back-btn" onclick={onback}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>
        Back to Bounties
      </button>
    </div>
  </aside>

  <!-- Main content -->
  <div class="dash-main">
    <!-- Mobile header with hamburger (hidden on desktop via CSS) -->
    <div class="dash-mobile-header">
      <button class="dash-hamburger" onclick={() => drawerOpen = !drawerOpen} aria-label="Menu">
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 12h18M3 6h18M3 18h18"/></svg>
      </button>
      <span class="dash-mobile-title">{navItems.find(i => i.id === tab)?.label || 'Dashboard'}</span>
    </div>

    {#if loading}
      <div class="loading-center">
        <div class="spinner"></div>
      </div>
    {:else}

    <!-- ═══ TAB: Hunter Dashboard ═══ -->
    {#if tab === "hunter-dash"}
      {@const wonCount = mySubmissions.filter(b => b.payouts?.some(([p]) => principalToString(p) === principalToString(principal) && Number(b.payouts.find(([pp]) => principalToString(pp) === principalToString(principal))?.[1] || 0) > 0)).length}
      {@const winRate = mySubmissions.length > 0 ? Math.round(wonCount / mySubmissions.length * 100) : 0}
      {@const totalEarned = mySubmissions.reduce((sum, b) => { const p = b.payouts?.find(([pp]) => principalToString(pp) === principalToString(principal)); return sum + (p ? Number(p[1]) : 0); }, 0)}

      <div class="stat-row">
        <div class="s-card">
          <div class="s-icon" style="background: rgba(34,197,94,0.08); color: #22c55e">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 1v22M17 5H9.5a3.5 3.5 0 000 7h5a3.5 3.5 0 010 7H6"/></svg>
          </div>
          <div>
            <span class="s-val">{(totalEarned / 1e8).toFixed(2)} <small>ICP</small></span>
            <span class="s-label">Total Earned</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(96,165,250,0.08); color: #60a5fa">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
          </div>
          <div>
            <span class="s-val">{mySubmissions.length}</span>
            <span class="s-label">Submitted</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(34,197,94,0.08); color: #22c55e">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><path d="M22 4L12 14.01l-3-3"/></svg>
          </div>
          <div>
            <span class="s-val">{wonCount}</span>
            <span class="s-label">Won</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(232,185,49,0.06); color: var(--accent)">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>
          </div>
          <div>
            <span class="s-val">{winRate}%</span>
            <span class="s-label">Win Rate</span>
          </div>
        </div>
      </div>

      <!-- Recent submissions -->
      <div class="card">
        <div class="card-head">
          <h3>Recent Submissions</h3>
          <button class="card-link" onclick={() => tab = "submissions"}>View All &rarr;</button>
        </div>
        {#if mySubmissions.length === 0}
          <p class="empty-hint">No submissions yet. Browse bounties to find work.</p>
        {:else}
          {#each mySubmissions.slice(0, 5) as b}
            <button class="list-item" onclick={() => onnavigate?.('detail', b.id)}>
              <span class="li-title">{b.description?.slice(0, 60) || `Bounty #${b.id}`}</span>
              <span class="li-phase" style="color: {getPhaseColor(b)}">{getPhaseLabel(b)}</span>
            </button>
          {/each}
        {/if}
      </div>

    <!-- ═══ TAB: Creator Dashboard ═══ -->
    {:else if tab === "creator-dash"}
      <div class="stat-row">
        <div class="s-card">
          <div class="s-icon" style="background: rgba(232,185,49,0.08); color: var(--accent)">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 1v22M17 5H9.5a3.5 3.5 0 000 7h5a3.5 3.5 0 010 7H6"/></svg>
          </div>
          <div>
            <span class="s-val">{formatBalance(userBalance)} <small>ICP</small></span>
            {#if userBalance != null && tokenAmountToFiat(userBalance, 'ICP', prices)}
              <span class="s-sub">{tokenAmountToFiat(userBalance, 'ICP', prices)}</span>
            {/if}
            <span class="s-label">Balance</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(34,197,94,0.08); color: #22c55e">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2"/></svg>
          </div>
          <div>
            <span class="s-val">{myBounties.length}</span>
            <span class="s-label">Created</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(96,165,250,0.08); color: #60a5fa">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>
          </div>
          <div>
            <span class="s-val">{activeBounties.length}</span>
            <span class="s-label">Active</span>
          </div>
        </div>
        <div class="s-card">
          <div class="s-icon" style="background: rgba(34,197,94,0.08); color: #22c55e">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><path d="M22 4L12 14.01l-3-3"/></svg>
          </div>
          <div>
            <span class="s-val">{settledBounties.length}</span>
            <span class="s-label">Settled</span>
          </div>
        </div>
      </div>

      <!-- Recent bounties -->
      <div class="card">
        <div class="card-head">
          <h3>Recent Bounties</h3>
          <button class="card-link" onclick={() => tab = "bounties"}>View All &rarr;</button>
        </div>
        {#if myBounties.length === 0}
          <p class="empty-hint">You haven't created any bounties yet.</p>
          <button class="btn-accent" onclick={() => onnavigate?.('create')}>+ Create Bounty</button>
        {:else}
          {#each myBounties.slice(0, 5) as b}
            <button class="list-item" onclick={() => onnavigate?.('detail', b.id)}>
              <span class="li-title">{b.description?.slice(0, 60) || `Bounty #${b.id}`}</span>
              <span class="li-phase" style="color: {getPhaseColor(b)}">{getPhaseLabel(b)}</span>
            </button>
          {/each}
        {/if}
      </div>

      <!-- Balances -->
      <div class="card">
        <h3>Balances</h3>
        <div class="bal-list">
          {#each TOKEN_LIST as tk}
            {@const bal = tokenBalances[tk] ?? 0}
            <div class="bal-row">
              <span class="bal-sym">{TOKENS[tk].symbol}</span>
              <span class="bal-val">{formatTokenAmount(bal, tk)}</span>
              {#if bal > 0 && tokenAmountToFiat(bal, tk, prices)}
                <span class="bal-fiat">{tokenAmountToFiat(bal, tk, prices)}</span>
              {/if}
            </div>
          {/each}
        </div>
      </div>

    <!-- ═══ TAB: My Bounties ═══ -->
    {:else if tab === "bounties"}
      <h2 class="tab-title">My Bounties <span class="tab-count">{myBounties.length}</span></h2>
      {#if myBounties.length === 0}
        <div class="empty-card">
          <p>You haven't created any bounties yet.</p>
          <button class="btn-accent" onclick={() => onnavigate?.('create')}>+ Create Bounty</button>
        </div>
      {:else}
        <div class="table-card">
          <div class="t-head">
            <span class="t-col id">ID</span>
            <span class="t-col phase">Phase</span>
            <span class="t-col cat">Category</span>
            <span class="t-col amount">Amount</span>
            <span class="t-col subs">Subs</span>
          </div>
          {#each myBounties as b}
            {@const tk = parseTokenId(b.token)}
            <button class="t-row" onclick={() => onnavigate?.('detail', b.id)}>
              <span class="t-col id">#{Number(b.id)}</span>
              <span class="t-col phase"><span class="phase-dot" style="background: {getPhaseColor(b)}"></span>{getPhaseLabel(b)}</span>
              <span class="t-col cat">{b.category || '—'}</span>
              <span class="t-col amount">{formatTokenAmount(b.amount, tk)} {TOKENS[tk].symbol}</span>
              <span class="t-col subs">{b.commitments.length}</span>
            </button>
          {/each}
        </div>
      {/if}

    <!-- ═══ TAB: Submissions ═══ -->
    {:else if tab === "submissions"}
      <h2 class="tab-title">My Submissions <span class="tab-count">{mySubmissions.length}</span></h2>
      {#if mySubmissions.length === 0}
        <div class="empty-card">
          <p>You haven't submitted solutions to any bounties yet.</p>
          <button class="btn-accent" onclick={() => onback?.()}>Browse Bounties</button>
        </div>
      {:else}
        <div class="table-card">
          <div class="t-head">
            <span class="t-col id">Bounty</span>
            <span class="t-col phase">Phase</span>
            <span class="t-col cat">Category</span>
            <span class="t-col amount">Reward</span>
            <span class="t-col subs">Creator</span>
          </div>
          {#each mySubmissions as b}
            {@const tk = parseTokenId(b.token)}
            <button class="t-row" onclick={() => onnavigate?.('detail', b.id)}>
              <span class="t-col id">#{Number(b.id)}</span>
              <span class="t-col phase"><span class="phase-dot" style="background: {getPhaseColor(b)}"></span>{getPhaseLabel(b)}</span>
              <span class="t-col cat">{b.category || '—'}</span>
              <span class="t-col amount">{formatTokenAmount(b.amount, tk)} {TOKENS[tk].symbol}</span>
              <span class="t-col subs">{shortPrincipal(b.creator)}</span>
            </button>
          {/each}
        </div>
      {/if}

    <!-- ═══ TAB: Judge ═══ -->
    {:else if tab === "judge"}
      <div class="embed-view">
        {#if isEvaluator}
          <EvaluatorDashboard {backend} {principal} onback={() => tab = "hunter-dash"} onnavigate={(id) => onnavigate?.('detail', id)} />
        {:else}
          <EvaluatorLanding {backend} {principal} onback={() => tab = "hunter-dash"} ongotodashboard={() => { isEvaluator = true; }} />
        {/if}
      </div>

    <!-- ═══ TAB: Courtroom ═══ -->
    {:else if tab === "courtroom"}
      <h2 class="tab-title">Courtroom</h2>

      {#if !isEvaluator}
        <div class="empty-card">
          <p>You need to be a registered judge to access the courtroom.</p>
          <button class="btn-accent" onclick={() => tab = "judge"}>Become a Judge</button>
        </div>
      {:else}
        {@const pendingAccept = allBountiesRaw.filter(b => b.invited_evaluators?.some(e => principalToString(e) === principalToString(principal)) && !b.evaluators?.some(e => principalToString(e) === principalToString(principal)) && b.phase?.EvaluatorAcceptance)}
        {@const pendingEval = allBountiesRaw.filter(b => b.evaluators?.some(e => principalToString(e) === principalToString(principal)) && !b.evaluator_reports?.some(([e]) => principalToString(e) === principalToString(principal)) && b.phase?.BtsEvaluation)}
        {@const completedEvals = allBountiesRaw.filter(b => b.evaluator_reports?.some(([e]) => principalToString(e) === principalToString(principal)))}

        <!-- Pending invitations -->
        <div class="card">
          <div class="card-head">
            <h3>Pending Invitations</h3>
            {#if pendingAccept.length > 0}<span class="badge-count">{pendingAccept.length}</span>{/if}
          </div>
          {#if pendingAccept.length === 0}
            <p class="empty-hint">No pending invitations. You'll be notified when selected for a case.</p>
          {:else}
            {#each pendingAccept as b}
              <div class="court-case">
                <div class="court-case-info">
                  <button class="li-title" onclick={() => onnavigate?.('detail', b.id)}>{b.description?.slice(0, 80) || `Bounty #${b.id}`}</button>
                  <div class="court-meta">
                    <span class="court-amount">{formatTokenAmount(Number(b.amount), parseTokenId(b.token))} {TOKENS[parseTokenId(b.token)]?.symbol}</span>
                    <span class="court-cat">{b.category}</span>
                    <span class="court-subs">{b.commitments?.length || 0} submissions</span>
                  </div>
                </div>
                <button class="btn-accent court-accept" onclick={async () => { try { await backend.accept_evaluation(b.id); await loadDashboard(); } catch(e) { console.error(e); } }}>
                  Accept (5% bond)
                </button>
              </div>
            {/each}
          {/if}
        </div>

        <!-- Cases awaiting your evaluation -->
        <div class="card">
          <div class="card-head">
            <h3>Evaluate Now</h3>
            {#if pendingEval.length > 0}<span class="badge-count">{pendingEval.length}</span>{/if}
          </div>
          {#if pendingEval.length === 0}
            <p class="empty-hint">No cases awaiting your evaluation.</p>
          {:else}
            {#each pendingEval as b}
              <div class="court-case">
                <div class="court-case-info">
                  <button class="li-title" onclick={() => onnavigate?.('detail', b.id)}>{b.description?.slice(0, 80) || `Bounty #${b.id}`}</button>
                  <div class="court-meta">
                    <span class="court-amount">{formatTokenAmount(Number(b.amount), parseTokenId(b.token))} {TOKENS[parseTokenId(b.token)]?.symbol}</span>
                    <span class="court-subs">{b.evaluator_reports?.length || 0}/{b.evaluators?.length || 0} reports</span>
                  </div>
                </div>
                <button class="btn-accent" onclick={() => onnavigate?.('detail', b.id)}>
                  Evaluate
                </button>
              </div>
            {/each}
          {/if}
        </div>

        <!-- Completed cases -->
        <div class="card">
          <div class="card-head">
            <h3>Completed Cases</h3>
            <span class="tab-count">{completedEvals.length}</span>
          </div>
          {#if completedEvals.length === 0}
            <p class="empty-hint">No completed evaluations yet.</p>
          {:else}
            {#each completedEvals.slice(0, 10) as b}
              <button class="list-item" onclick={() => onnavigate?.('detail', b.id)}>
                <span class="li-title">{b.description?.slice(0, 60) || `Bounty #${b.id}`}</span>
                <span class="li-phase" style="color: {getPhaseColor(b)}">{getPhaseLabel(b)}</span>
              </button>
            {/each}
          {/if}
        </div>
      {/if}

    <!-- ═══ TAB: Affiliate ═══ -->
    {:else if tab === "affiliate"}
      <h2 class="tab-title">Promo Code & Referrals</h2>

      <!-- Promo Code -->
      <div class="card">
        <h3>Your Promo Code</h3>
        {#if (Array.isArray(refStats?.promo_code) ? refStats.promo_code[0] : refStats?.promo_code)}
          {@const pc = Array.isArray(refStats.promo_code) ? refStats.promo_code[0] : refStats.promo_code}
          <div class="promo-display">
            <span class="promo-code-big">{pc}</span>
            <button class="btn-accent btn-sm" onclick={async () => { const ok = await copyToClipboard(pc); if (ok) toastSuccess('Code copied!'); else toastError('Copy failed'); }}>Copy Code</button>
          </div>
        {:else}
          <p class="sec-desc">Create a custom promo code. People can use it when signing up.</p>
          {#if promoError}<div class="promo-error">{promoError}</div>{/if}
          <div class="promo-create-row">
            <input type="text" class="promo-input" bind:value={promoCodeInput} maxlength="20" placeholder="e.g. DOMINIC"
              onkeydown={(e) => { if (e.key === 'Enter') createPromoCode(); }} />
            <button class="btn-accent" onclick={createPromoCode} disabled={promoCreating || !promoCodeInput.trim()}>
              {promoCreating ? 'Creating...' : 'Create'}
            </button>
          </div>
          <span class="promo-hint">3-20 characters, letters/numbers/underscore</span>
        {/if}
      </div>

      <!-- Referral Link -->
      <div class="card">
        <h3>Your Link</h3>
        <p class="sec-desc">Share this link. You earn 50% of platform fees from their activity for 3 months.</p>
        <div class="ref-link-row">
          <code class="ref-link">{inviteLink}</code>
          <button class="btn-accent btn-sm" onclick={copyRefLink}>{refCopied ? 'Copied!' : 'Copy'}</button>
        </div>
      </div>

      <!-- Stats -->
      <div class="card">
        <h3>Stats</h3>
        {#if refLoading}
          <p class="sec-desc">Loading...</p>
        {:else if refStats}
          <div class="stat-row sm">
            <div class="s-card"><div><span class="s-val">{Number(refStats.total_referrals)}</span><span class="s-label">Total Invites</span></div></div>
            <div class="s-card"><div><span class="s-val">{Number(refStats.active_referrals)}</span><span class="s-label">Active (3 mo)</span></div></div>
            <div class="s-card"><div><span class="s-val">{refStats.total_earned?.length > 0 ? refStats.total_earned.map(([t, a]) => `${(Number(a) / 1e8).toFixed(4)} ${t}`).join(', ') : '0'}</span><span class="s-label">Earned</span></div></div>
          </div>

          <!-- Referred Users -->
          {#if refStats.referred_users?.length > 0}
            <h4 class="ref-users-title">Referred Users</h4>
            <div class="ref-users-list">
              {#each refStats.referred_users as user}
                <div class="ref-user-row">
                  <span class="ref-user-name">{user.nickname || shortPrincipal(user.principal)}</span>
                  <span class="ref-user-stat">{Number(user.bounties_created)} created, {Number(user.bounties_submitted)} submitted</span>
                </div>
              {/each}
            </div>
          {/if}
        {:else}
          <p class="sec-desc">No referrals yet.</p>
        {/if}
      </div>

      <!-- How it works -->
      <div class="card">
        <h3>How it works</h3>
        <div class="aff-steps">
          <div class="aff-step"><span class="aff-num">1</span>Create your promo code</div>
          <div class="aff-step"><span class="aff-num">2</span>Share the link or code with friends</div>
          <div class="aff-step"><span class="aff-num">3</span>They enter the code during sign up</div>
          <div class="aff-step"><span class="aff-num">4</span>You earn 50% of platform fees for 3 months</div>
        </div>
      </div>

    <!-- ═══ TAB: Profile ═══ -->
    {:else if tab === "profile"}
      <div class="embed-view">
        <Profile {backend} {principal} isOwn={true} onback={() => { loadDashboard(); tab = "dashboard"; }} onbountyclick={(b) => onnavigate?.('detail', b.id)} />
      </div>

    <!-- ═══ TAB: Settings ═══ -->
    {:else if tab === "settings"}
      <h2 class="tab-title">Settings</h2>

      <!-- Account -->
      <div class="card">
        <h3>Account</h3>
        <div class="setting-row">
          <span class="setting-label">Principal</span>
          <button class="setting-val mono" onclick={copyPrincipal}>
            {principalToString(principal)}
            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1"/></svg>
          </button>
        </div>
        <div class="setting-row">
          <span class="setting-label">Nickname</span>
          <span class="setting-val">{displayName}</span>
        </div>
        <div class="setting-row">
          <span class="setting-label">Auth Method</span>
          <span class="setting-val">{currentAuthMethod === "mnemonic" ? "Seed Phrase" : currentAuthMethod === "ii" ? "Internet Identity" : currentAuthMethod === "nfid" ? "NFID" : currentAuthMethod === "dev" ? "Dev Mode" : currentAuthMethod || "Unknown"}</span>
        </div>
        {#if profile}
          <div class="setting-row">
            <span class="setting-label">Bounties Created</span>
            <span class="setting-val">{Number(profile.bounties_created)}</span>
          </div>
          <div class="setting-row">
            <span class="setting-label">Solutions Submitted</span>
            <span class="setting-val">{Number(profile.bounties_submitted)}</span>
          </div>
          <div class="setting-row">
            <span class="setting-label">Bounties Won</span>
            <span class="setting-val">{Number(profile.bounties_won)}</span>
          </div>
          <div class="setting-row">
            <span class="setting-label">Evaluations Done</span>
            <span class="setting-val">{Number(profile.evaluations_done)}</span>
          </div>
        {/if}
      </div>

      <!-- Privacy -->
      <div class="card">
        <h3>Privacy</h3>
        <p class="sec-desc">Choose what others can see on your public profile.</p>
        {#if profile}
          {#each [
            ['show_total_earned', 'Total Earned'],
            ['show_total_spent', 'Total Spent'],
            ['show_submitted', 'Submissions Count'],
            ['show_won', 'Wins Count'],
            ['show_win_rate', 'Win Rate'],
            ['show_created', 'Created Count'],
            ['show_bounty_history', 'Bounty History'],
          ] as [key, label]}
            <button class="privacy-toggle" class:on={privacySettings[key]} onclick={() => togglePrivacy(key)}>
              <span>{label}</span>
              <div class="toggle-track"><div class="toggle-thumb"></div></div>
            </button>
          {/each}
          <button class="btn-accent" style="margin-top:12px" onclick={savePrivacy} disabled={savingPrivacy}>{savingPrivacy ? "Saving..." : "Save Privacy"}</button>
        {:else}
          <p class="sec-desc">Create a profile first.</p>
        {/if}
      </div>

      <!-- Notifications -->
      <div class="card">
        <h3>Notifications</h3>
        <div class="sec-block">
          <span class="setting-label">Telegram</span>
          <p class="sec-desc">Get notified about bounty events directly in Telegram.</p>
          {#if tgChecking}
            <p class="sec-desc">Checking...</p>
          {:else if tgSubscribed}
            <div style="display:flex;align-items:center;gap:10px">
              <span style="color:var(--green);font-size:0.85rem;font-weight:600">Connected</span>
              <a href={getTelegramSubscribeLink(principalToString(principal))} target="_blank" rel="noopener" class="btn-outline" style="font-size:0.78rem;text-decoration:none">Manage</a>
            </div>
          {:else}
            <a href={getTelegramSubscribeLink(principalToString(principal))} target="_blank" rel="noopener" class="btn-accent" style="display:inline-flex;margin-top:4px;font-size:0.82rem;text-decoration:none" onclick={() => setTimeout(checkTg, 5000)}>
              Connect Telegram
            </a>
          {/if}
        </div>
      </div>

      <!-- Display -->
      <div class="card">
        <h3>Display</h3>
        <div class="sec-block">
          <span class="setting-label">Fiat Currency</span>
          <p class="sec-desc">Token amounts show equivalent in your chosen currency.</p>
          <div class="currency-grid">
            {#each Object.entries(FIAT_CURRENCIES) as [key, cur]}
              <button class="currency-chip" class:selected={$fiatCurrency === key} onclick={() => $fiatCurrency = key}>
                <span class="cur-symbol">{cur.symbol}</span>
                <span class="cur-code">{cur.code}</span>
              </button>
            {/each}
          </div>
        </div>
      </div>

      <!-- Security -->
      <div class="card">
        <h3>Security</h3>

        {#if currentAuthMethod === "mnemonic"}
          <div class="sec-block">
            <span class="setting-label">Recovery Phrase</span>
            <p class="sec-desc">View your 12-word seed phrase to back up your account. Never share it with anyone.</p>
            {#if !seedRevealed}
              {#if seedError}<div class="s-error">{seedError}</div>{/if}
              <div class="sec-input-row">
                <input type="password" class="sec-input" bind:value={seedPassword} placeholder="Enter session password" onkeydown={(e) => e.key === 'Enter' && recoverSeed()} />
                <button class="btn-accent" onclick={recoverSeed} disabled={seedLoading || !seedPassword}>{seedLoading ? "..." : "Reveal"}</button>
              </div>
            {:else}
              <div class="seed-grid">
                {#each seedPhrase.split(" ") as word, i}
                  <div class="seed-word"><span class="seed-num">{i + 1}</span>{word}</div>
                {/each}
              </div>
              <div class="sec-input-row" style="margin-top:10px">
                <button class="btn-accent" onclick={copySeed}>Copy</button>
                <button class="btn-outline" onclick={resetSeedState}>Hide</button>
              </div>
            {/if}
          </div>
          <div class="sec-divider"></div>
        {/if}

        <div class="sec-block">
          <span class="setting-label">Change Password</span>
          <p class="sec-desc">Update the password used to encrypt your session{currentAuthMethod === "mnemonic" ? " and seed phrase" : ""}.</p>
          {#if passwordError}<div class="s-error">{passwordError}</div>{/if}
          {#if passwordSuccess}
            <div class="s-success">Password changed!</div>
          {:else}
            <div class="sec-fields">
              <input type="password" class="sec-input" bind:value={currentPassword} placeholder="Current password" />
              <input type="password" class="sec-input" bind:value={newPassword} placeholder="New password (min 6)" />
              <input type="password" class="sec-input" bind:value={confirmPassword} placeholder="Confirm new password" onkeydown={(e) => e.key === 'Enter' && changePassword()} />
            </div>
            <button class="btn-accent" style="margin-top:10px" onclick={changePassword} disabled={passwordLoading}>{passwordLoading ? "Changing..." : "Update Password"}</button>
          {/if}
        </div>

        <div class="sec-divider"></div>

        <div class="sec-block">
          <span class="setting-label">Export Data</span>
          <p class="sec-desc">Download your profile, stats, and reputation as JSON.</p>
          <button class="btn-outline" onclick={exportData}>Download JSON</button>
        </div>

        <div class="sec-divider"></div>

        <div class="sec-block">
          <span class="setting-label">Danger Zone</span>
          <button class="btn-signout" onclick={async () => { await logout(); onback?.(); }}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 21H5a2 2 0 01-2-2V5a2 2 0 012-2h4"/><polyline points="16 17 21 12 16 7"/><line x1="21" y1="12" x2="9" y2="12"/></svg>
            Sign Out
          </button>
        </div>
      </div>

      <!-- Balances & Withdraw -->
      <div class="card">
        <h3>Balances</h3>
        <div class="bal-list">
          {#each TOKEN_LIST as tk}
            {@const bal = tokenBalances[tk] ?? 0}
            <div class="bal-row">
              <span class="bal-sym">{TOKENS[tk].symbol}</span>
              <span class="bal-val">{formatTokenAmount(bal, tk)}</span>
              {#if bal > 0 && tokenAmountToFiat(bal, tk, prices)}
                <span class="bal-fiat">{tokenAmountToFiat(bal, tk, prices)}</span>
              {/if}
              <button class="bal-withdraw" onclick={() => openWithdraw(tk)} disabled={bal <= 0}>Withdraw</button>
            </div>
          {/each}
        </div>

        {#if withdrawStep > 0}
          <div class="withdraw-inline">
            <div class="withdraw-header">
              <h4>Withdraw {TOKENS[withdrawToken]?.symbol}</h4>
              <button class="withdraw-close" onclick={() => withdrawStep = 0}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
              </button>
            </div>

            {#if withdrawStep === 1}
              <p class="sec-desc">Enter your session password to continue.</p>
              {#if withdrawError}<div class="s-error">{withdrawError}</div>{/if}
              <div class="sec-input-row">
                <input type="password" class="sec-input" bind:value={withdrawPwd} placeholder="Session password" onkeydown={(e) => e.key === 'Enter' && withdrawVerifyPwd()} />
                <button class="btn-accent" onclick={withdrawVerifyPwd}>Continue</button>
              </div>

            {:else if withdrawStep === 2}
              {#if withdrawError}<div class="s-error">{withdrawError}</div>{/if}
              <div class="sec-fields">
                <input type="text" class="sec-input" bind:value={withdrawAddr} placeholder="Destination address or principal" />
                <div class="sec-input-row">
                  <input type="number" class="sec-input" step="0.0001" bind:value={withdrawAmount} placeholder="Amount" />
                  <button class="bal-max" onclick={() => {
                    const bal = tokenBalances[withdrawToken] ?? 0;
                    const max = Math.max(0, bal / 1e8 - 0.0001);
                    withdrawAmount = max > 0 ? max.toFixed(4) : "0";
                  }}>MAX</button>
                </div>
                <span class="sec-desc">Available: {formatTokenAmount(tokenBalances[withdrawToken] ?? 0, withdrawToken)} {TOKENS[withdrawToken]?.symbol}</span>
              </div>
              <div class="sec-input-row" style="margin-top:10px">
                <button class="btn-outline" onclick={() => withdrawStep = 0}>Cancel</button>
                <button class="btn-accent" onclick={doWithdraw} disabled={withdrawing}>{withdrawing ? "Sending..." : "Withdraw"}</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}

    {/if}
  </div>
</div>

<style>
  .dash-full {
    display: flex;
    height: calc(100vh - 56px);
    width: 100%;
    position: relative;
  }
  /* Hidden on desktop */
  .drawer-backdrop { display: none; }
  .dash-mobile-header { display: none; }

  /* ── Sidebar ── */
  .dash-side {
    width: 230px; flex-shrink: 0;
    background: var(--bg-card);
    border-right: 1px solid var(--border);
    display: flex; flex-direction: column;
    padding: 0;
    overflow-y: auto;
  }

  .side-header {
    padding: 20px 18px 16px;
    border-bottom: 1px solid var(--border);
  }
  .side-user { display: flex; align-items: center; gap: 12px; }
  .side-avatar-img {
    width: 40px; height: 40px; border-radius: 50%; object-fit: cover;
    border: 2px solid rgba(232,185,49,0.2); flex-shrink: 0;
  }
  .side-avatar {
    width: 40px; height: 40px; border-radius: 50%;
    background: rgba(232,185,49,0.1); color: var(--accent);
    border: 2px solid rgba(232,185,49,0.2);
    display: flex; align-items: center; justify-content: center;
    font-size: 1rem; font-weight: 700; flex-shrink: 0;
  }
  .side-user-text { display: flex; flex-direction: column; min-width: 0; gap: 2px; }
  .side-user-name { font-size: 0.88rem; font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .side-user-pid {
    display: flex; align-items: center; gap: 4px;
    font-size: 0.65rem; color: var(--text-muted); font-family: monospace;
    background: none; padding: 0; transition: color 0.15s;
  }
  .side-user-pid:hover { color: var(--accent); }

  .side-nav {
    flex: 1; display: flex; flex-direction: column;
    padding: 12px 10px; gap: 2px;
  }
  .side-label {
    font-size: 0.62rem; font-weight: 700; text-transform: uppercase;
    letter-spacing: 0.08em; color: var(--text-muted); opacity: 0.5;
    padding: 4px 12px 6px; margin-top: 2px;
  }
  .side-divider {
    height: 1px; background: var(--border);
    margin: 8px 12px;
  }
  .side-item {
    display: flex; align-items: center; gap: 10px;
    padding: 9px 12px; border-radius: 10px;
    background: none; color: var(--text-muted);
    font-size: 0.84rem; font-weight: 500;
    transition: all 0.15s; text-align: left; width: 100%;
  }
  .side-item:hover { color: var(--text); background: rgba(255,255,255,0.04); }
  .side-item.active {
    color: var(--accent); background: rgba(232,185,49,0.08); font-weight: 600;
  }
  .side-icon {
    width: 30px; height: 30px; border-radius: 8px;
    display: flex; align-items: center; justify-content: center;
    background: rgba(255,255,255,0.03); flex-shrink: 0;
    transition: all 0.15s;
  }
  .side-item.active .side-icon {
    background: rgba(232,185,49,0.12);
  }
  .side-item:hover .side-icon {
    background: rgba(255,255,255,0.06);
  }

  .side-footer {
    padding: 14px; border-top: 1px solid var(--border);
  }
  .side-back-btn {
    display: flex; align-items: center; gap: 8px;
    width: 100%; padding: 10px 14px; border-radius: 10px;
    background: rgba(255,255,255,0.03); border: 1px solid var(--border);
    color: var(--text-muted); font-size: 0.8rem; font-weight: 500;
    transition: all 0.15s;
  }
  .side-back-btn:hover {
    color: var(--text); border-color: rgba(255,255,255,0.12);
    background: rgba(255,255,255,0.05);
  }

  /* ── Main ── */
  .dash-main {
    flex: 1; min-width: 0;
    padding: 28px 40px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .dash-main > :global(*) {
    width: 100%;
    max-width: 860px;
  }

  .loading-center {
    display: flex; align-items: center; justify-content: center;
    height: 300px;
  }
  .spinner {
    width: 28px; height: 28px;
    border: 3px solid var(--border); border-top-color: var(--accent);
    border-radius: 50%; animation: spin 0.7s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }

  /* ── Stat row ── */
  .stat-row {
    display: grid; grid-template-columns: repeat(4, 1fr); gap: 14px;
    margin-bottom: 24px;
  }
  .stat-row.sm { grid-template-columns: repeat(3, 1fr); }
  .s-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 14px; padding: 20px;
    display: flex; align-items: center; gap: 14px;
  }
  .s-icon {
    width: 46px; height: 46px; border-radius: 12px;
    display: flex; align-items: center; justify-content: center; flex-shrink: 0;
  }
  .s-val { font-size: 1.2rem; font-weight: 700; display: block; }
  .s-val small { font-size: 0.7rem; font-weight: 500; color: var(--text-muted); }
  .s-sub { font-size: 0.72rem; color: var(--text-muted); display: block; }
  .s-label { font-size: 0.68rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em; display: block; margin-top: 2px; }

  /* ── Cards ── */
  .row-2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; margin-bottom: 20px; }
  .card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 14px; padding: 20px; margin-bottom: 16px;
  }
  .card h3 { font-size: 0.92rem; font-weight: 600; margin-bottom: 14px; }
  .card-head {
    display: flex; align-items: center; gap: 8px; margin-bottom: 14px;
  }
  .card-head h3 { margin-bottom: 0; }
  .card-stats { display: flex; gap: 24px; margin-bottom: 14px; }
  .cs { display: flex; flex-direction: column; }
  .cs-val { font-size: 1.1rem; font-weight: 700; }
  .cs-lbl { font-size: 0.68rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.03em; }
  .card-link {
    background: none; color: var(--accent); font-size: 0.82rem;
    font-weight: 500; padding: 0; transition: opacity 0.15s;
  }
  .card-link:hover { opacity: 0.7; }

  /* ── Balances ── */
  .bal-hint {
    display: flex; align-items: center; gap: 8px;
    background: rgba(232,185,49,0.04); border: 1px solid rgba(232,185,49,0.1);
    border-radius: 8px; padding: 10px 14px; font-size: 0.78rem;
    color: var(--text-muted); margin-bottom: 16px;
  }
  .bal-list { display: flex; flex-direction: column; gap: 0; }
  .bal-row {
    display: flex; align-items: center; gap: 12px;
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
  }
  .bal-row:last-child { border-bottom: none; }
  .bal-sym { font-size: 0.85rem; font-weight: 600; min-width: 50px; }
  .bal-val { font-size: 1rem; font-weight: 700; flex: 1; }
  .bal-fiat { font-size: 0.78rem; color: var(--text-muted); }

  /* ── Table ── */
  .tab-title {
    font-size: 1.15rem; font-weight: 700; margin-bottom: 16px;
    display: flex; align-items: center; gap: 10px;
  }
  .tab-count {
    font-size: 0.72rem; font-weight: 700;
    background: rgba(232,185,49,0.08); color: var(--accent);
    padding: 2px 10px; border-radius: 8px;
  }
  .table-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 14px; overflow: hidden;
  }
  .t-head {
    display: flex; padding: 12px 18px;
    background: rgba(255,255,255,0.02);
    border-bottom: 1px solid var(--border);
  }
  .t-head .t-col {
    font-size: 0.68rem; font-weight: 700; text-transform: uppercase;
    letter-spacing: 0.05em; color: var(--text-muted);
  }
  .t-row {
    display: flex; padding: 14px 18px;
    width: 100%; background: none; text-align: left;
    border-bottom: 1px solid rgba(255,255,255,0.03);
    transition: background 0.1s;
  }
  .t-row:last-child { border-bottom: none; }
  .t-row:hover { background: rgba(232,185,49,0.03); }

  .t-col { font-size: 0.84rem; }
  .t-col.id { width: 70px; color: var(--text-dim); font-weight: 600; }
  .t-col.phase { width: 100px; display: flex; align-items: center; gap: 6px; }
  .t-col.cat { flex: 1; color: var(--text-muted); text-transform: capitalize; }
  .t-col.amount { width: 130px; font-weight: 600; color: var(--accent); text-align: right; }
  .t-col.subs { width: 80px; color: var(--text-muted); text-align: right; }

  .phase-dot { width: 7px; height: 7px; border-radius: 50%; flex-shrink: 0; }

  /* ── Empty / actions ── */
  .empty-card {
    background: var(--bg-card); border: 1px dashed var(--border);
    border-radius: 14px; padding: 40px; text-align: center;
  }
  .empty-card p { font-size: 0.88rem; color: var(--text-muted); margin-bottom: 16px; }
  .empty-hint { font-size: 0.85rem; color: var(--text-muted); padding: 8px 0; }
  .court-case { display: flex; justify-content: space-between; align-items: center; padding: 14px 0; border-bottom: 1px solid rgba(255,255,255,0.04); gap: 12px; }
  .court-case:last-child { border-bottom: none; }
  .court-case-info { flex: 1; min-width: 0; }
  .court-meta { display: flex; gap: 12px; margin-top: 4px; flex-wrap: wrap; }
  .court-meta span { font-size: 0.75rem; color: rgba(255,255,255,0.4); }
  .court-amount { color: var(--accent) !important; font-weight: 600; }
  .court-accept { white-space: nowrap; }
  .badge-count { background: var(--accent); color: #000; font-size: 0.7rem; font-weight: 700; padding: 2px 8px; border-radius: 10px; margin-left: 8px; }
  .list-item { display: flex; justify-content: space-between; align-items: center; width: 100%; background: none; border: none; border-bottom: 1px solid rgba(255,255,255,0.04); padding: 12px 0; color: #fff; cursor: pointer; text-align: left; }
  .list-item:last-child { border-bottom: none; }
  .list-item:hover { background: rgba(255,255,255,0.02); }
  .li-title { font-size: 0.85rem; flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .li-phase { font-size: 0.75rem; font-weight: 600; flex-shrink: 0; margin-left: 12px; }
  .btn-accent {
    display: inline-flex; align-items: center; gap: 6px;
    background: var(--accent); color: #000; padding: 10px 22px;
    border-radius: 10px; font-size: 0.85rem; font-weight: 600;
    transition: opacity 0.15s;
  }
  .btn-accent:hover { opacity: 0.85; }

  /* ── Reputation ── */
  .rep-list { display: flex; flex-direction: column; gap: 12px; }
  .rep-row { display: flex; align-items: center; gap: 14px; }
  .rep-cat { font-size: 0.84rem; color: var(--text-dim); min-width: 100px; text-transform: capitalize; }
  .rep-bar-track { flex: 1; height: 6px; background: rgba(255,255,255,0.04); border-radius: 3px; overflow: hidden; }
  .rep-bar-fill { height: 100%; border-radius: 3px; transition: width 0.5s ease; }
  .rep-val { font-size: 0.84rem; font-weight: 700; min-width: 40px; text-align: right; }

  /* ── Settings ── */
  .setting-row {
    display: flex; justify-content: space-between; align-items: center;
    padding: 14px 0; border-bottom: 1px solid rgba(255,255,255,0.04);
  }
  .setting-row:last-child { border-bottom: none; }
  .setting-label { font-size: 0.84rem; color: var(--text-muted); }
  .setting-val {
    font-size: 0.84rem; color: var(--text-dim);
    display: flex; align-items: center; gap: 6px;
    background: none; padding: 0;
  }
  .setting-val.mono { font-family: monospace; font-size: 0.78rem; }
  .setting-val:hover { color: var(--accent); }
  .settings-btns { margin-top: 12px; display: flex; gap: 10px; }
  .sec-block { margin-bottom: 4px; }
  .sec-desc { font-size: 0.78rem; color: var(--text-muted); margin: 4px 0 8px; }
  .sec-divider { height: 1px; background: var(--border); margin: 16px 0; }
  .sec-input-row { display: flex; gap: 8px; align-items: center; margin-top: 8px; }
  .sec-input {
    flex: 1; padding: 9px 12px; background: rgba(255,255,255,0.03);
    border: 1px solid var(--border); border-radius: 8px;
    color: var(--text); font-size: 0.84rem; font-family: inherit;
  }
  .sec-input:focus { border-color: var(--accent); outline: none; }
  .sec-fields { display: flex; flex-direction: column; gap: 8px; margin-top: 8px; }
  .s-error {
    font-size: 0.8rem; color: #f87171; padding: 8px 12px;
    background: rgba(248,113,113,0.08); border-radius: 8px; margin-bottom: 8px;
  }
  .s-success {
    font-size: 0.84rem; color: #22c55e; font-weight: 600; padding: 8px 0;
  }
  .seed-grid {
    display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px; margin-top: 10px;
  }
  .seed-word {
    display: flex; align-items: center; gap: 6px;
    padding: 8px 10px; background: rgba(255,255,255,0.03);
    border: 1px solid var(--border); border-radius: 8px;
    font-size: 0.8rem; font-family: monospace;
  }
  .seed-num { font-size: 0.65rem; color: var(--text-muted); min-width: 16px; }
  .currency-grid { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
  .currency-chip {
    display: flex; align-items: center; gap: 4px;
    padding: 6px 12px; border-radius: 8px;
    background: rgba(255,255,255,0.03); border: 1px solid var(--border);
    color: var(--text-dim); font-size: 0.8rem; transition: all 0.15s;
  }
  .currency-chip:hover { border-color: rgba(232,185,49,0.2); }
  .currency-chip.selected { border-color: var(--accent); background: rgba(232,185,49,0.08); color: var(--accent); font-weight: 600; }
  .cur-symbol { font-weight: 600; }
  .cur-code { font-size: 0.72rem; color: var(--text-muted); }
  .btn-outline {
    display: inline-flex; align-items: center; gap: 6px;
    padding: 8px 16px; border-radius: 8px;
    background: none; border: 1px solid var(--border);
    color: var(--text-dim); font-size: 0.82rem; font-weight: 500;
    transition: all 0.15s;
  }
  .btn-outline:hover { border-color: rgba(232,185,49,0.2); color: var(--accent); }
  .bal-withdraw {
    font-size: 0.75rem; font-weight: 600; color: var(--accent);
    background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.15);
    padding: 4px 12px; border-radius: 6px; margin-left: auto;
    transition: all 0.15s; white-space: nowrap;
  }
  .bal-withdraw:hover:not(:disabled) { background: rgba(232,185,49,0.12); border-color: rgba(232,185,49,0.3); }
  .bal-withdraw:disabled { opacity: 0.3; cursor: not-allowed; }

  .withdraw-inline {
    margin-top: 16px; padding: 16px;
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: 10px;
  }
  .withdraw-header {
    display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px;
  }
  .withdraw-header h4 { font-size: 0.9rem; font-weight: 600; }
  .withdraw-close { background: none; color: var(--text-muted); padding: 2px; }
  .withdraw-close:hover { color: var(--text); }

  .bal-max {
    padding: 8px 14px; border-radius: 8px; font-size: 0.75rem; font-weight: 700;
    background: rgba(232,185,49,0.08); border: 1px solid rgba(232,185,49,0.15);
    color: var(--accent); transition: all 0.15s; white-space: nowrap;
  }
  .bal-max:hover { background: rgba(232,185,49,0.15); }

  .ref-link-row { display: flex; gap: 8px; align-items: center; margin-top: 8px; }
  .ref-link {
    flex: 1; padding: 10px 14px; background: rgba(255,255,255,0.03);
    border: 1px solid var(--border); border-radius: 8px;
    font-size: 0.78rem; color: var(--accent); word-break: break-all;
  }
  .aff-steps { display: flex; flex-direction: column; gap: 10px; }
  .aff-step {
    display: flex; align-items: center; gap: 12px;
    font-size: 0.84rem; color: var(--text-dim);
  }
  .aff-num {
    width: 26px; height: 26px; border-radius: 50%;
    background: rgba(232,185,49,0.1); color: var(--accent);
    display: flex; align-items: center; justify-content: center;
    font-size: 0.75rem; font-weight: 700; flex-shrink: 0;
  }

  /* Promo Code */
  .promo-display { display: flex; align-items: center; gap: 12px; margin-top: 8px; }
  .promo-code-big { font-size: 1.4rem; font-weight: 700; color: var(--accent); font-family: monospace; letter-spacing: 0.05em; }
  .promo-create-row { display: flex; gap: 8px; margin-top: 8px; }
  .promo-input {
    flex: 1; padding: 8px 14px; background: var(--bg); border: 1px solid var(--border);
    border-radius: 8px; color: var(--text); font-size: 0.9rem; font-family: monospace;
    text-transform: uppercase; letter-spacing: 0.05em;
  }
  .promo-input:focus { outline: none; border-color: var(--accent); }
  .promo-input::placeholder { text-transform: none; letter-spacing: normal; font-family: inherit; }
  .promo-hint { font-size: 0.7rem; color: var(--text-muted); margin-top: 4px; display: block; }
  .promo-error { font-size: 0.8rem; color: var(--red); margin-bottom: 6px; }

  /* Referred users */
  .ref-users-title { font-size: 0.82rem; font-weight: 600; color: var(--text-dim); margin-top: 16px; margin-bottom: 8px; }
  .ref-users-list { display: flex; flex-direction: column; gap: 4px; }
  .ref-user-row {
    display: flex; justify-content: space-between; align-items: center;
    padding: 8px 10px; background: rgba(232,185,49,0.03); border-radius: 6px;
  }
  .ref-user-name { font-size: 0.82rem; color: var(--text); font-weight: 500; }
  .ref-user-stat { font-size: 0.72rem; color: var(--text-muted); }

  .privacy-toggle {
    display: flex; align-items: center; justify-content: space-between;
    width: 100%; padding: 10px 0;
    background: none; font-size: 0.84rem; color: var(--text-dim);
    border-bottom: 1px solid rgba(255,255,255,0.04);
  }
  .privacy-toggle:last-of-type { border-bottom: none; }
  .toggle-track {
    width: 36px; height: 20px; border-radius: 10px;
    background: rgba(255,255,255,0.1); position: relative;
    transition: background 0.2s;
  }
  .privacy-toggle.on .toggle-track { background: rgba(34,197,94,0.4); }
  .toggle-thumb {
    width: 16px; height: 16px; border-radius: 50%;
    background: var(--text-muted); position: absolute;
    top: 2px; left: 2px; transition: all 0.2s;
  }
  .privacy-toggle.on .toggle-thumb { left: 18px; background: #22c55e; }

  .btn-signout {
    display: flex; align-items: center; gap: 8px;
    width: 100%; padding: 12px 16px; border-radius: 10px;
    background: rgba(239,68,68,0.06); border: 1px solid rgba(239,68,68,0.15);
    color: #f87171; font-size: 0.85rem; font-weight: 500;
    transition: all 0.15s; margin-top: 8px;
  }
  .btn-signout:hover { background: rgba(239,68,68,0.1); border-color: rgba(239,68,68,0.25); }

  /* ── Embedded views ── */
  .embed-view { margin: -24px; min-height: 400px; }
  .embed-view :global(.page),
  .embed-view :global(.landing) { max-width: 100%; }
  .embed-view :global(.back),
  .embed-view :global(.back-link) { display: none; }

  /* ── Mobile: sidebar → slide-in drawer ── */
  @media (max-width: 768px) {
    .embed-view { margin: -14px; }

    .drawer-backdrop {
      display: block !important; position: fixed; inset: 0; z-index: 199;
      background: rgba(0,0,0,0.5); backdrop-filter: blur(2px);
    }

    .dash-side {
      position: fixed !important; top: 0; left: 0; bottom: 0; z-index: 200;
      width: 260px !important; transform: translateX(-100%);
      transition: transform 0.25s ease;
      border-right: 1px solid rgba(232,185,49,0.1) !important;
      flex-direction: column !important; height: 100vh !important;
      background: var(--bg-card) !important; overflow-y: auto;
      box-shadow: 4px 0 24px rgba(0,0,0,0.4);
    }
    .dash-side.drawer-open { transform: translateX(0); }

    .side-header { display: flex !important; padding: 16px !important; }
    .side-footer { display: flex !important; }
    .side-nav { flex-direction: column !important; padding: 8px !important; gap: 2px !important; }
    .side-item { padding: 12px 14px !important; font-size: 0.85rem !important; border-radius: 8px !important; }
    .side-icon { display: flex !important; }
    .side-label { padding: 4px 14px !important; font-size: 0.65rem !important; }
    .side-divider { margin: 4px 14px !important; }

    .dash-mobile-header {
      display: flex !important;
      align-items: center; gap: 10px;
      padding: 12px 14px;
      border-bottom: 1px solid var(--border);
      margin: -14px -14px 14px -14px;
      background: var(--bg-card);
    }
    .dash-hamburger {
      background: none; border: none; color: var(--text-dim);
      cursor: pointer; padding: 4px; display: flex; align-items: center;
    }
    .dash-hamburger:active { opacity: 0.6; }
    .dash-mobile-title { font-size: 0.95rem; font-weight: 600; color: var(--text); }

    .dash-main { padding: 14px !important; }
    .stat-row { grid-template-columns: repeat(2, 1fr); }
    .stat-row.sm { grid-template-columns: repeat(2, 1fr); }
    .row-2 { grid-template-columns: 1fr; }
    .t-col.cat { display: none; }
    .t-col.subs { display: none; }
  }
</style>
