<script>
  import { toPrincipal, shortPrincipal, formatICP, parseError } from '$lib/utils.js';
  import { CATEGORIES } from '$lib/create-bounty/bounty-utils.js';

  let { backend, principal, onback, onnavigate } = $props();

  let loading = $state(true);
  let profile = $state(null);
  let reputationMap = $state([]);
  let pendingBounties = $state([]);
  let allEvaluators = $state([]);
  let status = $state("");
  let statusType = $state("");

  let newCategory = $state("");
  let registering = $state(false);
  let unregisteringCat = $state(null);
  let acceptingId = $state(null);
  let openFaq = $state(null);
  let activeTab = $state("categories"); // "categories" | "pending" | "howto"

  const categoryIcons = {
    development: "M16 18l6-6-6-6M8 6l-6 6 6 6",
    security: "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z",
    solidity: "M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5",
    rust: "M16 18l6-6-6-6M8 6l-6 6 6 6",
    "bug-hunting": "M22 11.08V12a10 10 0 11-5.93-9.14M22 4L12 14.01l-3-3",
  };
  const defaultIcon = "M4 6h16M4 12h16M4 18h7";

  // Flat list of all subcategories for backward compat
  const defaultCategories = CATEGORIES.flatMap(c =>
    c.subs.map(s => ({ name: s.value, label: s.label, icon: categoryIcons[s.value] || defaultIcon, parent: c.value }))
  );

  let expandedGroup = $state(null);

  // Load all categories from evaluator pool (for "Join" suggestions)
  let poolCategories = $state([]);

  async function loadPoolCategories() {
    try {
      const cats = await backend.list_evaluator_categories?.();
      if (cats) {
        const defaultNames = new Set(defaultCategories.map(c => c.name));
        poolCategories = cats
          .filter(([name]) => !defaultNames.has(name))
          .filter(([, count]) => count >= 1) // show to evaluators at 1+, but creators see at 10+
          .sort((a, b) => Number(b[1]) - Number(a[1]));
      }
    } catch {}
  }

  async function loadData() {
    loading = true;
    try {
      const [profileRes, repRes, pendingRes, evalRes] = await Promise.all([
        backend.get_my_profile(),
        backend.get_reputation_map(toPrincipal(principal)),
        backend.get_my_pending_evaluations(),
        backend.list_evaluators(),
      ]);

      profile = profileRes.length > 0 ? profileRes[0] : null;
      reputationMap = repRes;
      allEvaluators = evalRes;

      const bounties = await Promise.all(
        pendingRes.map(id => backend.get_bounty(id).then(r => r.length > 0 ? { ...r[0], id } : null))
      );
      pendingBounties = bounties.filter(Boolean);
    } catch (e) {
      console.error("Failed to load evaluator data:", e);
    }
    loading = false;
    loadPoolCategories();
  }

  $effect(() => { if (principal) loadData(); });

  function getRep(category) {
    const entry = reputationMap.find(([cat]) => cat === category);
    return entry ? entry[1] : 0;
  }

  function repColor(m) {
    if (m >= 2.0) return "#22c55e";
    if (m >= 1.5) return "#4ade80";
    if (m >= 0.8) return "#e8b931";
    if (m >= 0.4) return "#f97316";
    return "#ef4444";
  }

  function repTier(m) {
    if (m >= 2.0) return { name: "Expert", color: "#22c55e" };
    if (m >= 1.5) return { name: "Veteran", color: "#4ade80" };
    if (m >= 0.8) return { name: "Active", color: "#e8b931" };
    if (m >= 0.4) return { name: "Novice", color: "#f97316" };
    return { name: "New", color: "#ef4444" };
  }


  function showToast(msg, type) {
    status = msg;
    statusType = type;
    setTimeout(() => { status = ""; }, 3000);
  }

  async function register(category) {
    if (!category.trim()) return;
    registering = true;
    try {
      await backend.register_as_evaluator(category.trim().toLowerCase());
      showToast(`Registered in "${category.trim()}"`, "success");
      newCategory = "";
      await loadData();
    } catch (e) {
      showToast(parseError(e), "error");
    }
    registering = false;
  }

  async function unregister(category) {
    unregisteringCat = category;
    try {
      await backend.unregister_evaluator(category);
      showToast(`Left "${category}"`, "success");
      await loadData();
    } catch (e) {
      showToast(parseError(e), "error");
    }
    unregisteringCat = null;
  }

  async function acceptEvaluation(bountyId) {
    acceptingId = bountyId;
    try {
      await backend.accept_evaluation(bountyId);
      showToast("Accepted! You're now evaluating this bounty.", "success");
      await loadData();
    } catch (e) {
      showToast(parseError(e), "error");
    }
    acceptingId = null;
  }

  function getPhaseKey(bounty) {
    const p = bounty.phase;
    if (p.EvaluatorAcceptance !== undefined) return "EvaluatorAcceptance";
    if (p.BtsEvaluation !== undefined) return "BtsEvaluation";
    return "Other";
  }

  function getDeadline(bounty) {
    const p = bounty.phase;
    if (p.EvaluatorAcceptance) return Number(p.EvaluatorAcceptance.deadline);
    if (p.BtsEvaluation) return Number(p.BtsEvaluation.deadline);
    return 0;
  }

  function timeLeft(deadlineNs) {
    const now = Date.now() * 1e6;
    const diff = deadlineNs - now;
    if (diff <= 0) return "Expired";
    const h = Math.floor(diff / 3.6e12);
    const m = Math.floor((diff % 3.6e12) / 6e10);
    if (h > 24) return `${Math.floor(h/24)}d ${h%24}h`;
    return h > 0 ? `${h}h ${m}m` : `${m}m`;
  }

  function deadlineUrgency(deadlineNs) {
    const diff = deadlineNs - Date.now() * 1e6;
    if (diff <= 0) return "expired";
    if (diff < 3.6e12) return "urgent";     // < 1h
    if (diff < 7.2e12) return "warning";    // < 2h
    return "normal";
  }

  let registeredCategories = $derived(reputationMap.map(([cat]) => cat));
  let suggestedCategories = $derived([
    ...defaultCategories.filter(c => !registeredCategories.includes(c.name)),
    ...poolCategories
      .filter(([name]) => !registeredCategories.includes(name))
      .filter(([name]) => !defaultCategories.some(d => d.name === name))
      .map(([name, count]) => ({
        name,
        label: name.charAt(0).toUpperCase() + name.slice(1),
        icon: "M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5",
        evaluatorCount: Number(count),
      })),
  ]);
  let avgReputation = $derived(reputationMap.length > 0
    ? reputationMap.reduce((sum, [,m]) => sum + m, 0) / reputationMap.length
    : 0
  );
  let myRank = $derived.by(() => {
    if (!principal || allEvaluators.length === 0) return null;
    const pid = principal.toText ? principal.toText() : principal.toString();
    const sorted = [...allEvaluators].sort((a, b) => {
      const aAvg = a.reputation_by_category.reduce((s, [,v]) => s + v, 0) / Math.max(a.reputation_by_category.length, 1);
      const bAvg = b.reputation_by_category.reduce((s, [,v]) => s + v, 0) / Math.max(b.reputation_by_category.length, 1);
      return bAvg - aAvg;
    });
    const idx = sorted.findIndex(e => {
      const ep = e.principal.toText ? e.principal.toText() : e.principal.toString();
      return ep === pid;
    });
    return idx >= 0 ? idx + 1 : null;
  });

  const faqItems = [
    {
      q: "How are evaluators selected?",
      a: "When a submitter challenges a bounty creator's proposed scores, the system uses on-chain VRF (Verifiable Random Function) to randomly select evaluators from the registered pool for that category. You get a 4-hour window to accept the invitation and post your 5% bond.",
      icon: "M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"
    },
    {
      q: "What is Bayesian Truth Serum?",
      a: "BTS is a mathematically proven scoring mechanism. For each submission, you provide a score (0-100) AND predict the probability distribution of how other evaluators will score. The algorithm identifies honest evaluators by cross-referencing scores with predictions \u2014 it's nearly impossible to game because you'd need to simultaneously lie about your score AND accurately predict others' honest scores.",
      icon: "M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v14a2 2 0 01-2 2h-2a2 2 0 01-2-2z"
    },
    {
      q: "What about my bond?",
      a: "You post a 5% bond when accepting an evaluation. If you evaluate honestly (your BTS score is positive), you get your bond back plus a share of the evaluation rewards proportional to your BTS score and reputation. If you're dishonest or don't submit, you lose your bond. The system strongly incentivizes truthful evaluation.",
      icon: "M12 15v2m-6 4h12a2 2 0 002-2v-6a2 2 0 00-2-2H6a2 2 0 00-2 2v6a2 2 0 002 2zm10-10V7a4 4 0 00-8 0v4h8z"
    },
    {
      q: "How does reputation work?",
      a: "Your reputation multiplier (0.0 \u2013 3.0) determines your weight in evaluations and your share of rewards. It starts at 0.8, increases with honest evaluations, and decreases with dishonest ones. It also decays 2% per month of inactivity. Higher reputation = more influence = higher earnings. Think of it as your credibility score.",
      icon: "M13 10V3L4 14h7v7l9-11h-7z"
    },
  ];
</script>

<div class="page">
  <!-- Floating toast -->
  {#if status}
    <div class="toast" class:success={statusType === "success"} class:error={statusType === "error"}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        {#if statusType === "success"}
          <path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><path d="M22 4L12 14.01l-3-3"/>
        {:else}
          <circle cx="12" cy="12" r="10"/><path d="M15 9l-6 6M9 9l6 6"/>
        {/if}
      </svg>
      {status}
    </div>
  {/if}

  <!-- Hero -->
  <div class="hero">
    <button class="back-link" onclick={onback}>
      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>
      Back to bounties
    </button>

    <div class="hero-card">
      <div class="hero-glow"></div>
      <div class="hero-inner">
        <div class="hero-left">
          <div class="hero-badge">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
              <path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/>
            </svg>
          </div>
          <div>
            <h1>Judge Dashboard</h1>
            <p class="hero-sub">Judge bounties honestly. Earn rewards. Build reputation.</p>
          </div>
        </div>
        {#if !loading && registeredCategories.length > 0}
          {@const tier = repTier(avgReputation)}
          <div class="hero-rank">
            <div class="rank-ring" style="--ring-color: {tier.color}">
              <span class="rank-val">{avgReputation.toFixed(1)}</span>
            </div>
            <div class="rank-info">
              <span class="rank-tier" style="color: {tier.color}">{tier.name}</span>
              <span class="rank-label">Avg Reputation</span>
              {#if myRank}
                <span class="rank-pos">#{myRank} of {allEvaluators.length}</span>
              {/if}
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>

  {#if loading}
    <div class="skeleton-grid">
      {#each [1,2,3] as _}
        <div class="skeleton-card"><div class="skeleton-line lg"></div><div class="skeleton-line sm"></div></div>
      {/each}
    </div>
  {:else}

    <!-- Stats strip -->
    <div class="stats">
      <div class="stat">
        <div class="stat-icon eval-icon">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><path d="M22 4L12 14.01l-3-3"/></svg>
        </div>
        <div class="stat-body">
          <span class="stat-num">{profile?.evaluations_done ?? 0}</span>
          <span class="stat-lbl">Evaluations</span>
        </div>
      </div>
      <div class="stat-divider"></div>
      <div class="stat">
        <div class="stat-icon earn-icon">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 1v22M17 5H9.5a3.5 3.5 0 000 7h5a3.5 3.5 0 010 7H6"/></svg>
        </div>
        <div class="stat-body">
          <span class="stat-num">{formatICP(profile?.total_earned ?? 0)} <small>ICP</small></span>
          <span class="stat-lbl">Earned</span>
        </div>
      </div>
      <div class="stat-divider"></div>
      <div class="stat">
        <div class="stat-icon cat-icon">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 6h16M4 12h16M4 18h7"/></svg>
        </div>
        <div class="stat-body">
          <span class="stat-num">{registeredCategories.length}</span>
          <span class="stat-lbl">Categories</span>
        </div>
      </div>
      <div class="stat-divider"></div>
      <div class="stat">
        <div class="stat-icon pending-icon">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>
        </div>
        <div class="stat-body">
          <span class="stat-num">{pendingBounties.length}</span>
          <span class="stat-lbl">Pending</span>
        </div>
      </div>
    </div>

    <!-- Tab navigation -->
    <div class="tabs">
      <button class="tab" class:active={activeTab === "categories"} onclick={() => activeTab = "categories"}>
        My Categories
        {#if registeredCategories.length > 0}<span class="tab-count">{registeredCategories.length}</span>{/if}
      </button>
      <button class="tab" class:active={activeTab === "pending"} onclick={() => activeTab = "pending"}>
        Pending
        {#if pendingBounties.length > 0}<span class="tab-count urgent">{pendingBounties.length}</span>{/if}
      </button>
      <button class="tab" class:active={activeTab === "howto"} onclick={() => activeTab = "howto"}>How It Works</button>
    </div>

    <!-- Tab: Categories -->
    {#if activeTab === "categories"}
      <div class="tab-content">
        {#if registeredCategories.length === 0}
          <div class="onboard">
            <div class="onboard-visual">
              <div class="onboard-step">
                <div class="step-num">1</div>
                <div class="step-icon"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M16 21v-2a4 4 0 00-4-4H5a4 4 0 00-4 4v2"/><circle cx="8.5" cy="7" r="4"/><path d="M20 8v6M23 11h-6"/></svg></div>
                <span>Register in categories</span>
              </div>
              <div class="step-arrow"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5 12h14M12 5l7 7-7 7"/></svg></div>
              <div class="onboard-step">
                <div class="step-num">2</div>
                <div class="step-icon"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15"/></svg></div>
                <span>Get randomly selected</span>
              </div>
              <div class="step-arrow"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M5 12h14M12 5l7 7-7 7"/></svg></div>
              <div class="onboard-step">
                <div class="step-num">3</div>
                <div class="step-icon"><svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M12 1v22M17 5H9.5a3.5 3.5 0 000 7h5a3.5 3.5 0 010 7H6"/></svg></div>
                <span>Evaluate & earn</span>
              </div>
            </div>
            <p class="onboard-text">Choose categories you're qualified to evaluate. When disputes arise, you may be randomly selected to score submissions and earn rewards.</p>
          </div>
        {:else}
          <div class="cat-grid">
            {#each registeredCategories as cat}
              {@const rep = getRep(cat)}
              {@const tier = repTier(rep)}
              {@const catInfo = defaultCategories.find(c => c.name === cat)}
              <div class="cat-card">
                <div class="cat-top">
                  <div class="cat-icon-wrap" style="--cat-c: {tier.color}">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                      <path d="{catInfo?.icon || 'M4 6h16M4 12h16M4 18h7'}"/>
                    </svg>
                  </div>
                  <div class="cat-info">
                    <span class="cat-name">{cat}</span>
                    <span class="cat-tier" style="color: {tier.color}">{tier.name}</span>
                  </div>
                  <button
                    class="cat-leave"
                    onclick={() => unregister(cat)}
                    disabled={unregisteringCat === cat}
                    title="Leave category"
                  >
                    {#if unregisteringCat === cat}
                      <span class="spinner-sm"></span>
                    {:else}
                      Leave
                    {/if}
                  </button>
                </div>
                <div class="cat-meter">
                  <div class="meter-track">
                    <div class="meter-fill" style="width: {Math.min(rep / 3 * 100, 100)}%; background: {tier.color}"></div>
                    <div class="meter-markers">
                      <span></span><span></span><span></span>
                    </div>
                  </div>
                  <div class="meter-labels">
                    <span>0</span>
                    <span class="meter-current" style="color: {tier.color}">{rep.toFixed(2)}</span>
                    <span>3.0</span>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {/if}

        <!-- Register -->
        <div class="register-section">
          <h3 class="reg-title">Join a category</h3>

          <!-- Grouped categories -->
          <div class="cat-groups">
            {#each CATEGORIES as group}
              {@const groupIcon = categoryIcons[group.value] || defaultIcon}
              {@const unregisteredSubs = group.subs.filter(s => !registeredCategories.includes(s.value))}
              {@const registeredCount = group.subs.filter(s => registeredCategories.includes(s.value)).length}
              <div class="cat-group" class:expanded={expandedGroup === group.value}>
                <button class="cat-group-header" onclick={() => expandedGroup = expandedGroup === group.value ? null : group.value}>
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="{groupIcon}"/></svg>
                  <span class="cat-group-name">{group.label}</span>
                  {#if registeredCount > 0}
                    <span class="cat-group-badge">{registeredCount}/{group.subs.length}</span>
                  {/if}
                  <svg class="cat-group-chevron" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M6 9l6 6 6-6"/></svg>
                </button>
                {#if expandedGroup === group.value}
                  <div class="cat-subs">
                    {#each group.subs as sub}
                      {@const isReg = registeredCategories.includes(sub.value)}
                      <button
                        class="cat-sub"
                        class:registered={isReg}
                        class:selected={newCategory === sub.value}
                        onclick={() => { if (!isReg) newCategory = sub.value; }}
                        disabled={isReg}
                      >
                        <span class="cat-sub-name">{sub.label}</span>
                        {#if isReg}
                          <span class="cat-sub-check">
                            <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><path d="M20 6L9 17l-5-5"/></svg>
                          </span>
                        {/if}
                      </button>
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          </div>

          <!-- Pool categories (from other users) -->
          {#if poolCategories.length > 0}
            <div class="pool-section">
              <span class="pool-label">Community categories</span>
              <div class="reg-chips">
                {#each poolCategories.filter(([name]) => !registeredCategories.includes(name)).slice(0, 10) as [name, count]}
                  <button class="reg-chip" class:active={newCategory === name} onclick={() => newCategory = name}>
                    {name}
                    <span class="pool-count">{Number(count)}</span>
                  </button>
                {/each}
              </div>
            </div>
          {/if}

          <div class="reg-row">
            <input
              class="reg-input"
              type="text"
              bind:value={newCategory}
              placeholder="Custom category or select above..."
              onkeydown={(e) => e.key === "Enter" && register(newCategory)}
            />
            <button class="reg-btn" onclick={() => register(newCategory)} disabled={!newCategory.trim() || registering}>
              {#if registering}
                <span class="spinner-sm"></span>
              {:else}
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M12 5v14M5 12h14"/></svg>
                Register
              {/if}
            </button>
          </div>
        </div>
      </div>
    {/if}

    <!-- Tab: Pending -->
    {#if activeTab === "pending"}
      <div class="tab-content">
        {#if pendingBounties.length === 0}
          <div class="empty-state">
            <div class="empty-icon-wrap">
              <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>
            </div>
            <h3>No pending evaluations</h3>
            <p>When you're selected to evaluate a bounty, it'll appear here. Make sure you're registered in active categories.</p>
          </div>
        {:else}
          <div class="pending-list">
            {#each pendingBounties as bounty}
              {@const phase = getPhaseKey(bounty)}
              {@const deadline = getDeadline(bounty)}
              {@const urgency = deadlineUrgency(deadline)}
              {@const bond = Number(bounty.amount) * 5 / 100}
              <div class="p-card" class:urgent={urgency === "urgent"} class:warning={urgency === "warning"}>
                <div class="p-urgency-bar" class:urgent={urgency === "urgent"} class:warning={urgency === "warning"}></div>
                <div class="p-body">
                  <div class="p-header">
                    <div class="p-badge" class:acceptance={phase === "EvaluatorAcceptance"} class:bts={phase === "BtsEvaluation"}>
                      {phase === "EvaluatorAcceptance" ? "Accept" : "Evaluate"}
                    </div>
                    <span class="p-id">Bounty #{Number(bounty.id)}</span>
                    <div class="p-timer" class:urgent={urgency === "urgent"} class:warning={urgency === "warning"}>
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/></svg>
                      {timeLeft(deadline)}
                    </div>
                  </div>
                  <p class="p-desc">{bounty.description}</p>
                  <div class="p-footer">
                    <div class="p-meta">
                      <span class="p-cat">{bounty.category}</span>
                      <span class="p-amount">{formatICP(bounty.amount)} ICP</span>
                      {#if phase === "EvaluatorAcceptance"}
                        <span class="p-bond">Bond: {formatICP(bond)} ICP</span>
                      {/if}
                    </div>
                    <div class="p-actions">
                      {#if phase === "EvaluatorAcceptance"}
                        <button class="act-btn primary" onclick={() => acceptEvaluation(bounty.id)} disabled={acceptingId === bounty.id}>
                          {#if acceptingId === bounty.id}
                            <span class="spinner-sm"></span>
                          {:else}
                            Accept & Bond
                          {/if}
                        </button>
                      {:else}
                        <button class="act-btn secondary" onclick={() => onnavigate?.(bounty.id)}>
                          Open Bounty
                          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M5 12h14M12 5l7 7-7 7"/></svg>
                        </button>
                      {/if}
                    </div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    <!-- Tab: How it works -->
    {#if activeTab === "howto"}
      <div class="tab-content">
        <!-- Visual flow -->
        <div class="flow">
          <div class="flow-step">
            <div class="flow-dot" style="--fc: var(--accent)">1</div>
            <div class="flow-text">
              <strong>Challenge Triggered</strong>
              <span>A submitter disputes the creator's proposed scores</span>
            </div>
          </div>
          <div class="flow-line"></div>
          <div class="flow-step">
            <div class="flow-dot" style="--fc: #60a5fa">2</div>
            <div class="flow-text">
              <strong>VRF Selection</strong>
              <span>System randomly selects evaluators from the category pool</span>
            </div>
          </div>
          <div class="flow-line"></div>
          <div class="flow-step">
            <div class="flow-dot" style="--fc: #e8b931">3</div>
            <div class="flow-text">
              <strong>Accept & Bond</strong>
              <span>Selected evaluators accept within 4h and post 5% bond</span>
            </div>
          </div>
          <div class="flow-line"></div>
          <div class="flow-step">
            <div class="flow-dot" style="--fc: #22c55e">4</div>
            <div class="flow-text">
              <strong>Score & Predict</strong>
              <span>Score submissions 0-100, predict how others will score</span>
            </div>
          </div>
          <div class="flow-line"></div>
          <div class="flow-step">
            <div class="flow-dot" style="--fc: #22c55e">5</div>
            <div class="flow-text">
              <strong>BTS Settlement</strong>
              <span>Honest evaluators earn rewards, dishonest lose their bond</span>
            </div>
          </div>
        </div>

        <!-- FAQ -->
        <div class="faq">
          {#each faqItems as item, i}
            <button class="faq-item" class:open={openFaq === i} onclick={() => openFaq = openFaq === i ? null : i}>
              <div class="faq-head">
                <div class="faq-icon">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="{item.icon}"/></svg>
                </div>
                <span class="faq-q">{item.q}</span>
                <svg class="faq-chev" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
              </div>
              {#if openFaq === i}
                <p class="faq-a">{item.a}</p>
              {/if}
            </button>
          {/each}
        </div>
      </div>
    {/if}

  {/if}
</div>

<style>
  .page { max-width: 760px; margin: 0 auto; }

  /* ── Toast ── */
  .toast {
    position: fixed; top: 72px; left: 50%; transform: translateX(-50%);
    padding: 10px 20px; border-radius: 12px; font-size: 0.82rem; font-weight: 500;
    display: flex; align-items: center; gap: 8px;
    z-index: 300; animation: slideDown 0.3s ease;
    box-shadow: 0 8px 30px rgba(0,0,0,0.3);
  }
  .toast.success { background: rgba(34,197,94,0.15); color: #4ade80; border: 1px solid rgba(34,197,94,0.2); }
  .toast.error { background: rgba(239,68,68,0.15); color: #f87171; border: 1px solid rgba(239,68,68,0.2); }
  @keyframes slideDown { from { opacity: 0; transform: translateX(-50%) translateY(-10px); } }

  /* ── Hero ── */
  .hero { margin-bottom: 20px; }
  .back-link {
    display: inline-flex; align-items: center; gap: 6px;
    background: none; color: var(--text-muted); font-size: 0.8rem;
    padding: 0; margin-bottom: 14px; transition: color 0.2s;
  }
  .back-link:hover { color: var(--text); }

  .hero-card {
    position: relative; background: var(--bg-card);
    border: 1px solid rgba(232,185,49,0.12);
    border-radius: var(--radius-xl, 20px); padding: 28px 32px; overflow: hidden;
  }
  .hero-glow {
    position: absolute; top: -40px; right: -40px;
    width: 200px; height: 200px;
    background: radial-gradient(circle, rgba(232,185,49,0.06) 0%, transparent 70%);
    pointer-events: none;
  }
  .hero-inner {
    position: relative; display: flex;
    justify-content: space-between; align-items: center; gap: 24px;
  }
  .hero-left { display: flex; align-items: center; gap: 16px; }
  .hero-badge {
    width: 48px; height: 48px;
    display: flex; align-items: center; justify-content: center;
    background: rgba(232,185,49,0.08);
    border: 1px solid rgba(232,185,49,0.2);
    border-radius: 14px; color: var(--accent); flex-shrink: 0;
  }
  .hero-inner h1 { font-size: 1.25rem; font-weight: 700; letter-spacing: -0.03em; margin-bottom: 2px; }
  .hero-sub { color: var(--text-muted); font-size: 0.82rem; }

  .hero-rank { display: flex; align-items: center; gap: 12px; }
  .rank-ring {
    width: 56px; height: 56px; border-radius: 50%;
    border: 3px solid var(--ring-color);
    display: flex; align-items: center; justify-content: center;
    background: color-mix(in srgb, var(--ring-color) 8%, transparent);
    flex-shrink: 0;
  }
  .rank-val { font-size: 1.1rem; font-weight: 700; }
  .rank-info { display: flex; flex-direction: column; gap: 1px; }
  .rank-tier { font-size: 0.82rem; font-weight: 700; }
  .rank-label { font-size: 0.68rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.05em; }
  .rank-pos { font-size: 0.72rem; color: var(--text-dim); }

  /* ── Skeleton ── */
  .skeleton-grid { display: grid; grid-template-columns: repeat(3,1fr); gap: 12px; margin-bottom: 24px; }
  .skeleton-card { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius-lg); padding: 20px; }
  .skeleton-line {
    background: linear-gradient(90deg, rgba(232,185,49,0.03) 25%, rgba(232,185,49,0.06) 50%, rgba(232,185,49,0.03) 75%);
    background-size: 200% 100%; animation: shimmer 1.5s infinite; border-radius: 6px;
  }
  .skeleton-line.lg { height: 28px; width: 60%; margin-bottom: 8px; }
  .skeleton-line.sm { height: 14px; width: 40%; }
  @keyframes shimmer { 0% { background-position: 200% 0; } 100% { background-position: -200% 0; } }

  /* ── Stats strip ── */
  .stats {
    display: flex; align-items: center;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); padding: 16px 0; margin-bottom: 20px;
  }
  .stat { flex: 1; display: flex; align-items: center; gap: 12px; padding: 0 20px; }
  .stat-icon {
    width: 36px; height: 36px;
    display: flex; align-items: center; justify-content: center;
    border-radius: 10px; flex-shrink: 0;
  }
  .eval-icon { background: rgba(232,185,49,0.08); color: var(--accent); }
  .earn-icon { background: rgba(34,197,94,0.08); color: #22c55e; }
  .cat-icon { background: rgba(96,165,250,0.08); color: #60a5fa; }
  .pending-icon { background: rgba(232,185,49,0.06); color: var(--accent); }

  .stat-body { display: flex; flex-direction: column; }
  .stat-num { font-size: 1.15rem; font-weight: 700; letter-spacing: -0.02em; }
  .stat-num small { font-size: 0.65rem; font-weight: 500; color: var(--text-muted); }
  .stat-lbl { font-size: 0.68rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .stat-divider { width: 1px; height: 32px; background: var(--border); flex-shrink: 0; }

  /* ── Tabs ── */
  .tabs {
    display: flex; gap: 2px;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 12px; padding: 4px; margin-bottom: 20px;
  }
  .tab {
    flex: 1; padding: 10px 16px; background: none; color: var(--text-muted);
    font-size: 0.82rem; font-weight: 500; border-radius: 9px;
    transition: all 0.15s;
    display: flex; align-items: center; justify-content: center; gap: 6px;
  }
  .tab:hover { color: var(--text-dim); }
  .tab.active { background: rgba(232,185,49,0.08); color: var(--accent); font-weight: 600; }

  .tab-count {
    font-size: 0.65rem; font-weight: 700;
    background: rgba(232,185,49,0.1); color: var(--accent);
    padding: 1px 7px; border-radius: 8px; min-width: 18px; text-align: center;
  }
  .tab-count.urgent { background: rgba(239,68,68,0.15); color: #f87171; }
  .tab-content { min-height: 200px; }

  /* ── Onboarding ── */
  .onboard {
    background: var(--bg-card); border: 1px dashed rgba(232,185,49,0.15);
    border-radius: var(--radius-lg); padding: 32px 24px; margin-bottom: 20px;
  }
  .onboard-visual {
    display: flex; align-items: center; justify-content: center;
    gap: 12px; margin-bottom: 20px;
  }
  .onboard-step {
    display: flex; flex-direction: column; align-items: center; gap: 8px;
    text-align: center; font-size: 0.78rem; color: var(--text-dim); max-width: 130px;
  }
  .step-num {
    position: absolute; top: -4px; right: -4px;
    width: 16px; height: 16px;
    background: var(--accent); color: #000;
    font-size: 0.6rem; font-weight: 700; border-radius: 50%;
    display: flex; align-items: center; justify-content: center;
  }
  .step-icon {
    position: relative; width: 44px; height: 44px;
    display: flex; align-items: center; justify-content: center;
    background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.12);
    border-radius: 12px; color: var(--accent);
  }
  .step-arrow { color: var(--text-muted); opacity: 0.3; }
  .onboard-text {
    text-align: center; font-size: 0.82rem;
    color: var(--text-muted); line-height: 1.6; max-width: 480px; margin: 0 auto;
  }

  /* ── Category grid ── */
  .cat-grid {
    display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 10px; margin-bottom: 20px;
  }
  .cat-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); padding: 16px; transition: all 0.15s;
  }
  .cat-card:hover { border-color: rgba(232,185,49,0.12); }
  .cat-top { display: flex; align-items: center; gap: 10px; margin-bottom: 14px; }
  .cat-icon-wrap {
    width: 32px; height: 32px;
    display: flex; align-items: center; justify-content: center;
    background: color-mix(in srgb, var(--cat-c) 10%, transparent);
    border-radius: 8px; color: var(--cat-c); flex-shrink: 0;
  }
  .cat-info { flex: 1; display: flex; flex-direction: column; }
  .cat-name { font-size: 0.88rem; font-weight: 600; text-transform: capitalize; }
  .cat-tier { font-size: 0.68rem; font-weight: 600; }
  .cat-leave {
    background: none; color: var(--text-muted);
    font-size: 0.72rem; padding: 4px 10px;
    border-radius: 6px; transition: all 0.15s; opacity: 0;
  }
  .cat-card:hover .cat-leave { opacity: 1; }
  .cat-leave:hover { color: var(--red); background: rgba(239,68,68,0.08); }

  .cat-meter { display: flex; flex-direction: column; gap: 5px; }
  .meter-track {
    position: relative; height: 6px;
    background: rgba(255,255,255,0.04); border-radius: 3px; overflow: hidden;
  }
  .meter-fill { height: 100%; border-radius: 3px; transition: width 0.5s ease; }
  .meter-markers {
    position: absolute; inset: 0;
    display: flex; justify-content: space-between; padding: 0 33% 0 33%;
  }
  .meter-markers span { width: 1px; height: 100%; background: rgba(255,255,255,0.06); }
  .meter-labels { display: flex; justify-content: space-between; font-size: 0.62rem; color: var(--text-muted); }
  .meter-current { font-weight: 700; font-size: 0.7rem; }

  /* ── Register section ── */
  .register-section {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); padding: 20px;
  }
  .reg-title { font-size: 0.88rem; font-weight: 600; margin-bottom: 12px; }
  /* ── Category groups ── */
  .cat-groups { display: flex; flex-direction: column; gap: 4px; margin-bottom: 14px; }
  .cat-group {
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: 10px; overflow: hidden; transition: border-color 0.15s;
  }
  .cat-group.expanded { border-color: rgba(232,185,49,0.15); }
  .cat-group-header {
    display: flex; align-items: center; gap: 10px; width: 100%;
    padding: 12px 14px; background: none; text-align: left;
    color: var(--text-dim); font-size: 0.85rem; font-weight: 600;
    transition: all 0.15s;
  }
  .cat-group-header:hover { background: rgba(255,255,255,0.02); }
  .cat-group-name { flex: 1; }
  .cat-group-badge {
    font-size: 0.65rem; font-weight: 700; padding: 2px 8px;
    background: rgba(232,185,49,0.1); color: var(--accent);
    border-radius: 6px;
  }
  .cat-group-chevron { color: var(--text-muted); transition: transform 0.2s; flex-shrink: 0; }
  .cat-group.expanded .cat-group-chevron { transform: rotate(180deg); }

  .cat-subs {
    display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 4px; padding: 4px 10px 10px;
  }
  .cat-sub {
    display: flex; align-items: center; justify-content: space-between;
    padding: 9px 12px; border-radius: 8px;
    background: rgba(255,255,255,0.02); border: 1px solid transparent;
    color: var(--text-dim); font-size: 0.82rem; transition: all 0.12s;
  }
  .cat-sub:hover:not(:disabled) { background: rgba(232,185,49,0.04); border-color: rgba(232,185,49,0.1); }
  .cat-sub.selected { border-color: var(--accent); background: rgba(232,185,49,0.06); color: var(--accent); font-weight: 600; }
  .cat-sub.registered { opacity: 0.5; cursor: default; }
  .cat-sub-check { color: var(--green); }

  .pool-section { margin-bottom: 12px; }
  .pool-label { font-size: 0.7rem; font-weight: 600; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.05em; display: block; margin-bottom: 8px; }
  .pool-count { font-size: 0.65rem; color: var(--text-muted); margin-left: 4px; }

  .reg-chips { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 12px; }
  .reg-chip {
    display: flex; align-items: center; gap: 6px;
    background: rgba(232,185,49,0.03); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 999px; padding: 7px 14px;
    color: var(--text-dim); font-size: 0.8rem; font-weight: 500;
    transition: all 0.15s; text-transform: capitalize;
  }
  .reg-chip:hover { color: #ccc; border-color: rgba(255,255,255,0.15); }
  .reg-chip.active {
    background: rgba(232,185,49,0.1); border-color: var(--accent);
    color: var(--accent); font-weight: 600;
  }
  .reg-row { display: flex; gap: 8px; }
  .reg-input {
    flex: 1; background: rgba(255,255,255,0.03);
    border: 1px solid var(--border); border-radius: 10px;
    padding: 10px 14px; color: var(--text);
    font-size: 0.85rem; transition: all 0.15s;
  }
  .reg-input:focus { border-color: var(--accent); box-shadow: 0 0 0 3px rgba(232,185,49,0.06); }
  .reg-input::placeholder { color: var(--text-muted); }
  .reg-btn {
    display: flex; align-items: center; gap: 6px;
    background: var(--accent); color: #000;
    padding: 10px 20px; border-radius: 10px;
    font-size: 0.85rem; font-weight: 600;
    transition: all 0.15s; white-space: nowrap;
  }
  .reg-btn:hover:not(:disabled) { opacity: 0.85; transform: translateY(-1px); }
  .reg-btn:disabled { opacity: 0.4; cursor: not-allowed; }

  /* ── Empty state ── */
  .empty-state {
    text-align: center; padding: 3rem 1.5rem;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg);
  }
  .empty-icon-wrap {
    display: inline-flex; align-items: center; justify-content: center;
    width: 56px; height: 56px; border-radius: 16px;
    background: rgba(232,185,49,0.04); color: var(--text-muted); margin-bottom: 14px;
  }
  .empty-state h3 { font-size: 0.95rem; font-weight: 600; margin-bottom: 6px; }
  .empty-state p { font-size: 0.82rem; color: var(--text-muted); max-width: 360px; margin: 0 auto; line-height: 1.5; }

  /* ── Pending cards ── */
  .pending-list { display: flex; flex-direction: column; gap: 10px; }
  .p-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); overflow: hidden; transition: all 0.15s;
  }
  .p-card:hover { border-color: rgba(232,185,49,0.12); }
  .p-card.urgent { border-color: rgba(239,68,68,0.2); }
  .p-card.warning { border-color: rgba(232,185,49,0.2); }

  .p-urgency-bar { height: 3px; background: transparent; }
  .p-urgency-bar.urgent { background: linear-gradient(90deg, #ef4444, #f87171); }
  .p-urgency-bar.warning { background: linear-gradient(90deg, #e8b931, #f0c840); }
  .p-body { padding: 16px 18px; }
  .p-header { display: flex; align-items: center; gap: 8px; margin-bottom: 8px; }
  .p-badge {
    font-size: 0.65rem; font-weight: 700; text-transform: uppercase;
    letter-spacing: 0.5px; padding: 3px 10px; border-radius: 8px;
  }
  .p-badge.acceptance { background: rgba(232,185,49,0.1); color: var(--accent); }
  .p-badge.bts { background: rgba(239,68,68,0.1); color: #f87171; }
  .p-id { font-size: 0.78rem; color: var(--text-dim); font-weight: 500; }
  .p-timer {
    margin-left: auto; display: flex; align-items: center; gap: 4px;
    font-size: 0.75rem; font-weight: 600; color: var(--text-dim);
  }
  .p-timer.urgent { color: #f87171; }
  .p-timer.warning { color: #f0c840; }
  .p-desc {
    font-size: 0.84rem; color: var(--text-dim); line-height: 1.5; margin-bottom: 12px;
    display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden;
  }
  .p-footer { display: flex; justify-content: space-between; align-items: center; }
  .p-meta { display: flex; align-items: center; gap: 10px; }
  .p-cat {
    font-size: 0.72rem; color: var(--text-muted);
    background: rgba(232,185,49,0.04); padding: 3px 10px;
    border-radius: 8px; text-transform: capitalize;
  }
  .p-amount { font-size: 0.8rem; font-weight: 600; color: var(--accent); }
  .p-bond { font-size: 0.72rem; color: var(--text-muted); }
  .p-actions { display: flex; gap: 8px; }

  .act-btn {
    display: flex; align-items: center; gap: 6px;
    padding: 8px 16px; border-radius: var(--radius);
    font-size: 0.8rem; font-weight: 600; transition: all 0.15s;
  }
  .act-btn.primary {
    background: var(--accent); color: #000;
  }
  .act-btn.primary:hover:not(:disabled) { opacity: 0.85; transform: translateY(-1px); }
  .act-btn.primary:disabled { opacity: 0.5; cursor: not-allowed; }
  .act-btn.secondary {
    background: rgba(232,185,49,0.04); border: 1px solid var(--border); color: var(--text-dim);
  }
  .act-btn.secondary:hover { background: rgba(255,255,255,0.07); color: var(--text); }

  /* ── Flow diagram ── */
  .flow {
    display: flex; flex-direction: column; gap: 0;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius-lg); padding: 24px; margin-bottom: 16px;
  }
  .flow-step { display: flex; align-items: center; gap: 14px; padding: 6px 0; }
  .flow-dot {
    width: 32px; height: 32px; border-radius: 50%;
    background: color-mix(in srgb, var(--fc) 12%, transparent);
    border: 2px solid var(--fc); color: var(--fc);
    font-size: 0.75rem; font-weight: 700;
    display: flex; align-items: center; justify-content: center; flex-shrink: 0;
  }
  .flow-text { display: flex; flex-direction: column; gap: 1px; }
  .flow-text strong { font-size: 0.85rem; }
  .flow-text span { font-size: 0.78rem; color: var(--text-muted); }
  .flow-line { width: 2px; height: 16px; background: var(--border); margin-left: 15px; }

  /* ── FAQ ── */
  .faq { display: flex; flex-direction: column; gap: 4px; }
  .faq-item {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 14px 16px;
    text-align: left; width: 100%; transition: all 0.15s;
  }
  .faq-item:hover { border-color: rgba(232,185,49,0.08); }
  .faq-head { display: flex; align-items: center; gap: 10px; }
  .faq-icon {
    width: 28px; height: 28px;
    display: flex; align-items: center; justify-content: center;
    background: rgba(232,185,49,0.06); border-radius: 7px;
    color: var(--accent); flex-shrink: 0;
  }
  .faq-q { flex: 1; font-size: 0.86rem; font-weight: 500; }
  .faq-chev { color: var(--text-muted); transition: transform 0.2s; flex-shrink: 0; }
  .faq-item.open .faq-chev { transform: rotate(180deg); }
  .faq-a { margin: 12px 0 0 38px; font-size: 0.82rem; color: var(--text-dim); line-height: 1.65; }

  /* ── Spinner ── */
  .spinner-sm {
    width: 14px; height: 14px;
    border: 2px solid rgba(0,0,0,0.2); border-top-color: #000;
    border-radius: 50%; animation: spin 0.6s linear infinite;
    display: inline-block;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
