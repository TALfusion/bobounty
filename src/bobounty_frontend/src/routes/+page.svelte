<script>
  import "../index.scss";
  import { backend } from "$lib/canisters";
  import { initAuth, isAuthenticated, isUnlocked, hasSavedSession, needsPasswordSetup, setSessionPassword, saveEncryptedMnemonic, actor, principal as authPrincipal, logout, verifySessionPassword, isPasswordSet, reauthenticate, authMethod as authMethodStore, pendingRegistration } from "$lib/auth.js";
  import { get } from "svelte/store";
  import { tokenPrices, tokenPriceChanges, fetchTokenPrices, tokenAmountToFiat, toPrincipal } from "$lib/utils.js";
  import { balance, balanceLoading, refreshBalance, formatBalance } from "$lib/wallet.js";
  import Toast from "$lib/Toast.svelte";
  import { toastSuccess, toastError } from "$lib/toast.svelte.js";
  import LockScreen from "$lib/LockScreen.svelte";
  import BountyList from "$lib/BountyList.svelte";
  import CreateBounty from "$lib/CreateBounty.svelte";
  import BountyDetail from "$lib/BountyDetail.svelte";
  import Profile from "$lib/Profile.svelte";
  import Auth from "$lib/Auth.svelte";
  import AdminPanel from "$lib/AdminPanel.svelte";
  import EvaluatorLanding from "$lib/EvaluatorLanding.svelte";
  import EvaluatorDashboard from "$lib/EvaluatorDashboard.svelte";
  import Footer from "$lib/Footer.svelte";
  import LegalPage from "$lib/LegalPage.svelte";
  import ChatWidget from "$lib/ChatWidget.svelte";
  import Dashboard from "$lib/Dashboard.svelte";

  import { onMount } from 'svelte';

  let bounties = $state([]);
  let loading = $state(true);
  let view = $state("list");
  let pendingAuthView = null; // "list" | "create" | "detail" | "auth" | "profile" | "admin" | "evaluator" | "eval-dashboard"
  let selectedBounty = $state(null);
  let filter = $state("All");
  let search = $state("");
  let viewProfilePrincipal = $state(null);

  // ── Hash-based routing ──
  let suppressHashUpdate = false;

  function parseHash() {
    const hash = window.location.hash.replace(/^#\/?/, '');
    if (!hash || hash === '') return { view: 'list' };
    const parts = hash.split('/');
    if (parts[0] === 'bounty' && parts[1]) return { view: 'detail', bountyId: Number(parts[1]) };
    const validViews = ['create', 'auth', 'profile', 'admin', 'evaluator', 'eval-dashboard', 'privacy', 'terms', 'how-it-works', 'dashboard'];
    if (validViews.includes(parts[0])) return { view: parts[0] };
    return { view: 'list' };
  }

  function updateHash(newView, bountyId) {
    let hash = '#/';
    if (newView === 'detail' && bountyId != null) hash = `#/bounty/${bountyId}`;
    else if (newView !== 'list') hash = `#/${newView}`;

    if (window.location.hash !== hash) {
      suppressHashUpdate = true;
      window.location.hash = hash;
    }
  }

  function handleHashChange() {
    if (suppressHashUpdate) { suppressHashUpdate = false; return; }
    const route = parseHash();
    if (route.view === 'detail' && route.bountyId != null) {
      loadBountyById(route.bountyId);
    } else {
      view = route.view;
      if (route.view === 'list') { selectedBounty = null; loadBounties(); }
    }
  }

  async function loadBountyById(id) {
    try {
      const res = await activeBackend.get_bounty(BigInt(id));
      if (res.length > 0) {
        selectedBounty = { ...res[0], id: BigInt(id) };
        view = 'detail';
      } else {
        view = 'list';
        updateHash('list');
      }
    } catch {
      view = 'list';
      updateHash('list');
    }
  }

  const authRequiredViews = ['dashboard', 'profile', 'eval-dashboard', 'create'];

  onMount(() => {
    // Referral capture from URL
    try {
      const urlParams = new URLSearchParams(window.location.search);
      const refParam = urlParams.get('ref');
      if (refParam && refParam.trim()) {
        localStorage.setItem('bobounty_referrer', refParam.trim());
        window.history.replaceState({}, '', window.location.pathname + window.location.hash);
      }
    } catch {}

    window.addEventListener('hashchange', handleHashChange);
    // Apply initial hash route
    const route = parseHash();
    if (route.view === 'detail' && route.bountyId != null) {
      loadBountyById(route.bountyId);
    } else if (authRequiredViews.includes(route.view)) {
      // Auth-required views: wait for auth, fallback to list
      if (loggedIn) {
        view = route.view;
      } else {
        // Will be handled by auth subscription below
        pendingAuthView = route.view;
      }
    } else if (route.view !== 'list') {
      view = route.view;
    }
    return () => window.removeEventListener('hashchange', handleHashChange);
  });

  // Auth state from stores
  let loggedIn = $state(false);
  let currentPrincipal = $state(null);
  let currentNickname = $state(null);
  let authedBackend = $state(null);
  let unlocked = $state(true);
  let hasSaved = $state(false);

  let userBalance = $state(null);
  let balLoading = $state(false);
  let showTopUp = $state(false);
  let depositAddr = $state("");
  let mobileMenuOpen = $state(false);

  // Referral capture — moved to onMount for reliable execution

  // Profile gate — blocks UI until profile is created
  let needsProfileSetup = $state(false);

  isAuthenticated.subscribe(v => {
    loggedIn = v;
    if (v && pendingAuthView) {
      view = pendingAuthView;
      pendingAuthView = null;
    }
  });
  authPrincipal.subscribe(v => { currentPrincipal = v; });
  let currentAuthMethod = $state(null);
  authMethodStore.subscribe(v => { currentAuthMethod = v; });
  actor.subscribe(v => {
    authedBackend = v;
    if (v) {
      // Ensure profile exists
      ensureProfile(v);
      // Set referrer
      const savedRef = localStorage.getItem('bobounty_referrer');
      if (savedRef) {
        const looksLikePrincipal = savedRef.includes('-') && savedRef.length > 20;
        const promise = looksLikePrincipal
          ? v.set_referrer(toPrincipal(savedRef))
          : v.set_referrer_by_code(savedRef);
        promise.then(() => {
          localStorage.removeItem('bobounty_referrer');
        }).catch(() => {
          localStorage.removeItem('bobounty_referrer');
        });
      }
    }
  });
  isUnlocked.subscribe(v => { unlocked = v; });
  hasSavedSession.subscribe(v => { hasSaved = v; });
  balance.subscribe(v => { userBalance = v; });
  balanceLoading.subscribe(v => { balLoading = v; });

  // Use authenticated actor when available, fallback to anonymous
  let activeBackend = $derived(authedBackend || backend);

  let pendingNavigateAfterAuth = false;

  function onAuth() {
    pendingNavigateAfterAuth = true;
    // Profile will be created/loaded by the actor subscription below
  }

  async function ensureProfile(be) {
    if (!be) return;
    try {
      const res = await be.get_my_profile();
      if (res.length > 0 && res[0].nickname) {
        currentNickname = res[0].nickname;
        needsProfileSetup = false;
      } else {
        // Profile doesn't exist. Use registration data if available, else auto-generate.
        const reg = get(pendingRegistration);
        const pid = currentPrincipal?.toText?.() || currentPrincipal?.toString?.() || '';
        const autoNick = pid ? pid.slice(0, 5) + '...' + pid.slice(-3) : 'user';
        const nickname = (reg && reg.nickname) ? reg.nickname : autoNick;
        const bio = (reg && reg.bio) ? reg.bio : '';
        await be.update_profile(
          nickname, '', bio,
          { show_total_earned: true, show_total_spent: true, show_submitted: true, show_won: true, show_win_rate: true, show_created: true, show_bounty_history: true }
        );
        if (reg && reg.avatarBytes) {
          try { await be.update_avatar(reg.avatarBytes); } catch (e) { console.error('avatar:', e); }
        }
        if (reg && reg.promoCode) {
          try { await be.set_referrer_by_code(reg.promoCode); } catch {}
        }
        currentNickname = nickname;
        needsProfileSetup = false;
        pendingRegistration.set(null);
      }
    } catch (e) {
      console.error('ensureProfile failed:', e);
      needsProfileSetup = false;
    }
    if (pendingNavigateAfterAuth) {
      pendingNavigateAfterAuth = false;
      navigateTo('dashboard');
    }
    if (navigate && view === 'auth') goBack();
  }

  async function doLogout() {
    await logout();
    goBack();
  }

  async function openTopUp() {
    showTopUp = true;
    if (!depositAddr && authedBackend) {
      try { depositAddr = await authedBackend.get_deposit_address(); } catch {}
    }
    refreshBalance('ICP', authedBackend);
  }

  async function copyDeposit() {
    const { copyToClipboard } = await import('$lib/utils.js');
    const ok = await copyToClipboard(depositAddr);
    if (ok) toastSuccess('Copied!'); else toastError('Copy failed');
  }

  let withdrawing = $state(false);
  let showWithdrawConfirm = $state(false);
  let withdrawPwd = $state("");
  let withdrawPwdError = $state("");
  let withdrawVerifying = $state(false);

  async function requestWithdraw() {
    const method = currentAuthMethod;
    if (method === 'ii' || method === 'nfid') {
      // Re-authenticate via Internet Identity
      withdrawVerifying = true;
      try {
        const ok = await reauthenticate();
        if (ok) {
          executeWithdraw();
        } else {
          toastError('Identity verification failed');
        }
      } catch {
        toastError('Verification cancelled');
      }
      withdrawVerifying = false;
    } else if (method === 'mnemonic' && isPasswordSet()) {
      // Password confirmation for mnemonic users
      withdrawPwd = "";
      withdrawPwdError = "";
      showWithdrawConfirm = true;
    } else {
      // Dev mode or no password set
      executeWithdraw();
    }
  }

  async function confirmWithdraw() {
    withdrawPwdError = "";
    const ok = await verifySessionPassword(withdrawPwd);
    if (!ok) { withdrawPwdError = "Wrong password"; return; }
    showWithdrawConfirm = false;
    executeWithdraw();
  }

  async function executeWithdraw() {
    if (!authedBackend) return;
    withdrawing = true;
    try {
      await authedBackend.withdraw("ICP");
      toastSuccess('Withdrawn to your main account!');
      refreshBalance('ICP', authedBackend);
    } catch (e) {
      const msg = (e.message || String(e)).replace(/.*message: '?/, '').replace(/'?\s*$/, '');
      toastError(msg.slice(0, 80));
    }
    withdrawing = false;
  }

  $effect(() => { initAuth(); });

  // ── Token Prices ──
  let prices = $state({});
  let priceChanges = $state({});
  tokenPrices.subscribe(v => prices = v);
  tokenPriceChanges.subscribe(v => priceChanges = v);

  let price = $derived(prices?.ICP ?? null);
  let priceChange = $derived(priceChanges?.ICP ?? null);

  $effect(() => {
    fetchTokenPrices();
    const interval = setInterval(fetchTokenPrices, 60_000);
    return () => clearInterval(interval);
  });

  // Reset on logout
  $effect(() => {
    if (!loggedIn) {
      currentNickname = null;
      needsProfileSetup = false;
    }
  });

  // Password setup modal
  let showPwdSetup = $state(false);
  let pwdInput = $state("");
  let pwdConfirm = $state("");
  let pwdError = $state("");
  let pwdSaving = $state(false);

  needsPasswordSetup.subscribe(v => { showPwdSetup = v; });

  async function submitPassword(e) {
    e.preventDefault();
    pwdError = "";
    if (pwdInput.length < 4) { pwdError = "Password must be at least 4 characters"; return; }
    if (pwdInput !== pwdConfirm) { pwdError = "Passwords do not match"; return; }
    pwdSaving = true;
    await setSessionPassword(pwdInput);
    const pending = sessionStorage.getItem("bobounty_pending_mnemonic");
    if (pending) {
      await saveEncryptedMnemonic(pending, pwdInput);
      sessionStorage.removeItem("bobounty_pending_mnemonic");
    }
    pwdInput = ""; pwdConfirm = "";
    pwdSaving = false;
    if (view === "auth") {
      navigateTo("dashboard");
    }
  }

  // Check if user is already an evaluator
  let isEvaluator = $state(false);
  async function checkEvaluatorStatus() {
    if (!currentPrincipal) { isEvaluator = false; return; }
    try {
      const repMap = await activeBackend.get_reputation_map(currentPrincipal);
      isEvaluator = repMap.length > 0;
    } catch { isEvaluator = false; }
  }
  $effect(() => { if (loggedIn && currentPrincipal) checkEvaluatorStatus(); });

  const phases = ["All", "Commit", "Reveal", "ChallengeWindow", "EvaluatorAcceptance", "BtsEvaluation", "Settled"];
  const phaseLabels = { All: "All", Commit: "Commit", Reveal: "Reveal", ChallengeWindow: "Challenge", EvaluatorAcceptance: "Accepting", BtsEvaluation: "BTS", Settled: "Finalized" };

  // Advanced filters
  let typeFilter = $state("All"); // "All" | "BestOfPool" | "FirstAccepted" | "Continuous"
  let categoryFilter = $state("All");
  let sortBy = $state("newest"); // "newest" | "oldest" | "amount_high" | "amount_low"
  let minAmount = $state("");
  let maxAmount = $state("");
  let showAdvanced = $state(false);

  const typeOptions = [
    { value: "All", label: "All types" },
    { value: "BestOfPool", label: "Best of Pool" },
    { value: "FirstAccepted", label: "First Accepted" },
    { value: "Continuous", label: "Continuous" },
  ];

  let categories = $derived(["All", ...new Set(bounties.map(b => b.category).filter(Boolean))]);

  function getBountyType(b) {
    const bt = b.bounty_type;
    if (bt?.BestOfPool !== undefined) return "BestOfPool";
    if (bt?.FirstAccepted !== undefined) return "FirstAccepted";
    if (bt?.Continuous !== undefined) return "Continuous";
    return "";
  }

  let loadingBounties = false;
  async function loadBounties(silent = false) {
    if (loadingBounties) return;
    loadingBounties = true;
    if (!silent) loading = true;
    try {
      const actor = authedBackend || backend;
      const result = await actor.list_bounties();
      const next = result.map(([id, b]) => ({ ...b, id }));
      // Only update if data actually changed (skip re-render to avoid flicker)
      const sig = (arr) => arr.map(b => `${b.id}:${Object.keys(b.phase || {})[0] || ''}:${b.amount}`).join('|');
      if (sig(next) !== sig(bounties)) bounties = next;
    } catch (e) {
      console.error("Failed to load bounties:", e);
      if (!silent) bounties = [];
    } finally {
      if (!silent) loading = false;
      loadingBounties = false;
    }
  }

  function getPhaseKey(bounty) {
    const p = bounty.phase;
    if (p.Commit !== undefined) return "Commit";
    if (p.Reveal !== undefined) return "Reveal";
    if (p.ChallengeWindow !== undefined) return "ChallengeWindow";
    if (p.EvaluatorAcceptance !== undefined) return "EvaluatorAcceptance";
    if (p.BtsEvaluation !== undefined) return "BtsEvaluation";
    if (p.Settled !== undefined) return "Settled";
    if (p.Cancelled !== undefined) return "Cancelled";
    if (p.ProposedEvaluation !== undefined) return "ChallengeWindow";
    return "Unknown";
  }

  let filtered = $derived.by(() => {
    let result = bounties.filter(b => {
      const phaseOk = filter === "All" || getPhaseKey(b) === filter;
      const searchOk = !search || b.description.toLowerCase().includes(search.toLowerCase()) || b.category.toLowerCase().includes(search.toLowerCase());
      const typeOk = typeFilter === "All" || getBountyType(b) === typeFilter;
      const catOk = categoryFilter === "All" || b.category === categoryFilter;
      const amountIcp = Number(b.amount) / 1e8;
      const minOk = !minAmount || amountIcp >= parseFloat(minAmount);
      const maxOk = !maxAmount || amountIcp <= parseFloat(maxAmount);
      return phaseOk && searchOk && typeOk && catOk && minOk && maxOk;
    });

    if (sortBy === "newest") result.sort((a, b) => Number(b.created_at) - Number(a.created_at));
    else if (sortBy === "oldest") result.sort((a, b) => Number(a.created_at) - Number(b.created_at));
    else if (sortBy === "amount_high") result.sort((a, b) => Number(b.amount) - Number(a.amount));
    else if (sortBy === "amount_low") result.sort((a, b) => Number(a.amount) - Number(b.amount));
    else if (sortBy === "ending_soon") {
      const now = Date.now();
      result = result.filter(b => { const dl = Number(b.deadline); return dl > 0 && dl / 1e6 > now; });
      result.sort((a, b) => Number(a.deadline) - Number(b.deadline));
    }

    return result;
  });

  // ── Pagination ──
  const PER_PAGE = 12;
  let currentPage = $state(1);
  let totalPages = $derived(Math.max(1, Math.ceil(filtered.length / PER_PAGE)));
  let paginatedBounties = $derived(filtered.slice((currentPage - 1) * PER_PAGE, currentPage * PER_PAGE));

  // Reset to page 1 when filters change
  $effect(() => {
    // Touch all filter deps to track them
    filter; typeFilter; categoryFilter; sortBy; minAmount; maxAmount; search;
    currentPage = 1;
  });

  // Preserve browse-main height during page transition to prevent sidebar jump
  let browseMainEl = $state(null);
  function lockHeight() {
    if (browseMainEl) {
      browseMainEl.style.minHeight = browseMainEl.offsetHeight + 'px';
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          if (browseMainEl) browseMainEl.style.minHeight = '';
        });
      });
    }
  }

  function goToPage(p) {
    lockHeight();
    currentPage = p;
    // Scroll the bounty list into view
    browseMainEl?.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }

  let activeFilterCount = $derived(
    (typeFilter !== "All" ? 1 : 0) +
    (categoryFilter !== "All" ? 1 : 0) +
    (minAmount ? 1 : 0) +
    (maxAmount ? 1 : 0) +
    (sortBy !== "newest" ? 1 : 0)
  );

  function resetFilters() {
    filter = "All"; typeFilter = "All"; categoryFilter = "All";
    sortBy = "newest"; minAmount = ""; maxAmount = ""; search = "";
  }

  function selectBounty(b) {
    selectedBounty = b;
    view = "detail";
    updateHash("detail", b.id);
  }

  function goBack() {
    view = "list";
    selectedBounty = null;
    updateHash("list");
    loadBounties();
    window.scrollTo(0, 0);
  }

  function navigateTo(v) {
    view = v;
    updateHash(v);
  }

  onMount(() => { loadBounties(); });

  // ── Auto-refresh polling ──
  $effect(() => {
    if (view !== 'list') return;
    const interval = setInterval(() => {
      if (!document.hidden) loadBounties(true);
    }, 30_000);
    return () => clearInterval(interval);
  });
</script>

{#if hasSaved && !unlocked}
  <LockScreen />
{:else}
<div class="app">
  <nav class="topbar">
    <div class="topbar-left">
      <button class="logo" onclick={() => { if (view !== 'auth') goBack(); }}>
        <img class="logo-icon" src="/logo.png" alt="" />
        <span>BoBounty</span><span class="demo-badge">DEMO</span>
      </button>
      {#if price != null}
        <div class="icp-ticker">
          <span class="ticker-price">${price.toFixed(2)}</span>
          {#if priceChange != null}
            <span class="ticker-change" class:up={priceChange >= 0} class:down={priceChange < 0}>
              {priceChange >= 0 ? '+' : ''}{priceChange.toFixed(1)}%
            </span>
          {/if}
        </div>
      {/if}
    </div>
    <div class="topbar-right">
      {#if loggedIn && !needsProfileSetup}
        <div class="wallet-pill" onclick={openTopUp}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12V7H5a2 2 0 0 1 0-4h14v4"/><path d="M3 5v14a2 2 0 0 0 2 2h16v-5"/><path d="M18 12a2 2 0 0 0 0 4h4v-4z"/></svg>
          <span class="wallet-bal" class:loading={balLoading}>
            {formatBalance(userBalance)} ICP
          </span>
          <span class="wallet-topup">Top Up</span>
        </div>
      {/if}
      {#if view === "list"}
        {#if loggedIn}
          <button class="tb-pill accent" onclick={() => navigateTo("dashboard")}>My Space</button>
        {:else}
          <button class="tb-pill" onclick={() => navigateTo("auth")}>Sign in</button>
        {/if}
        <button class="tb-cta" onclick={() => navigateTo(loggedIn && !needsProfileSetup ? "create" : "auth")}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M12 5v14M5 12h14"/></svg>
          New bounty
        </button>
      {:else if view !== "dashboard"}
        <button class="tb-pill" onclick={() => goBack()}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>
          Back
        </button>
      {/if}
    </div>
  </nav>

  <Toast />

  <main class="content">
    {#key view}
    <div class="view-transition">
    {#if view === "dashboard"}
      <Dashboard backend={activeBackend} principal={currentPrincipal} {isEvaluator} nickname={currentNickname} onback={() => goBack()} onnavigate={(v, id) => { if (v === 'detail' && id != null) { loadBountyById(Number(id)); } else { navigateTo(v); } }} onprofileupdate={(nick) => { if (nick) currentNickname = nick; }} />
    {:else if view === "evaluator"}
      <EvaluatorLanding backend={activeBackend} principal={currentPrincipal} onback={() => { checkEvaluatorStatus(); goBack(); }} ongotodashboard={() => { checkEvaluatorStatus(); navigateTo("eval-dashboard"); }} />
    {:else if view === "eval-dashboard"}
      <EvaluatorDashboard backend={activeBackend} principal={currentPrincipal} onback={() => goBack()} onnavigate={(id) => { const b = bounties.find(x => Number(x.id) === Number(id)); if (b) { selectBounty(b); } else { loadBountyById(Number(id)); }}} />
    {:else if view === "admin"}
      <AdminPanel backend={activeBackend} onback={() => goBack()} onviewprofile={(p) => { viewProfilePrincipal = p; navigateTo("profile"); }} />
    {:else if view === "create"}
      <CreateBounty backend={activeBackend} oncreated={() => goBack()} />
    {:else if view === "auth"}
      <Auth onauthenticated={onAuth} backend={activeBackend} />
    {:else if view === "profile"}
      <Profile backend={activeBackend} principal={viewProfilePrincipal || currentPrincipal} isOwn={!viewProfilePrincipal || viewProfilePrincipal === currentPrincipal} onback={() => { viewProfilePrincipal = null; goBack(); }} onadmin={() => navigateTo("admin")} />
    {:else if view === "privacy"}
      <LegalPage type="privacy" onback={() => goBack()} />
    {:else if view === "terms"}
      <LegalPage type="terms" onback={() => goBack()} />
    {:else if view === "how-it-works"}
      <LegalPage type="how-it-works" onback={() => goBack()} />
    {:else if view === "detail" && selectedBounty}
      <BountyDetail bounty={selectedBounty} backend={activeBackend} principal={currentPrincipal} onback={() => goBack()} onviewprofile={(p) => { viewProfilePrincipal = p; navigateTo("profile"); }} />
    {:else}
      <div class="list-header">
        <h1>Bounties</h1>
        <span class="list-count">{filtered.length} results</span>
      </div>

      <div class="browse-layout">
        <!-- Sidebar filters -->
        <aside class="sidebar-filters">

          <div class="sf-section">
            <span class="sf-label">Phase</span>
            <div class="sf-chips">
              {#each phases as p}
                <button class="sf-chip" class:active={filter === p} onclick={() => filter = p}>{phaseLabels[p]}</button>
              {/each}
            </div>
          </div>

          <div class="sf-section">
            <span class="sf-label">Type</span>
            <div class="sf-chips">
              {#each typeOptions as opt}
                <button class="sf-chip" class:active={typeFilter === opt.value} onclick={() => typeFilter = opt.value}>{opt.label}</button>
              {/each}
            </div>
          </div>

          <div class="sf-section">
            <span class="sf-label">Category</span>
            <select class="sf-select" bind:value={categoryFilter}>
              {#each categories as cat}
                <option value={cat}>{cat === "All" ? "All categories" : cat}</option>
              {/each}
            </select>
          </div>

          <div class="sf-section">
            <span class="sf-label">Amount (ICP)</span>
            <div class="sf-range">
              <input class="sf-input sm" type="number" step="0.01" bind:value={minAmount} placeholder="Min" />
              <span class="sf-dash">—</span>
              <input class="sf-input sm" type="number" step="0.01" bind:value={maxAmount} placeholder="Max" />
            </div>
          </div>

          <div class="sf-section">
            <span class="sf-label">Sort</span>
            <select class="sf-select" bind:value={sortBy}>
              <option value="newest">Newest first</option>
              <option value="oldest">Oldest first</option>
              <option value="amount_high">Amount: high → low</option>
              <option value="amount_low">Amount: low → high</option>
              <option value="ending_soon">Ending soon</option>
            </select>
          </div>

          {#if activeFilterCount > 0}
            <button class="reset-btn" onclick={resetFilters}>
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
              Reset filters
            </button>
          {/if}
        </aside>

        <!-- Bounty list -->
        <div class="browse-main" bind:this={browseMainEl}>
          <div class="list-search">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/></svg>
            <input class="list-search-input" type="text" placeholder="Search bounties..." bind:value={search} />
          </div>
          {#if loading}
            <div class="skeleton-grid">
              {#each Array(6) as _}
                <div class="skeleton-card">
                  <div class="sk-header">
                    <div class="skeleton-line xs" style="width:60px"></div>
                    <div class="skeleton-line sm" style="width:80px"></div>
                  </div>
                  <div class="skeleton-line lg" style="width:75%"></div>
                  <div class="skeleton-line sm" style="width:55%;margin-top:8px"></div>
                  <div class="sk-tags">
                    <div class="skeleton-line xs" style="width:60px;border-radius:999px"></div>
                    <div class="skeleton-line xs" style="width:50px;border-radius:999px"></div>
                  </div>
                  <div class="sk-footer">
                    <div class="skeleton-line xs" style="width:100px"></div>
                    <div class="skeleton-line xs" style="width:70px"></div>
                  </div>
                </div>
              {/each}
            </div>
          {:else if filtered.length === 0}
            <div class="empty">No bounties found.</div>
          {:else}
            <div class="results-count">{filtered.length} bounties</div>
            {#key currentPage}
              <div class="page-transition">
                <BountyList bounties={paginatedBounties} {getPhaseKey} onselect={selectBounty} />
              </div>
            {/key}

            {#if totalPages > 1}
              <nav class="pagination">
                <button class="pg-btn" disabled={currentPage === 1} onclick={() => goToPage(currentPage - 1)}>
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M15 18l-6-6 6-6"/></svg>
                </button>

                {#each Array.from({length: totalPages}, (_, i) => i + 1) as page}
                  {#if totalPages <= 7 || page === 1 || page === totalPages || (page >= currentPage - 1 && page <= currentPage + 1)}
                    <button class="pg-btn" class:active={currentPage === page} onclick={() => goToPage(page)}>{page}</button>
                  {:else if page === currentPage - 2 || page === currentPage + 2}
                    <span class="pg-dots">...</span>
                  {/if}
                {/each}

                <button class="pg-btn" disabled={currentPage === totalPages} onclick={() => goToPage(currentPage + 1)}>
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M9 18l6-6-6-6"/></svg>
                </button>
              </nav>
            {/if}
          {/if}
        </div>
      </div>
    {/if}
    </div>
    {/key}
  </main>

  {#if view === "list"}
    <Footer onnavigate={(v) => { navigateTo(v); }} />
  {/if}

  <ChatWidget principal={currentPrincipal} nickname={currentNickname} />

  <!-- Mobile bottom tab bar (hidden on desktop via CSS) -->
  <nav class="mobile-tabs">
    <button class="mtab" class:active={view === "list"} onclick={() => goBack()}>
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 9l9-7 9 7v11a2 2 0 01-2 2H5a2 2 0 01-2-2z"/><polyline points="9 22 9 12 15 12 15 22"/></svg>
      <span>Home</span>
    </button>
    {#if loggedIn && !needsProfileSetup}
      <button class="mtab" class:active={view === "create"} onclick={() => navigateTo("create")}>
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><circle cx="12" cy="12" r="10"/><path d="M12 8v8M8 12h8"/></svg>
        <span>Create</span>
      </button>
      <button class="mtab" class:active={view === "dashboard"} onclick={() => navigateTo("dashboard")}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 00-4-4H8a4 4 0 00-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
        <span>My Space</span>
      </button>
    {:else}
      <button class="mtab" onclick={() => navigateTo("auth")}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M15 3h4a2 2 0 012 2v14a2 2 0 01-2 2h-4M10 17l5-5-5-5M15 12H3"/></svg>
        <span>Sign in</span>
      </button>
    {/if}
  </nav>

  {#if showTopUp}
    <div class="topup-overlay" onclick={() => showTopUp = false}>
      <div class="topup-modal" onclick={(e) => e.stopPropagation()}>
        <div class="topup-header">
          <h2>Top Up Wallet</h2>
          <button class="topup-close" onclick={() => showTopUp = false}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
          </button>
        </div>

        <div class="topup-balance">
          <span class="topup-bal-label">Current Balance</span>
          <span class="topup-bal-value">
            {formatBalance(userBalance)} ICP
            {#if userBalance != null && tokenAmountToFiat(userBalance, 'ICP', prices) != null}
              <span class="topup-bal-fiat">{tokenAmountToFiat(userBalance, 'ICP', prices)}</span>
            {/if}
          </span>
          <button class="topup-refresh" onclick={() => refreshBalance('ICP', authedBackend)} disabled={balLoading}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" class:spinning={balLoading}><path d="M21 2v6h-6"/><path d="M3 12a9 9 0 0 1 15-6.7L21 8"/><path d="M3 22v-6h6"/><path d="M21 12a9 9 0 0 1-15 6.7L3 16"/></svg>
          </button>
        </div>

        <div class="topup-section">
          <span class="topup-label">Deposit Address</span>
          <p class="topup-hint">Send ICP from NNS, Plug, or any exchange to this address.</p>
          <div class="topup-addr">
            <code>{depositAddr || '...'}</code>
            <button class="topup-copy" onclick={copyDeposit} disabled={!depositAddr}>
              Copy
            </button>
          </div>
        </div>

        <div class="topup-section">
          <span class="topup-label">Withdraw</span>
          <p class="topup-hint">Withdraw all funds from your deposit address back to your main wallet.</p>
          <button class="withdraw-btn" onclick={requestWithdraw} disabled={withdrawing || withdrawVerifying || !userBalance || userBalance <= 0}>
            {#if withdrawVerifying}
              Verifying identity...
            {:else if withdrawing}
              Withdrawing...
            {:else}
              Withdraw {userBalance > 0 ? formatBalance(userBalance) + ' ICP' : ''}
            {/if}
          </button>
        </div>

        <div class="topup-info">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>
          <span>Deposits usually appear within a few seconds. Click refresh to check.</span>
        </div>
      </div>
    </div>
  {/if}
</div>
{/if}

{#if showWithdrawConfirm}
  <div class="topup-overlay" onclick={() => showWithdrawConfirm = false}>
    <div class="topup-modal withdraw-confirm" onclick={(e) => e.stopPropagation()}>
      <div class="topup-header">
        <h2>Confirm Withdraw</h2>
        <button class="topup-close" onclick={() => showWithdrawConfirm = false}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
        </button>
      </div>
      <p class="withdraw-desc">Enter your session password to confirm the withdrawal.</p>
      <form onsubmit={(e) => { e.preventDefault(); confirmWithdraw(); }}>
        <input
          class="withdraw-input"
          type="password"
          placeholder="Session password"
          bind:value={withdrawPwd}
          autofocus
        />
        {#if withdrawPwdError}
          <span class="withdraw-error">{withdrawPwdError}</span>
        {/if}
        <div class="withdraw-actions">
          <button type="button" class="withdraw-cancel" onclick={() => showWithdrawConfirm = false}>Cancel</button>
          <button type="submit" class="withdraw-submit" disabled={!withdrawPwd}>Confirm</button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if false}
  <div class="pwd-overlay">
    <div class="pwd-modal">
      <h2>Set Session Password</h2>
      <p class="pwd-desc">This password protects your account. You'll need to enter it every time you sign in, and for sensitive actions like viewing your seed phrase.</p>
      <form onsubmit={submitPassword}>
        <div class="pwd-field">
          <label for="pwd-set">Password</label>
          <input id="pwd-set" type="password" bind:value={pwdInput} placeholder="Enter password" required minlength="4" />
          <span class="pwd-hint">You'll need this password every time you sign in</span>
        </div>
        <div class="pwd-field">
          <label for="pwd-confirm">Confirm Password</label>
          <input id="pwd-confirm" type="password" bind:value={pwdConfirm} placeholder="Confirm password" required />
          <span class="pwd-hint">Re-enter to make sure you didn't mistype</span>
        </div>
        {#if pwdError}
          <div class="pwd-error">{pwdError}</div>
        {/if}
        <button type="submit" class="btn-primary pwd-submit" disabled={pwdSaving}>
          {pwdSaving ? "Setting..." : "Set Password"}
        </button>
      </form>
    </div>
  </div>
{/if}

<style>
  /* Password setup modal */
  .pwd-overlay {
    position: fixed; inset: 0; background: rgba(0,0,0,0.8); z-index: 1000;
    display: flex; align-items: center; justify-content: center;
    backdrop-filter: blur(8px);
  }
  .pwd-modal {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.15); border-radius: var(--radius-xl);
    padding: 2rem; width: 380px; max-width: 90%;
    box-shadow: 0 0 40px rgba(232,185,49,0.06), 0 20px 60px rgba(0,0,0,0.5);
  }
  .pwd-modal h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 0.5rem; text-align: center; color: var(--accent); }
  .pwd-desc { font-size: 0.85rem; color: var(--text-dim); text-align: center; margin-bottom: 1.5rem; line-height: 1.5; }
  .pwd-field { display: flex; flex-direction: column; gap: 0.3rem; margin-bottom: 1rem; }
  .pwd-field label { font-size: 0.82rem; color: var(--text-dim); font-weight: 500; }
  .pwd-field input {
    padding: 0.7rem 1rem; background: var(--bg); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius); color: var(--text); font-size: 0.95rem; font-family: inherit;
  }
  .pwd-field input:focus { outline: none; border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1), 0 0 15px rgba(232,185,49,0.05); }
  .pwd-hint { font-size: 0.72rem; color: var(--text-muted); line-height: 1.4; margin-top: 2px; }
  .pwd-error {
    color: #f87171; font-size: 0.85rem; padding: 0.5rem 0.75rem;
    background: rgba(248,113,113,0.08); border: 1px solid rgba(248,113,113,0.15);
    border-radius: var(--radius); margin-bottom: 0.75rem;
  }
  .pwd-submit { width: 100%; padding: 0.75rem; font-size: 0.95rem; margin-top: 0.5rem; }

  .app {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    overflow-x: hidden;
  }

  /* ── Topbar ── */
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 1.5rem;
    height: 56px;
    border-bottom: 1px solid rgba(232,185,49,0.06);
    background: rgba(12, 12, 14, 0.95);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    position: sticky;
    top: 0;
    z-index: 100;
    flex-shrink: 0;
  }

  .topbar-left { display: flex; align-items: center; gap: 16px; }
  .topbar-right { display: flex; align-items: center; gap: 8px; }
  .mobile-tabs { display: none; } /* hidden on desktop */

  .icp-ticker {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .ticker-price { color: var(--text-dim); }
  .ticker-change { font-size: 11px; font-weight: 700; }
  .ticker-change.up { color: var(--green); }
  .ticker-change.down { color: var(--red); }

  .logo {
    background: none;
    color: #fff;
    font-size: 1rem;
    font-weight: 700;
    letter-spacing: -0.02em;
    display: flex;
    align-items: center;
    gap: 9px;
    transition: opacity 0.15s;
  }
  .logo:hover { opacity: 0.8; }

  .logo-icon {
    width: 34px;
    height: 34px;
    border-radius: 8px;
    object-fit: contain;
  }
  .demo-badge {
    font-size: 0.55rem;
    font-weight: 800;
    color: #ef4444;
    background: rgba(239,68,68,0.12);
    border: 1px solid rgba(239,68,68,0.25);
    padding: 1px 6px;
    border-radius: 4px;
    letter-spacing: 0.08em;
    margin-left: 6px;
    vertical-align: middle;
  }

  /* ── Topbar pills ── */
  .tb-pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 14px;
    border-radius: 10px;
    font-size: 0.82rem;
    font-weight: 500;
    color: var(--text-dim);
    background: rgba(255,255,255,0.04);
    border: 1px solid rgba(255,255,255,0.08);
    transition: all 0.15s;
    white-space: nowrap;
  }
  .tb-pill:hover {
    color: var(--text);
    background: rgba(255,255,255,0.07);
    border-color: rgba(255,255,255,0.12);
  }
  .tb-pill.accent {
    background: rgba(232,185,49,0.06);
    border-color: rgba(232,185,49,0.15);
    color: var(--accent);
    font-weight: 600;
  }
  .tb-pill.accent:hover {
    background: rgba(232,185,49,0.1);
    border-color: rgba(232,185,49,0.25);
  }
  .tb-pill svg { opacity: 0.7; }
  .tb-pill:hover svg { opacity: 1; }

  .tb-cta {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 18px;
    border-radius: 10px;
    font-size: 0.82rem;
    font-weight: 700;
    background: var(--accent);
    color: #0c0c0e;
    border: none;
    transition: all 0.15s;
    white-space: nowrap;
    box-shadow: 0 0 12px rgba(232,185,49,0.12);
  }
  .tb-cta:hover {
    box-shadow: 0 0 20px rgba(232,185,49,0.25);
    transform: translateY(-1px);
  }

  /* ── Content ── */
  .content {
    max-width: 1080px;
    width: 100%;
    margin: 0 auto;
    padding: 2rem 1.5rem;
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .content > :global(*) { width: 100%; }
  .content:has(:global(.wizard)) { max-width: 100%; }
  .content :global(.wizard) { max-width: 860px; width: 100%; margin: 0 auto; }
  .content:has(.admin) { max-width: 1160px; }
  .content:has(:global(.dash-full)) { max-width: 100%; padding: 0; }

  /* admin-btn removed — using tb-pill */

  /* ── List header ── */
  .list-header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    margin-bottom: 1.25rem;
  }

  .list-header h1 {
    font-size: 1.5rem;
    font-weight: 700;
    color: var(--accent);
    letter-spacing: -0.03em;
  }

  .list-search {
    display: flex;
    align-items: center;
    gap: 10px;
    background: var(--bg-card);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: 999px;
    padding: 8px 16px;
    margin-bottom: 1rem;
  }
  .list-search svg { color: var(--text-muted); flex-shrink: 0; }
  .list-search-input {
    flex: 1; background: none; border: none; color: var(--text);
    font-size: 0.88rem; font-family: inherit; outline: none;
  }
  .list-search-input::placeholder { color: var(--text-muted); }

  .list-count {
    font-size: 0.82rem;
    color: var(--text-muted);
  }

  .subtitle {
    color: var(--text-muted);
    font-size: 0.88rem;
    margin-top: 0.25rem;
  }

  /* ── Browse layout ── */
  .browse-layout {
    display: flex;
    gap: 1.25rem;
    align-items: flex-start;
  }

  .sidebar-filters {
    width: 220px;
    flex-shrink: 0;
    position: sticky;
    top: 74px;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    background: var(--bg-card);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius-lg);
    padding: 1rem;
    box-shadow: var(--gold-glow);
  }

  .sf-section { margin-bottom: 0.75rem; }

  .sf-label {
    display: block;
    font-size: 0.68rem;
    font-weight: 700;
    color: var(--accent);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    margin-bottom: 0.4rem;
    opacity: 0.6;
  }

  .sf-input {
    width: 100%;
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    padding: 0.5rem 0.7rem;
    color: var(--text);
    font-size: 0.82rem;
    transition: var(--transition);
  }
  .sf-input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px rgba(232,185,49,0.08), 0 0 12px rgba(232,185,49,0.05);
  }
  .sf-input::placeholder { color: var(--text-muted); }
  .sf-input.sm { width: 100%; }

  /* Hide number spinners */
  .sf-input[type="number"]::-webkit-inner-spin-button,
  .sf-input[type="number"]::-webkit-outer-spin-button { -webkit-appearance: none; }
  .sf-input[type="number"] { -moz-appearance: textfield; }

  .sf-select {
    width: 100%;
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    padding: 0.5rem 0.7rem;
    color: var(--text);
    font-size: 0.82rem;
    transition: var(--transition);
    cursor: pointer;
  }
  .sf-select:focus { border-color: var(--accent); }
  .sf-select option { background: var(--bg-card); color: var(--text); }

  .sf-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }

  .sf-chip {
    background: rgba(232,185,49,0.04);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: 999px;
    padding: 0.3rem 0.65rem;
    color: var(--text-dim);
    font-size: 0.72rem;
    font-weight: 500;
    transition: var(--transition);
  }
  .sf-chip:hover { color: var(--text); border-color: rgba(232,185,49,0.2); }
  .sf-chip.active {
    background: rgba(232,185,49,0.12);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 700;
  }

  .sf-range {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .sf-dash { color: var(--text-muted); font-size: 0.8rem; }

  .reset-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    background: none;
    color: var(--red);
    font-size: 0.78rem;
    font-weight: 500;
    padding: 0.45rem 0.7rem;
    border-radius: var(--radius);
    transition: var(--transition);
    width: 100%;
  }
  .reset-btn:hover { background: rgba(239,68,68,0.08); }

  .browse-main { flex: 1; min-width: 0; }

  .results-count {
    font-size: 0.78rem;
    color: var(--text-muted);
    margin-bottom: 0.5rem;
  }

  /* ── Empty state ── */
  .empty {
    text-align: center;
    color: var(--text-dim);
    padding: 5rem 1.5rem;
    font-size: 0.95rem;
    background: var(--bg-card);
    border-radius: var(--radius-lg);
    border: 1px solid rgba(232,185,49,0.08);
  }

  /* ── Global buttons ── */
  :global(.btn-primary) {
    background: var(--accent);
    color: #0c0c0e;
    padding: 0.55rem 1.3rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 700;
    transition: var(--transition);
    box-shadow: 0 0 16px rgba(232,185,49,0.2);
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
  :global(.btn-primary:hover:not(:disabled)) {
    background: var(--accent-light);
    box-shadow: 0 0 24px rgba(232,185,49,0.35);
    transform: translateY(-1px);
  }
  :global(.btn-primary:disabled) { opacity: 0.4; cursor: not-allowed; transform: none !important; }

  :global(.btn-ghost) {
    background: transparent;
    color: var(--text-dim);
    padding: 0.5rem 0.85rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 500;
    border: 1px solid transparent;
    transition: var(--transition);
  }
  :global(.btn-ghost:hover) { color: var(--accent); background: rgba(232,185,49,0.05); border-color: rgba(232,185,49,0.1); }

  :global(.btn-danger) {
    background: var(--red);
    color: white;
    padding: 0.55rem 1.3rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 600;
    transition: var(--transition);
    box-shadow: 0 0 12px rgba(239,68,68,0.2);
  }
  :global(.btn-danger:hover:not(:disabled)) {
    transform: translateY(-1px);
    box-shadow: 0 0 20px rgba(239,68,68,0.35);
  }

  /* ── Evaluator button ── */
  .btn-eval {
    background: transparent;
    color: var(--text-dim);
    padding: 0.5rem 0.85rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 500;
    border: 1px solid transparent;
    transition: var(--transition);
  }
  .btn-eval:hover { color: var(--accent); background: rgba(232,185,49,0.05); }

  /* ── Wallet pill ── */
  .wallet-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(232,185,49,0.04);
    border: 1px solid rgba(232,185,49,0.12);
    border-radius: 999px;
    padding: 5px 6px 5px 12px;
    cursor: pointer;
    transition: var(--transition);
    color: var(--text-dim);
  }
  .wallet-pill:hover { border-color: rgba(232,185,49,0.3); background: rgba(232,185,49,0.08); box-shadow: 0 0 12px rgba(232,185,49,0.08); }
  .wallet-bal { font-size: 0.82rem; font-weight: 600; color: var(--text); }
  .wallet-bal.loading { opacity: 0.5; }
  .wallet-fiat { font-size: 0.68rem; font-weight: 500; color: var(--text-muted); margin-left: 2px; }
  .wallet-topup {
    font-size: 0.72rem; font-weight: 700; color: #0c0c0e;
    background: var(--accent); border-radius: 999px;
    padding: 3px 10px;
  }

  /* ── Top Up modal ── */
  .topup-overlay {
    position: fixed; inset: 0; background: rgba(0,0,0,0.8); z-index: 1000;
    display: flex; align-items: center; justify-content: center;
    backdrop-filter: blur(8px);
  }
  .topup-modal {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.15); border-radius: var(--radius-xl);
    padding: 1.75rem; width: 420px; max-width: 92%;
    box-shadow: 0 0 40px rgba(232,185,49,0.06), 0 20px 60px rgba(0,0,0,0.5);
  }
  .topup-header {
    display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.25rem;
  }
  .topup-header h2 { font-size: 1.15rem; font-weight: 700; color: var(--accent); }
  .topup-close { background: none; color: var(--text-muted); padding: 4px; border-radius: var(--radius); transition: color 0.15s; }
  .topup-close:hover { color: var(--accent); }

  .topup-balance {
    display: flex; align-items: center; gap: 10px;
    background: var(--bg); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius); padding: 16px; margin-bottom: 1.25rem;
  }
  .topup-bal-label { font-size: 0.78rem; color: var(--text-muted); }
  .topup-bal-value { font-size: 1.3rem; font-weight: 700; color: var(--accent); margin-left: auto; }
  .topup-bal-fiat { display: block; font-size: 0.78rem; font-weight: 500; color: var(--text-muted); text-align: right; margin-top: 2px; }
  .topup-refresh {
    background: none; color: var(--text-muted); padding: 4px; border-radius: 6px; transition: color 0.15s;
  }
  .topup-refresh:hover { color: var(--accent); }
  .topup-refresh .spinning { animation: spin 0.8s linear infinite; }
  @keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

  .topup-section { margin-bottom: 1rem; }
  .topup-label {
    display: block; font-size: 0.72rem; font-weight: 700; color: var(--accent);
    text-transform: uppercase; letter-spacing: 0.08em; margin-bottom: 0.3rem;
    opacity: 0.6;
  }
  .topup-hint { font-size: 0.8rem; color: var(--text-dim); margin-bottom: 0.6rem; }
  .topup-addr {
    display: flex; align-items: center; gap: 8px;
    background: var(--bg); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius); padding: 10px 12px;
  }
  .topup-addr code {
    flex: 1; font-size: 0.72rem; color: var(--text); word-break: break-all;
    font-family: 'SF Mono', 'Fira Code', monospace;
  }
  .topup-copy {
    flex-shrink: 0; font-size: 0.75rem; font-weight: 700;
    background: var(--accent); color: #0c0c0e;
    border-radius: 6px; padding: 4px 12px; transition: var(--transition);
  }
  .topup-copy:hover:not(:disabled) { background: var(--accent-light); box-shadow: 0 0 10px rgba(232,185,49,0.2); }

  .withdraw-btn {
    width: 100%; padding: 10px 16px;
    background: rgba(239,68,68,0.08); border: 1px solid rgba(239,68,68,0.2);
    border-radius: 8px; color: #f87171;
    font-size: 13px; font-weight: 600;
    cursor: pointer; transition: all 0.15s;
  }
  .withdraw-btn:hover:not(:disabled) { background: rgba(239,68,68,0.15); border-color: rgba(239,68,68,0.35); }
  .withdraw-btn:disabled { opacity: 0.4; cursor: not-allowed; }

  .withdraw-confirm { max-width: 380px; }
  .withdraw-desc { font-size: 13px; color: var(--text-dim); margin-bottom: 16px; }
  .withdraw-input {
    width: 100%; padding: 10px 14px;
    background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 8px; color: var(--text); font-size: 14px;
  }
  .withdraw-input:focus { border-color: var(--accent); outline: none; box-shadow: 0 0 0 3px rgba(232,185,49,0.1); }
  .withdraw-error { display: block; font-size: 12px; color: var(--red); margin-top: 6px; }
  .withdraw-actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
  .withdraw-cancel {
    padding: 8px 16px; background: none; border: 1px solid var(--border);
    border-radius: 8px; color: var(--text-dim); font-size: 13px; cursor: pointer;
  }
  .withdraw-cancel:hover { border-color: var(--border-hover); color: var(--text); }
  .withdraw-submit {
    padding: 8px 20px; background: var(--accent); border: none;
    border-radius: 8px; color: #000; font-size: 13px; font-weight: 600; cursor: pointer;
  }
  .withdraw-submit:hover { background: var(--accent-light); }
  .withdraw-submit:disabled { opacity: 0.4; cursor: not-allowed; }

  .topup-info {
    display: flex; align-items: flex-start; gap: 8px;
    font-size: 0.78rem; color: var(--text-dim); line-height: 1.5;
    background: rgba(232,185,49,0.04); border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius); padding: 10px 12px;
  }
  .topup-info svg { flex-shrink: 0; margin-top: 2px; color: var(--accent); }

  /* ── Pagination ── */
  .pagination {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    margin-top: 1.5rem;
    padding: 0.75rem 0;
  }

  .pg-btn {
    min-width: 36px;
    height: 36px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: rgba(232,185,49,0.04);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    color: var(--text-dim);
    font-size: 0.85rem;
    font-weight: 500;
    transition: var(--transition);
  }
  .pg-btn:hover:not(:disabled) {
    color: var(--accent);
    border-color: rgba(232,185,49,0.3);
    background: rgba(232,185,49,0.08);
  }
  .pg-btn.active {
    background: var(--accent);
    border-color: var(--accent);
    color: #0c0c0e;
    font-weight: 700;
    box-shadow: 0 0 12px rgba(232,185,49,0.25);
  }
  .pg-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .pg-dots {
    color: var(--text-muted);
    font-size: 0.85rem;
    padding: 0 0.25rem;
  }

  /* ── Page transition ── */
  @keyframes fadeSlideIn {
    from {
      opacity: 0;
      transform: translateY(12px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .page-transition {
    animation: fadeSlideIn 0.3s ease-out;
  }
  .view-transition {
    animation: fadeSlideIn 0.2s ease-out;
  }

  /* Skeleton cards */
  .skeleton-grid {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .skeleton-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 24px 28px;
  }
  .sk-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 14px;
  }
  .sk-tags {
    display: flex;
    gap: 6px;
    margin-top: 14px;
  }
  .sk-footer {
    display: flex;
    justify-content: space-between;
    margin-top: 14px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }

  /* Profile Setup Gate */
  .setup-overlay {
    position: fixed; inset: 0; z-index: 200;
    background: rgba(0,0,0,0.75); backdrop-filter: blur(12px);
    display: flex; align-items: center; justify-content: center;
  }
  .setup-card {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.15);
    border-radius: 16px; padding: 2.5rem 2rem; width: min(400px, 90vw);
    text-align: center; box-shadow: 0 8px 40px rgba(0,0,0,0.5);
  }
  .setup-icon { margin-bottom: 1rem; }
  .setup-card h2 { font-size: 1.3rem; margin-bottom: 0.4rem; }
  .setup-sub { font-size: 0.85rem; color: var(--text-muted); margin-bottom: 1.2rem; }
  .setup-error {
    background: rgba(239,68,68,0.1); border: 1px solid rgba(239,68,68,0.2);
    color: #ef4444; padding: 0.5rem; border-radius: 8px; font-size: 0.82rem; margin-bottom: 0.8rem;
  }
  .setup-field input {
    width: 100%; padding: 0.7rem 1rem; background: var(--bg); border: 1px solid rgba(232,185,49,0.15);
    border-radius: 10px; color: var(--text); font-size: 1rem; font-family: inherit; text-align: center;
  }
  .setup-field input:focus { outline: none; border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.1); }
  .setup-field input::placeholder { color: var(--text-muted); }
  .setup-btn {
    width: 100%; margin-top: 1rem; padding: 0.7rem; border-radius: 10px;
    background: var(--accent); color: #0c0c0e; font-weight: 700; font-size: 0.95rem;
    border: none; cursor: pointer; font-family: inherit;
  }
  .setup-btn:disabled { opacity: 0.4; cursor: not-allowed; }
  .setup-btn:hover:not(:disabled) { background: var(--accent-light); }
  .setup-logout {
    display: block; margin: 0.8rem auto 0; background: none; border: none; color: var(--text-muted);
    font-size: 0.78rem; cursor: pointer; font-family: inherit;
  }
  .setup-logout:hover { color: var(--text); }
  .setup-steps {
    display: flex; align-items: center; justify-content: center; gap: 0; margin-bottom: 1.5rem;
  }
  .setup-dot {
    width: 28px; height: 28px; border-radius: 50%; display: flex; align-items: center; justify-content: center;
    font-size: 0.75rem; font-weight: 700; border: 2px solid rgba(232,185,49,0.2); color: var(--text-muted);
    background: transparent;
  }
  .setup-dot.active { border-color: var(--accent); color: var(--accent); background: rgba(232,185,49,0.1); }
  .setup-dot.done { border-color: var(--green); color: var(--green); background: rgba(34,197,94,0.1); }
  .setup-line { width: 40px; height: 2px; background: rgba(232,185,49,0.15); }
  .setup-line.done { background: var(--green); }
  .seed-box {
    background: var(--bg); border: 1px solid rgba(232,185,49,0.12); border-radius: 10px;
    padding: 1rem; margin: 0.75rem 0; min-height: 100px; display: flex; flex-direction: column;
    align-items: center; justify-content: center;
  }
  .seed-words { display: flex; flex-wrap: wrap; gap: 6px; justify-content: center; }
  .seed-word {
    background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.1);
    padding: 4px 10px; border-radius: 6px; font-size: 0.85rem; font-family: monospace;
  }
  .seed-word small { color: var(--text-muted); margin-right: 4px; font-size: 0.65rem; }
  .seed-copy {
    margin-top: 0.6rem; background: none; border: none; color: var(--accent);
    font-size: 0.78rem; cursor: pointer; font-family: inherit;
  }
  .seed-copy:hover { text-decoration: underline; }
  .seed-reveal-btn {
    display: flex; align-items: center; gap: 0.5rem; background: none; border: 1px solid rgba(232,185,49,0.15);
    color: var(--text-dim); padding: 0.6rem 1.2rem; border-radius: 8px; cursor: pointer; font-family: inherit;
    font-size: 0.85rem;
  }
  .seed-reveal-btn:hover { border-color: var(--accent); color: var(--text); }

</style>
