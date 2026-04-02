<script>
  import "../index.scss";
  import { backend } from "$lib/canisters";
  import { initAuth, isAuthenticated, isUnlocked, hasSavedSession, needsPasswordSetup, setSessionPassword, saveEncryptedMnemonic, actor, principal as authPrincipal, logout } from "$lib/auth.js";
  import { icpPrice, icpPriceChange, fetchICPPrice } from "$lib/utils.js";
  import { balance, balanceLoading, refreshBalance, formatBalance } from "$lib/wallet.js";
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
  import DevPanel from "$lib/DevPanel.svelte";
  import ChatWidget from "$lib/ChatWidget.svelte";

  import { onMount } from 'svelte';

  let bounties = $state([]);
  let loading = $state(true);
  let view = $state("list"); // "list" | "create" | "detail" | "auth" | "profile" | "admin" | "evaluator" | "eval-dashboard"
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
    const validViews = ['create', 'auth', 'profile', 'admin', 'evaluator', 'eval-dashboard', 'privacy', 'terms'];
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

  onMount(() => {
    window.addEventListener('hashchange', handleHashChange);
    // Apply initial hash route
    const route = parseHash();
    if (route.view === 'detail' && route.bountyId != null) {
      loadBountyById(route.bountyId);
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
  let depositCopied = $state(false);

  isAuthenticated.subscribe(v => { loggedIn = v; });
  authPrincipal.subscribe(v => { currentPrincipal = v; });
  actor.subscribe(v => { authedBackend = v; });
  isUnlocked.subscribe(v => { unlocked = v; });
  hasSavedSession.subscribe(v => { hasSaved = v; });
  balance.subscribe(v => { userBalance = v; });
  balanceLoading.subscribe(v => { balLoading = v; });

  // Use authenticated actor when available, fallback to anonymous
  let activeBackend = $derived(authedBackend || backend);

  function onAuth() {
    navigateTo("profile");
  }

  async function doLogout() {
    await logout();
    goBack();
  }

  async function openTopUp() {
    showTopUp = true;
    depositCopied = false;
    if (!depositAddr && authedBackend) {
      try { depositAddr = await authedBackend.get_deposit_address(); } catch {}
    }
    refreshBalance();
  }

  function copyDeposit() {
    navigator.clipboard.writeText(depositAddr);
    depositCopied = true;
    setTimeout(() => depositCopied = false, 2000);
  }

  $effect(() => { initAuth(); });

  // ── ICP Price ──
  let price = $state(null);
  let priceChange = $state(null);
  icpPrice.subscribe(v => price = v);
  icpPriceChange.subscribe(v => priceChange = v);

  $effect(() => {
    fetchICPPrice();
    const interval = setInterval(fetchICPPrice, 60_000);
    return () => clearInterval(interval);
  });

  // Load nickname for chat widget
  $effect(() => {
    if (loggedIn && authedBackend) {
      authedBackend.get_my_profile().then(res => {
        if (res.length > 0 && res[0].nickname) currentNickname = res[0].nickname;
      }).catch(() => {});
    } else {
      currentNickname = null;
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

  async function loadBounties() {
    loading = true;
    try {
      const result = await activeBackend.list_bounties();
      bounties = result.map(([id, b]) => ({ ...b, id }));
    } catch (e) {
      console.error("Failed to load bounties:", e);
    }
    loading = false;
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
  }

  function navigateTo(v) {
    view = v;
    updateHash(v);
  }

  $effect(() => { loadBounties(); });

  // ── Auto-refresh polling ──
  $effect(() => {
    if (view !== 'list') return;
    const interval = setInterval(() => {
      if (!document.hidden) loadBounties();
    }, 15_000);
    return () => clearInterval(interval);
  });
</script>

{#if hasSaved && !unlocked}
  <LockScreen />
{:else}
<div class="app">
  <nav class="topbar">
    <div class="topbar-left">
      <button class="logo" onclick={() => goBack()}>
        <span class="logo-icon">B</span>
        <span>BoBounty</span>
      </button>
    </div>
    <div class="topbar-right">
      {#if price != null}
        <div class="icp-ticker">
          <span class="ticker-label">ICP</span>
          <span class="ticker-price">${price.toFixed(2)}</span>
          {#if priceChange != null}
            <span class="ticker-change" class:up={priceChange >= 0} class:down={priceChange < 0}>
              {priceChange >= 0 ? '+' : ''}{priceChange.toFixed(1)}%
            </span>
          {/if}
        </div>
      {/if}
      {#if loggedIn}
        <div class="wallet-pill" onclick={openTopUp}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 12V7H5a2 2 0 0 1 0-4h14v4"/><path d="M3 5v14a2 2 0 0 0 2 2h16v-5"/><path d="M18 12a2 2 0 0 0 0 4h4v-4z"/></svg>
          <span class="wallet-bal" class:loading={balLoading}>{formatBalance(userBalance)} ICP</span>
          <span class="wallet-topup">Top Up</span>
        </div>
      {/if}
      {#if view === "list"}
        <button class="btn-ghost admin-btn" onclick={() => navigateTo("admin")}>Admin</button>
        {#if loggedIn}
          {#if isEvaluator}
            <button class="btn-eval" onclick={() => navigateTo("eval-dashboard")}>Evaluator</button>
          {:else}
            <button class="btn-eval" onclick={() => navigateTo("evaluator")}>Become Evaluator</button>
          {/if}
          <button class="btn-ghost" onclick={() => { viewProfilePrincipal = null; navigateTo("profile"); }}>Profile</button>
        {:else}
          <button class="btn-ghost" onclick={() => navigateTo("auth")}>Sign in</button>
        {/if}
        <button class="btn-primary" onclick={() => navigateTo(loggedIn ? "create" : "auth")}>+ New bounty</button>
      {:else}
        <button class="btn-ghost" onclick={() => goBack()}>Back to list</button>
      {/if}
    </div>
  </nav>

  <main class="content">
    {#if view === "evaluator"}
      <EvaluatorLanding backend={activeBackend} principal={currentPrincipal} onback={() => { checkEvaluatorStatus(); goBack(); }} ongotodashboard={() => { checkEvaluatorStatus(); navigateTo("eval-dashboard"); }} />
    {:else if view === "eval-dashboard"}
      <EvaluatorDashboard backend={activeBackend} principal={currentPrincipal} onback={() => goBack()} onnavigate={(id) => { const b = bounties.find(x => Number(x.id) === Number(id)); if (b) { selectBounty(b); } else { loadBountyById(Number(id)); }}} />
    {:else if view === "admin"}
      <AdminPanel backend={activeBackend} onback={() => goBack()} onviewprofile={(p) => { viewProfilePrincipal = p; navigateTo("profile"); }} />
    {:else if view === "create"}
      <CreateBounty backend={activeBackend} oncreated={() => goBack()} />
    {:else if view === "auth"}
      <Auth onauthenticated={onAuth} />
    {:else if view === "profile"}
      <Profile backend={activeBackend} principal={viewProfilePrincipal || currentPrincipal} isOwn={!viewProfilePrincipal || viewProfilePrincipal === currentPrincipal} onback={() => { viewProfilePrincipal = null; goBack(); }} />
    {:else if view === "privacy"}
      <LegalPage type="privacy" onback={() => goBack()} />
    {:else if view === "terms"}
      <LegalPage type="terms" onback={() => goBack()} />
    {:else if view === "detail" && selectedBounty}
      <BountyDetail bounty={selectedBounty} backend={activeBackend} principal={currentPrincipal} onback={() => goBack()} />
    {:else}
      <div class="list-header">
        <h1>Bounties</h1>
        <span class="list-count">{filtered.length} results</span>
      </div>

      <div class="browse-layout">
        <!-- Sidebar filters -->
        <aside class="sidebar-filters">
          <div class="sf-section">
            <span class="sf-label">Search</span>
            <input class="sf-input" type="text" placeholder="Search..." bind:value={search} />
          </div>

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
          {#if loading}
            <div class="empty">Loading...</div>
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
  </main>

  <Footer onnavigate={(v) => { navigateTo(v); }} />

  <DevPanel backend={activeBackend} onrefresh={() => loadBounties()} />
  <ChatWidget principal={currentPrincipal} nickname={currentNickname} />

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
          <span class="topup-bal-value">{formatBalance(userBalance)} ICP</span>
          <button class="topup-refresh" onclick={refreshBalance} disabled={balLoading}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" class:spinning={balLoading}><path d="M21 2v6h-6"/><path d="M3 12a9 9 0 0 1 15-6.7L21 8"/><path d="M3 22v-6h6"/><path d="M21 12a9 9 0 0 1-15 6.7L3 16"/></svg>
          </button>
        </div>

        <div class="topup-section">
          <span class="topup-label">Deposit Address</span>
          <p class="topup-hint">Send ICP from NNS, Plug, or any exchange to this address.</p>
          <div class="topup-addr">
            <code>{depositAddr || '...'}</code>
            <button class="topup-copy" onclick={copyDeposit} disabled={!depositAddr}>
              {depositCopied ? 'Copied!' : 'Copy'}
            </button>
          </div>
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

{#if showPwdSetup && loggedIn}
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
    position: fixed; inset: 0; background: rgba(0,0,0,0.7); z-index: 1000;
    display: flex; align-items: center; justify-content: center;
    backdrop-filter: blur(4px);
  }
  .pwd-modal {
    background: var(--bg-card); border: 1px solid var(--border); border-radius: 20px;
    padding: 2rem; width: 380px; max-width: 90%;
  }
  .pwd-modal h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 0.5rem; text-align: center; }
  .pwd-desc { font-size: 0.85rem; color: #777; text-align: center; margin-bottom: 1.5rem; line-height: 1.5; }
  .pwd-field { display: flex; flex-direction: column; gap: 0.3rem; margin-bottom: 1rem; }
  .pwd-field label { font-size: 0.82rem; color: #888; font-weight: 500; }
  .pwd-field input {
    padding: 0.7rem 1rem; background: rgba(255,255,255,0.03); border: 1px solid var(--border);
    border-radius: 10px; color: var(--text); font-size: 0.95rem; font-family: inherit;
  }
  .pwd-field input:focus { outline: none; border-color: var(--accent); box-shadow: 0 0 0 3px rgba(245,158,11,0.08); }
  .pwd-hint { font-size: 0.72rem; color: #555; line-height: 1.4; margin-top: 2px; }
  .pwd-error {
    color: #f87171; font-size: 0.85rem; padding: 0.5rem 0.75rem;
    background: rgba(248,113,113,0.08); border: 1px solid rgba(248,113,113,0.15);
    border-radius: 8px; margin-bottom: 0.75rem;
  }
  .pwd-submit { width: 100%; padding: 0.75rem; font-size: 0.95rem; margin-top: 0.5rem; }

  .app {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
  }

  /* ── Topbar ── */
  .topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2rem;
    height: 56px;
    border-bottom: 1px solid var(--border);
    background: rgba(19, 20, 28, 0.85);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    position: sticky;
    top: 0;
    z-index: 100;
  }

  .topbar-left { display: flex; align-items: center; gap: 24px; }
  .topbar-right { display: flex; align-items: center; gap: 8px; }

  .icp-ticker {
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(255,255,255,0.04);
    border: 1px solid rgba(255,255,255,0.08);
    border-radius: 999px;
    padding: 5px 12px;
    margin-right: 6px;
    font-size: 13px;
    font-weight: 600;
  }
  .ticker-label { color: var(--text-muted); font-size: 11px; text-transform: uppercase; letter-spacing: 0.04em; }
  .ticker-price { color: #fff; }
  .ticker-change { font-size: 12px; font-weight: 700; }
  .ticker-change.up { color: var(--green, #22c55e); }
  .ticker-change.down { color: var(--red, #ef4444); }

  .logo {
    background: none;
    color: #fff;
    font-size: 1.05rem;
    font-weight: 700;
    letter-spacing: -0.02em;
    display: flex;
    align-items: center;
    gap: 10px;
    transition: opacity 0.2s;
  }
  .logo:hover { opacity: 0.8; }

  .logo-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 30px;
    height: 30px;
    background: linear-gradient(135deg, var(--accent), var(--accent-dark));
    color: #fff;
    border-radius: 8px;
    font-size: 14px;
    font-weight: 800;
    box-shadow: 0 2px 8px var(--accent-glow);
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

  .content :global(.wizard) { align-self: center; }
  .content:has(.admin) { max-width: 1160px; }

  .admin-btn {
    border-color: rgba(245,158,11,0.2) !important;
    color: var(--accent) !important;
    font-size: 0.82rem;
  }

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
    color: #fff;
    letter-spacing: -0.03em;
  }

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
    top: 72px;
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 1rem;
  }

  .sf-section { margin-bottom: 0.75rem; }

  .sf-label {
    display: block;
    font-size: 0.68rem;
    font-weight: 600;
    color: #555;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    margin-bottom: 0.4rem;
  }

  .sf-input {
    width: 100%;
    background: rgba(255,255,255,0.03);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.5rem 0.7rem;
    color: var(--text);
    font-size: 0.82rem;
    transition: var(--transition);
  }
  .sf-input:focus {
    border-color: var(--accent-light);
    box-shadow: 0 0 0 3px rgba(245,158,11,0.08);
  }
  .sf-input::placeholder { color: var(--text-muted); }
  .sf-input.sm { width: 100%; }

  /* Hide number spinners */
  .sf-input[type="number"]::-webkit-inner-spin-button,
  .sf-input[type="number"]::-webkit-outer-spin-button { -webkit-appearance: none; }
  .sf-input[type="number"] { -moz-appearance: textfield; }

  .sf-select {
    width: 100%;
    background: rgba(255,255,255,0.03);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 0.5rem 0.7rem;
    color: var(--text);
    font-size: 0.82rem;
    transition: var(--transition);
    cursor: pointer;
  }
  .sf-select:focus { border-color: var(--accent-light); }
  .sf-select option { background: var(--bg-card); color: var(--text); }

  .sf-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }

  .sf-chip {
    background: rgba(255,255,255,0.03);
    border: 1px solid rgba(255,255,255,0.06);
    border-radius: 999px;
    padding: 0.3rem 0.65rem;
    color: #777;
    font-size: 0.72rem;
    font-weight: 500;
    transition: var(--transition);
  }
  .sf-chip:hover { color: #ccc; border-color: rgba(255,255,255,0.12); }
  .sf-chip.active {
    background: rgba(245,158,11,0.12);
    border-color: var(--accent);
    color: var(--accent-light);
    font-weight: 600;
  }

  .sf-range {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }
  .sf-dash { color: #444; font-size: 0.8rem; }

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
    border-radius: 8px;
    transition: var(--transition);
    width: 100%;
  }
  .reset-btn:hover { background: rgba(239,68,68,0.08); }

  .browse-main { flex: 1; min-width: 0; }

  .results-count {
    font-size: 0.78rem;
    color: #555;
    margin-bottom: 0.5rem;
  }

  /* ── Empty state ── */
  .empty {
    text-align: center;
    color: #777;
    padding: 5rem 1.5rem;
    font-size: 0.95rem;
    background: var(--bg-card);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
  }

  /* ── Global buttons ── */
  :global(.btn-primary) {
    background: linear-gradient(135deg, var(--accent), var(--accent-dark));
    color: white;
    padding: 0.55rem 1.3rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 600;
    transition: var(--transition);
    box-shadow: 0 2px 10px rgba(245,158,11,0.25);
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }
  :global(.btn-primary:hover:not(:disabled)) {
    transform: translateY(-2px);
    box-shadow: 0 6px 20px rgba(245,158,11,0.4);
  }
  :global(.btn-primary:disabled) { opacity: 0.5; cursor: not-allowed; transform: none !important; }

  :global(.btn-ghost) {
    background: transparent;
    color: #888;
    padding: 0.5rem 0.85rem;
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 500;
    border: none;
    transition: var(--transition);
  }
  :global(.btn-ghost:hover) { color: #fff; background: rgba(255,255,255,0.05); }

  :global(.btn-danger) {
    background: linear-gradient(135deg, var(--red), #dc2626);
    color: white;
    padding: 0.55rem 1.3rem;
    border-radius: var(--radius);
    font-size: 0.875rem;
    font-weight: 600;
    transition: var(--transition);
    box-shadow: 0 2px 10px rgba(239,68,68,0.2);
  }
  :global(.btn-danger:hover:not(:disabled)) {
    transform: translateY(-2px);
    box-shadow: 0 6px 20px rgba(239,68,68,0.35);
  }

  /* ── Evaluator button ── */
  .btn-eval {
    background: transparent;
    color: #888;
    padding: 0.5rem 0.85rem;
    border-radius: 8px;
    font-size: 0.875rem;
    font-weight: 500;
    border: none;
    transition: var(--transition);
  }
  .btn-eval:hover { color: #fff; background: rgba(255,255,255,0.05); }

  /* ── Wallet pill ── */
  .wallet-pill {
    display: flex;
    align-items: center;
    gap: 6px;
    background: rgba(255,255,255,0.04);
    border: 1px solid var(--border);
    border-radius: 999px;
    padding: 5px 6px 5px 12px;
    cursor: pointer;
    transition: var(--transition);
    color: var(--text-dim);
  }
  .wallet-pill:hover { border-color: rgba(245,158,11,0.3); background: rgba(255,255,255,0.06); }
  .wallet-bal { font-size: 0.82rem; font-weight: 600; color: var(--text); }
  .wallet-bal.loading { opacity: 0.5; }
  .wallet-topup {
    font-size: 0.72rem; font-weight: 600; color: var(--accent);
    background: rgba(245,158,11,0.12); border-radius: 999px;
    padding: 3px 10px;
  }

  /* ── Top Up modal ── */
  .topup-overlay {
    position: fixed; inset: 0; background: rgba(0,0,0,0.7); z-index: 1000;
    display: flex; align-items: center; justify-content: center;
    backdrop-filter: blur(4px);
  }
  .topup-modal {
    background: var(--bg-card); border: 1px solid var(--border); border-radius: 20px;
    padding: 1.75rem; width: 420px; max-width: 92%;
  }
  .topup-header {
    display: flex; justify-content: space-between; align-items: center; margin-bottom: 1.25rem;
  }
  .topup-header h2 { font-size: 1.15rem; font-weight: 700; }
  .topup-close { background: none; color: #777; padding: 4px; border-radius: 8px; transition: color 0.15s; }
  .topup-close:hover { color: #fff; }

  .topup-balance {
    display: flex; align-items: center; gap: 10px;
    background: rgba(255,255,255,0.03); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 16px; margin-bottom: 1.25rem;
  }
  .topup-bal-label { font-size: 0.78rem; color: var(--text-muted); }
  .topup-bal-value { font-size: 1.3rem; font-weight: 700; color: var(--accent-light); margin-left: auto; }
  .topup-refresh {
    background: none; color: var(--text-muted); padding: 4px; border-radius: 6px; transition: color 0.15s;
  }
  .topup-refresh:hover { color: var(--accent); }
  .topup-refresh .spinning { animation: spin 0.8s linear infinite; }
  @keyframes spin { from { transform: rotate(0deg); } to { transform: rotate(360deg); } }

  .topup-section { margin-bottom: 1rem; }
  .topup-label {
    display: block; font-size: 0.72rem; font-weight: 600; color: var(--text-muted);
    text-transform: uppercase; letter-spacing: 0.06em; margin-bottom: 0.3rem;
  }
  .topup-hint { font-size: 0.8rem; color: var(--text-dim); margin-bottom: 0.6rem; }
  .topup-addr {
    display: flex; align-items: center; gap: 8px;
    background: rgba(0,0,0,0.3); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 10px 12px;
  }
  .topup-addr code {
    flex: 1; font-size: 0.72rem; color: var(--text); word-break: break-all;
    font-family: 'SF Mono', 'Fira Code', monospace;
  }
  .topup-copy {
    flex-shrink: 0; font-size: 0.75rem; font-weight: 600;
    background: rgba(245,158,11,0.12); color: var(--accent);
    border-radius: 6px; padding: 4px 12px; transition: var(--transition);
  }
  .topup-copy:hover:not(:disabled) { background: rgba(245,158,11,0.2); }

  .topup-info {
    display: flex; align-items: flex-start; gap: 8px;
    font-size: 0.78rem; color: var(--text-muted); line-height: 1.5;
    background: rgba(96,165,250,0.06); border: 1px solid rgba(96,165,250,0.12);
    border-radius: var(--radius); padding: 10px 12px;
  }
  .topup-info svg { flex-shrink: 0; margin-top: 2px; color: var(--cyan); }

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
    background: rgba(255,255,255,0.03);
    border: 1px solid var(--border);
    border-radius: 8px;
    color: #888;
    font-size: 0.85rem;
    font-weight: 500;
    transition: var(--transition);
  }
  .pg-btn:hover:not(:disabled) {
    color: #fff;
    border-color: rgba(245,158,11,0.3);
    background: rgba(245,158,11,0.08);
  }
  .pg-btn.active {
    background: rgba(245,158,11,0.15);
    border-color: var(--accent);
    color: var(--accent-light);
    font-weight: 700;
  }
  .pg-btn:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .pg-dots {
    color: #555;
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

</style>
