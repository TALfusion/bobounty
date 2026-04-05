<script>
  import { icpPrice, e8sToUsd } from '$lib/utils.js';
  import { onDestroy } from 'svelte';
  let { backend, onback, onviewprofile } = $props();

  let price = $state(null);
  const unsubPrice = icpPrice.subscribe(v => price = v);
  onDestroy(() => unsubPrice());

  let stats = $state(null);
  let evaluators = $state([]);
  let bounties = $state([]);
  let suggestions = $state([]);
  let platformFees = $state([]);
  let loading = $state(true);
  let error = $state(null);
  let activeTab = $state("overview"); // "overview" | "bounties" | "evaluators" | "suggestions" | "analytics" | "fees"

  // Fee calculator
  let calcVolume = $state(5000);
  let calcBounties = $state(100);
  let calcChallengeRate = $state(10);
  let feePct = 8;
  let evalPct = 5;
  let calcMonthlyFee = $derived(calcVolume * feePct / 100);
  let calcYearlyFee = $derived(calcMonthlyFee * 12);
  let calcMonthlyEval = $derived(calcVolume * (calcChallengeRate / 100) * evalPct / 100);
  let calcMonthlyNet = $derived(calcMonthlyFee - calcMonthlyEval);
  let calcYearlyNet = $derived(calcMonthlyNet * 12);

  let withdrawing = $state(false);
  async function withdrawFees(token) {
    withdrawing = true;
    try {
      await backend.withdraw_platform_fees(token);
      await loadFees();
    } catch (e) { console.error(e); }
    withdrawing = false;
  }

  async function loadFees() {
    try { platformFees = await backend.get_platform_fees(); } catch {}
  }
  let bountySearch = $state("");
  let evaluatorSearch = $state("");
  let expandedBounty = $state(null);

  async function loadData() {
    loading = true;
    error = null;
    try {
      const [s, e, b, sg, fees] = await Promise.all([
        backend.get_admin_stats(),
        backend.list_evaluators(),
        backend.list_bounty_summaries(),
        backend.list_suggestions(),
        backend.get_platform_fees().catch(() => []),
      ]);
      stats = s;
      evaluators = e;
      bounties = b;
      suggestions = sg;
      platformFees = fees;
    } catch (err) {
      console.error("Admin data load failed:", err);
      error = err.message || "Failed to load admin data";
    }
    loading = false;
  }

  let resolvingId = $state(null);

  async function resolveSuggestion(id, approve) {
    resolvingId = id;
    try {
      await backend.resolve_suggestion(BigInt(id), approve);
      await loadData();
    } catch (e) { console.error(e); }
    resolvingId = null;
  }

  $effect(() => { loadData(); });

  function formatICP(e8s) {
    return (Number(e8s) / 1e8).toFixed(2);
  }

  function shortPrincipal(p) {
    const s = p.toText ? p.toText() : p.toString();
    return s.slice(0, 5) + "..." + s.slice(-3);
  }

  function formatDate(ns) {
    if (!ns || ns === 0n) return "—";
    return new Date(Number(ns) / 1e6).toLocaleDateString(undefined, {
      day: "2-digit", month: "2-digit", year: "numeric",
      hour: "2-digit", minute: "2-digit",
    });
  }

  function getPhaseLabel(phase) {
    if (phase.Commit !== undefined) return "Commit";
    if (phase.Reveal !== undefined) return "Reveal";
    if (phase.ChallengeWindow !== undefined) return "Challenge";
    if (phase.BtsEvaluation !== undefined) return "BTS";
    if (phase.Settled !== undefined) return "Settled";
    if (phase.Cancelled !== undefined) return "Cancelled";
    if (phase.ProposedEvaluation !== undefined) return "Proposed";
    return "Unknown";
  }

  function getPhaseColor(phase) {
    if (phase.Commit !== undefined) return "var(--cyan)";
    if (phase.Reveal !== undefined) return "var(--orange)";
    if (phase.ChallengeWindow !== undefined) return "var(--yellow)";
    if (phase.BtsEvaluation !== undefined) return "var(--red)";
    if (phase.Settled !== undefined) return "var(--green)";
    if (phase.Cancelled !== undefined) return "var(--text-muted)";
    return "var(--text-dim)";
  }

  function getTypeLabel(bt) {
    if (bt?.BestOfPool !== undefined) return "Best of Pool";
    if (bt?.FirstAccepted !== undefined) return "First Accepted";
    if (bt?.Continuous !== undefined) return "Continuous";
    return "";
  }

  function getStatVal(vec, key) {
    const entry = vec?.find(([k]) => k === key);
    return entry ? Number(entry[1]) : 0;
  }

  function avgReputation(rep) {
    if (!rep || rep.length === 0) return 0;
    const sum = rep.reduce((a, [, v]) => a + v, 0);
    return sum / rep.length;
  }

  // ── Earnings Chart ──
  let chartRange = $state("all"); // "24h" | "6m" | "all"

  const HOUR = 3_600_000;
  const DAY = 86_400_000;

  function getChartData(range) {
    if (!bounties || bounties.length === 0) return { points: [], labels: [], maxVal: 0 };

    const now = Date.now();
    let cutoff = 0;
    let bucketMs, labelFn, bucketCount;

    if (range === "24h") {
      cutoff = now - 24 * HOUR;
      bucketCount = 24;
      bucketMs = HOUR;
      labelFn = (d) => `${d.getHours()}:00`;
    } else if (range === "6m") {
      cutoff = now - 180 * DAY;
      bucketCount = 26; // ~weekly buckets
      bucketMs = 7 * DAY;
      labelFn = (d) => `${d.getDate()}.${(d.getMonth() + 1).toString().padStart(2, "0")}`;
    } else {
      // all time — monthly buckets
      const oldest = bounties.reduce((min, b) => {
        const t = Number(b.created_at) / 1e6;
        return t > 0 && t < min ? t : min;
      }, now);
      cutoff = oldest;
      const span = now - cutoff;
      bucketCount = Math.max(Math.ceil(span / (30 * DAY)), 2);
      bucketMs = span / bucketCount;
      labelFn = (d) => `${(d.getMonth() + 1).toString().padStart(2, "0")}.${d.getFullYear().toString().slice(2)}`;
    }

    // Build buckets
    const buckets = new Array(bucketCount).fill(0);
    const bucketStarts = [];
    for (let i = 0; i < bucketCount; i++) {
      bucketStarts.push(cutoff + i * bucketMs);
    }

    // Fill buckets with settled bounty payouts
    for (const b of bounties) {
      const ts = Number(b.created_at) / 1e6;
      if (ts < cutoff) continue;
      const paid = Number(b.total_paid) / 1e8;
      if (paid <= 0) continue;
      const idx = Math.min(Math.floor((ts - cutoff) / bucketMs), bucketCount - 1);
      buckets[idx] += paid;
    }

    // Cumulative
    const cumulative = [];
    let running = 0;
    for (let i = 0; i < bucketCount; i++) {
      running += buckets[i];
      cumulative.push(running);
    }

    const maxVal = Math.max(...cumulative, 0.01);
    const labels = bucketStarts.map(t => labelFn(new Date(t)));

    // Generate SVG points (0-based coords, will be scaled in template)
    const points = cumulative.map((v, i) => ({
      x: i / (bucketCount - 1 || 1),
      y: 1 - v / maxVal,
      val: v,
    }));

    return { points, labels, maxVal, buckets: cumulative };
  }

  let chartData = $derived(getChartData(chartRange));

  let filteredBounties = $derived(
    bounties.filter(b => {
      if (!bountySearch) return true;
      const q = bountySearch.toLowerCase();
      return b.description.toLowerCase().includes(q)
        || b.category.toLowerCase().includes(q)
        || b.creator_nickname.toLowerCase().includes(q);
    })
  );

  let filteredEvaluators = $derived(
    evaluators.filter(e => {
      if (!evaluatorSearch) return true;
      const q = evaluatorSearch.toLowerCase();
      const pid = e.principal.toText ? e.principal.toText() : e.principal.toString();
      return e.nickname.toLowerCase().includes(q) || pid.toLowerCase().includes(q);
    })
  );

  let sortedEvaluators = $derived(
    [...filteredEvaluators].sort((a, b) => avgReputation(b.reputation_by_category) - avgReputation(a.reputation_by_category))
  );

  // ── Analytics ──
  let analytics = $derived.by(() => {
    if (!bounties.length) return null;
    const now = Date.now();
    const DAY_MS = 86_400_000;

    // Time buckets
    const last24h = bounties.filter(b => (now - Number(b.created_at) / 1e6) < DAY_MS);
    const last7d = bounties.filter(b => (now - Number(b.created_at) / 1e6) < 7 * DAY_MS);
    const last30d = bounties.filter(b => (now - Number(b.created_at) / 1e6) < 30 * DAY_MS);

    // Settled vs active
    const settled = bounties.filter(b => getPhaseLabel(b.phase) === "Settled");
    const cancelled = bounties.filter(b => getPhaseLabel(b.phase) === "Cancelled");
    const active = bounties.filter(b => !["Settled", "Cancelled"].includes(getPhaseLabel(b.phase)));

    // Average bounty size
    const avgSize = bounties.reduce((s, b) => s + Number(b.amount), 0) / bounties.length / 1e8;

    // Settlement rate
    const completionRate = bounties.length > 0 ? (settled.length / bounties.length * 100) : 0;
    const cancelRate = bounties.length > 0 ? (cancelled.length / bounties.length * 100) : 0;

    // Challenge rate
    const challenged = bounties.filter(b => b.challenger?.length > 0);
    const challengeRate = settled.length > 0 ? (challenged.length / bounties.length * 100) : 0;

    // Avg submissions per bounty
    const totalSubs = bounties.reduce((s, b) => s + Number(b.submission_count || 0), 0);
    const avgSubs = bounties.length > 0 ? totalSubs / bounties.length : 0;

    // Top creators
    const creatorMap = {};
    for (const b of bounties) {
      const key = b.creator_nickname || shortPrincipal(b.creator);
      if (!creatorMap[key]) creatorMap[key] = { count: 0, volume: 0, principal: b.creator };
      creatorMap[key].count++;
      creatorMap[key].volume += Number(b.amount) / 1e8;
    }
    const topCreators = Object.entries(creatorMap)
      .sort((a, b) => b[1].volume - a[1].volume)
      .slice(0, 10)
      .map(([name, data]) => ({ name, ...data }));

    // Top categories
    const catMap = {};
    for (const b of bounties) {
      if (!catMap[b.category]) catMap[b.category] = { count: 0, volume: 0 };
      catMap[b.category].count++;
      catMap[b.category].volume += Number(b.amount) / 1e8;
    }
    const topCategories = Object.entries(catMap)
      .sort((a, b) => b[1].volume - a[1].volume)
      .map(([name, data]) => ({ name, ...data }));

    // Activity heatmap (bounties created per day, last 30 days)
    const heatmap = new Array(30).fill(0);
    for (const b of last30d) {
      const daysAgo = Math.floor((now - Number(b.created_at) / 1e6) / DAY_MS);
      if (daysAgo >= 0 && daysAgo < 30) heatmap[29 - daysAgo]++;
    }
    const heatmapMax = Math.max(...heatmap, 1);

    // Avg time to settle (settled bounties only)
    let avgSettleTime = null;
    const settledWithTime = settled.filter(b => Number(b.created_at) > 0);
    if (settledWithTime.length > 0) {
      const totalMs = settledWithTime.reduce((s, b) => {
        // Approximate: deadline is close to settle time for most bounties
        const created = Number(b.created_at) / 1e6;
        const deadline = Number(b.deadline) / 1e6;
        return s + (deadline > created ? deadline - created : DAY_MS);
      }, 0);
      avgSettleTime = totalMs / settledWithTime.length;
    }

    return {
      last24h: last24h.length, last7d: last7d.length, last30d: last30d.length,
      settled: settled.length, cancelled: cancelled.length, active: active.length,
      avgSize, completionRate, cancelRate, challengeRate, avgSubs,
      topCreators, topCategories, heatmap, heatmapMax, avgSettleTime,
    };
  });

  function formatDuration(ms) {
    if (!ms) return "—";
    const hours = ms / 3_600_000;
    if (hours < 24) return `${hours.toFixed(1)}h`;
    return `${(hours / 24).toFixed(1)}d`;
  }
</script>

<div class="admin">
  <div class="admin-header">
    <div>
      <h1>Admin Panel</h1>
      <p class="subtitle">Platform overview & analytics</p>
    </div>
    <button class="btn-ghost" onclick={() => loadData()}>Refresh</button>
  </div>

  {#if loading}
    <div class="loading-state">Loading admin data...</div>
  {:else if error}
    <div class="loading-state" style="color: var(--red);">
      {error}
      <br/><br/>
      <button class="btn-ghost" onclick={() => loadData()}>Retry</button>
    </div>
  {:else if stats}
    <!-- Stats Cards -->
    <div class="stats-grid">
      <div class="stat-card accent">
        <span class="stat-value">{stats.total_bounties.toString()}</span>
        <span class="stat-label">Bounties</span>
      </div>
      <div class="stat-card">
        <span class="stat-value">{formatICP(stats.total_volume)}</span>
        <span class="stat-label">Volume (ICP)</span>
      </div>
      <div class="stat-card green">
        <span class="stat-value">{formatICP(stats.total_earned)}</span>
        <span class="stat-label">Paid Out (ICP)</span>
      </div>
      <div class="stat-card">
        <span class="stat-value">{stats.total_evaluators.toString()}</span>
        <span class="stat-label">Evaluators</span>
      </div>
      <div class="stat-card">
        <span class="stat-value">{stats.total_submissions.toString()}</span>
        <span class="stat-label">Submissions</span>
      </div>
      <div class="stat-card red">
        <span class="stat-value">{stats.total_challenges.toString()}</span>
        <span class="stat-label">Challenges</span>
      </div>
    </div>

    <!-- Phase & Type Breakdown -->
    <div class="breakdown-row">
      <div class="breakdown-card">
        <h3>By Phase</h3>
        <div class="breakdown-items">
          {#each stats.bounties_by_phase as [phase, count]}
            <div class="breakdown-item">
              <span class="breakdown-dot" style="background: {
                phase === 'Commit' ? 'var(--cyan)' :
                phase === 'Reveal' ? 'var(--orange)' :
                phase === 'ChallengeWindow' ? 'var(--yellow)' :
                phase === 'BtsEvaluation' ? 'var(--red)' :
                phase === 'Settled' ? 'var(--green)' : 'var(--text-muted)'
              }"></span>
              <span class="breakdown-label">{phase}</span>
              <span class="breakdown-count">{count.toString()}</span>
            </div>
          {/each}
        </div>
      </div>
      <div class="breakdown-card">
        <h3>By Type</h3>
        <div class="breakdown-items">
          {#each stats.bounties_by_type as [type, count]}
            <div class="breakdown-item">
              <span class="breakdown-dot" style="background: var(--accent)"></span>
              <span class="breakdown-label">{type}</span>
              <span class="breakdown-count">{count.toString()}</span>
            </div>
          {/each}
        </div>
      </div>
      <div class="breakdown-card">
        <h3>By Category</h3>
        <div class="breakdown-items">
          {#each stats.categories as [cat, count]}
            <div class="breakdown-item">
              <span class="breakdown-dot" style="background: var(--cyan)"></span>
              <span class="breakdown-label">{cat}</span>
              <span class="breakdown-count">{count.toString()}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>

    <!-- Earnings Chart -->
    <div class="chart-card">
      <div class="chart-header">
        <h3>Earnings</h3>
        <div class="chart-range-btns">
          <button class="range-btn" class:active={chartRange === "24h"} onclick={() => chartRange = "24h"}>24h</button>
          <button class="range-btn" class:active={chartRange === "6m"} onclick={() => chartRange = "6m"}>6 months</button>
          <button class="range-btn" class:active={chartRange === "all"} onclick={() => chartRange = "all"}>All time</button>
        </div>
      </div>
      {#if chartData.points.length >= 2}
        {@const W = 100}
        {@const H = 40}
        {@const padX = 0}
        {@const padY = 2}
        {@const pts = chartData.points.map(p => `${padX + p.x * (W - padX * 2)},${padY + p.y * (H - padY * 2)}`)}
        {@const polyline = pts.join(" ")}
        {@const areaPath = `M${pts[0]} ${pts.slice(1).map(p => `L${p}`).join(" ")} L${padX + (W - padX * 2)},${H} L${padX},${H} Z`}
        <div class="chart-total">
          <span class="chart-total-val">{chartData.points[chartData.points.length - 1].val.toFixed(2)} ICP</span>
          <span class="chart-total-label">cumulative</span>
        </div>
        <div class="chart-wrap">
          <svg viewBox="0 0 {W} {H + 8}" preserveAspectRatio="none" class="chart-svg">
            <!-- Grid lines -->
            {#each [0.25, 0.5, 0.75] as frac}
              <line x1={padX} y1={padY + frac * (H - padY * 2)} x2={W - padX} y2={padY + frac * (H - padY * 2)} stroke="rgba(232,185,49,0.04)" stroke-width="0.2" />
            {/each}
            <!-- Area fill -->
            <path d={areaPath} fill="url(#chartGrad)" opacity="0.4" />
            <!-- Line -->
            <polyline points={polyline} fill="none" stroke="var(--accent)" stroke-width="0.5" stroke-linejoin="round" stroke-linecap="round" />
            <!-- Dots -->
            {#each chartData.points as p, i}
              {@const cx = padX + p.x * (W - padX * 2)}
              {@const cy = padY + p.y * (H - padY * 2)}
              {#if i === chartData.points.length - 1 || chartData.points.length <= 12}
                <circle cx={cx} cy={cy} r="0.6" fill="var(--accent)" />
              {/if}
            {/each}
            <defs>
              <linearGradient id="chartGrad" x1="0" y1="0" x2="0" y2="1">
                <stop offset="0%" stop-color="var(--accent)" stop-opacity="0.6" />
                <stop offset="100%" stop-color="var(--accent)" stop-opacity="0" />
              </linearGradient>
            </defs>
          </svg>
        </div>
        <div class="chart-labels">
          {#each chartData.labels as label, i}
            {#if i === 0 || i === chartData.labels.length - 1 || (chartData.labels.length <= 12) || (i % Math.ceil(chartData.labels.length / 6) === 0)}
              <span class="chart-label" style="left: {chartData.points[i].x * 100}%">{label}</span>
            {/if}
          {/each}
        </div>
      {:else}
        <div class="chart-empty">No earnings data for this period</div>
      {/if}
    </div>

    <!-- Tabs -->
    <div class="tabs">
      <button class="tab" class:active={activeTab === "bounties"} onclick={() => activeTab = "bounties"}>
        Bounties ({bounties.length})
      </button>
      <button class="tab" class:active={activeTab === "evaluators"} onclick={() => activeTab = "evaluators"}>
        Evaluators ({evaluators.length})
      </button>
      <button class="tab" class:active={activeTab === "suggestions"} onclick={() => activeTab = "suggestions"}>
        Suggestions {#if suggestions.filter(s => s.status === "pending").length > 0}<span class="tab-badge">{suggestions.filter(s => s.status === "pending").length}</span>{/if}
      </button>
      <button class="tab" class:active={activeTab === "analytics"} onclick={() => activeTab = "analytics"}>
        Analytics
      </button>
      <button class="tab" class:active={activeTab === "fees"} onclick={() => activeTab = "fees"}>
        Fees {#if platformFees.some(([_, v]) => Number(v) > 0)}<span class="tab-badge">$</span>{/if}
      </button>
    </div>

    <!-- Bounties Table -->
    {#if activeTab === "bounties"}
      <div class="table-controls">
        <input class="search" type="text" placeholder="Search bounties..." bind:value={bountySearch} />
      </div>
      <div class="bounty-cards">
        {#each filteredBounties as b (b.id)}
          <div class="bounty-card" onclick={() => expandedBounty = expandedBounty === b.id ? null : b.id}>
            <div class="bc-top">
              <div class="bc-left">
                <span class="bc-id">#{b.id.toString()}</span>
                <span class="phase-badge" style="--c: {getPhaseColor(b.phase)}">{getPhaseLabel(b.phase)}</span>
                <span class="type-tag">{getTypeLabel(b.bounty_type)}</span>
              </div>
              <span class="bc-amount">{formatICP(b.amount)} ICP</span>
            </div>
            <div class="bc-desc">{b.description.length > 120 ? b.description.slice(0, 120) + "..." : b.description}</div>
            <div class="bc-meta">
              <button class="bc-creator" onclick={(e) => { e.stopPropagation(); onviewprofile?.(b.creator); }}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
                {b.creator_nickname || shortPrincipal(b.creator)}
              </button>
              <span class="bc-cat"><span class="cat-tag">{b.category}</span></span>
              <span class="bc-stat" title="Submissions">
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
                {b.submission_count.toString()}
              </span>
              <span class="bc-stat" title="Evaluators">
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M23 21v-2a4 4 0 0 0-3-3.87"/><path d="M16 3.13a4 4 0 0 1 0 7.75"/></svg>
                {b.evaluator_count.toString()}
              </span>
              {#if Number(b.total_paid) > 0}
                <span class="bc-stat paid" title="Paid out">
                  <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="12" y1="1" x2="12" y2="23"/><path d="M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6"/></svg>
                  {formatICP(b.total_paid)}
                </span>
              {/if}
            </div>
            <div class="bc-footer">
              <span class="bc-date">Created {formatDate(b.created_at)}</span>
              {#if b.deadline && Number(b.deadline) > 0}
                <span class="bc-date">Deadline {formatDate(b.deadline)}</span>
              {/if}
              {#if b.challenger?.[0]}
                <span class="bc-challenged">Challenged</span>
              {/if}
            </div>
            {#if expandedBounty === b.id}
              <div class="bc-expanded">
                <div class="expanded-grid">
                  <div><strong>Creator:</strong> <button class="link-btn" onclick={(e) => { e.stopPropagation(); onviewprofile?.(b.creator); }}>{b.creator_nickname || shortPrincipal(b.creator)}</button></div>
                  <div><strong>Deadline:</strong> {formatDate(b.deadline)}</div>
                  <div><strong>Evaluators:</strong> {b.evaluator_count.toString()}</div>
                  <div><strong>Challenger:</strong> {b.challenger?.[0] ? shortPrincipal(b.challenger[0]) : "None"}</div>
                  <div><strong>Paid out:</strong> {formatICP(b.total_paid)} ICP</div>
                  <div><strong>Submissions:</strong> {b.submission_count.toString()}</div>
                </div>
                <div class="expanded-desc">
                  <strong>Full description:</strong>
                  <p>{b.description}</p>
                </div>
              </div>
            {/if}
          </div>
        {/each}
        {#if filteredBounties.length === 0}
          <div class="table-empty">No bounties found.</div>
        {/if}
      </div>
    {/if}

    <!-- Evaluators Table -->
    {#if activeTab === "evaluators"}
      <div class="table-controls">
        <input class="search" type="text" placeholder="Search evaluators..." bind:value={evaluatorSearch} />
      </div>
      <div class="eval-cards">
        {#each sortedEvaluators as e}
          <div class="eval-card">
            <div class="ec-top">
              <button class="ec-name" onclick={() => onviewprofile?.(e.principal)}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
                {e.nickname || "Anonymous"}
              </button>
              <span class="ec-pid mono">{shortPrincipal(e.principal)}</span>
            </div>
            <div class="ec-stats">
              <div class="ec-stat">
                <span class="ec-stat-val">{e.evaluations_done.toString()}</span>
                <span class="ec-stat-label">Evaluations</span>
              </div>
              <div class="ec-stat">
                <span class="ec-stat-val accent">{formatICP(e.total_earned)}</span>
                <span class="ec-stat-label">Earned (ICP)</span>
              </div>
              <div class="ec-stat">
                <span class="ec-stat-val">{e.reputation_by_category.length}</span>
                <span class="ec-stat-label">Categories</span>
              </div>
              <div class="ec-stat">
                <span class="ec-stat-val">{avgReputation(e.reputation_by_category).toFixed(2)}</span>
                <span class="ec-stat-label">Avg Reputation</span>
              </div>
            </div>
            <div class="ec-rep">
              {#each e.reputation_by_category as [cat, rep]}
                <div class="rep-item">
                  <span class="rep-cat">{cat}</span>
                  <div class="rep-bar-wrap">
                    <div class="rep-bar" style="width: {Math.min(rep / 3 * 100, 100)}%; background: {rep >= 1.5 ? 'var(--green)' : rep >= 0.8 ? 'var(--accent)' : 'var(--red)'}"></div>
                  </div>
                  <span class="rep-val">{rep.toFixed(2)}</span>
                </div>
              {/each}
              {#if e.reputation_by_category.length === 0}
                <span class="no-rep">No reputation data</span>
              {/if}
            </div>
          </div>
        {/each}
        {#if sortedEvaluators.length === 0}
          <div class="table-empty">No evaluators found.</div>
        {/if}
      </div>
    {/if}

    <!-- Suggestions -->
    {#if activeTab === "suggestions"}
      {@const pending = suggestions.filter(s => s.status === "pending")}
      {@const resolved = suggestions.filter(s => s.status !== "pending")}

      {#if pending.length === 0 && resolved.length === 0}
        <div class="table-empty">No category suggestions yet.</div>
      {:else}
        {#if pending.length > 0}
          <h4 class="sg-heading">Pending ({pending.length})</h4>
          <div class="sg-list">
            {#each pending as s}
              <div class="sg-card">
                <div class="sg-main">
                  <div class="sg-top">
                    <span class="sg-type-badge">{s.suggestion_type}</span>
                    <span class="sg-role-badge" class:evaluator={s.role === "evaluator"} class:creator={s.role === "creator"} class:hunter={s.role === "hunter"}>{s.role}</span>
                  </div>
                  <span class="sg-text">{s.text}</span>
                  <span class="sg-meta">{shortPrincipal(s.suggested_by)} &middot; {new Date(Number(s.created_at) / 1e6).toLocaleDateString()}</span>
                </div>
                <div class="sg-actions">
                  <button class="sg-approve" onclick={() => resolveSuggestion(Number(s.id), true)} disabled={resolvingId === Number(s.id)}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M20 6L9 17l-5-5"/></svg>
                    Approve
                  </button>
                  <button class="sg-reject" onclick={() => resolveSuggestion(Number(s.id), false)} disabled={resolvingId === Number(s.id)}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M18 6L6 18M6 6l12 12"/></svg>
                    Reject
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}

        {#if resolved.length > 0}
          <h4 class="sg-heading muted">Resolved ({resolved.length})</h4>
          <div class="sg-list">
            {#each resolved as s}
              <div class="sg-card resolved">
                <div class="sg-main">
                  <div class="sg-top">
                    <span class="sg-type-badge">{s.suggestion_type}</span>
                    <span class="sg-role-badge" class:evaluator={s.role === "evaluator"} class:creator={s.role === "creator"} class:hunter={s.role === "hunter"}>{s.role}</span>
                    <span class="sg-status" class:approved={s.status === "approved"} class:rejected={s.status === "rejected"}>{s.status}</span>
                  </div>
                  <span class="sg-text">{s.text}</span>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    {/if}

    {#if activeTab === "fees"}
      <div class="fee-section">
        <!-- Collected Fees -->
        <div class="fee-collected">
          <h3>Collected Platform Fees</h3>
          <div class="fee-tokens">
            {#each platformFees as [token, amount]}
              <div class="fee-token-card">
                <span class="fee-token-name">{token}</span>
                <span class="fee-token-amount">{(Number(amount) / 1e8).toFixed(4)}</span>
                {#if price && token === "ICP"}
                  <span class="fee-token-usd">${(Number(amount) / 1e8 * price).toFixed(2)}</span>
                {/if}
                <button class="fee-withdraw-btn" onclick={() => withdrawFees(token)} disabled={withdrawing || Number(amount) === 0}>
                  {withdrawing ? '...' : 'Withdraw'}
                </button>
              </div>
            {/each}
            {#if platformFees.length === 0}
              <p class="fee-empty">No fees collected yet</p>
            {/if}
          </div>
        </div>

        <!-- Calculator -->
        <div class="fee-calc">
          <div class="fee-calc-tag">Calculator</div>
          <h3>How much will you <span class="green">earn</span>?</h3>
          <p class="fee-calc-sub">Adjust the sliders to estimate monthly and yearly platform revenue.</p>

          <div class="fee-calc-card">
            <div class="fee-slider-row">
              <label>Monthly bounty volume</label>
              <div class="fee-slider-val">${calcVolume.toLocaleString()}</div>
            </div>
            <input type="range" min="100" max="10000000" step="100" bind:value={calcVolume} class="fee-range" />
            <div class="fee-range-labels"><span>$100</span><span>$10M</span></div>

            <div class="fee-slider-row">
              <label>Bounties per month</label>
              <div class="fee-slider-val">{calcBounties}</div>
            </div>
            <input type="range" min="1" max="10000" step="1" bind:value={calcBounties} class="fee-range" />
            <div class="fee-range-labels"><span>1</span><span>10,000</span></div>

            <div class="fee-slider-row">
              <label>Challenge rate</label>
              <div class="fee-slider-val">{calcChallengeRate}%</div>
            </div>
            <input type="range" min="0" max="50" step="1" bind:value={calcChallengeRate} class="fee-range" />
            <div class="fee-range-labels"><span>0%</span><span>50%</span></div>
          </div>

          <div class="fee-results">
            <div class="fee-result-card">
              <div class="fee-result-header">Platform fee <span class="fee-pct">{feePct}% of payouts</span></div>
              <div class="fee-result-nums">
                <div class="fee-result-num"><span class="fee-big green">${calcMonthlyFee.toLocaleString(undefined, {maximumFractionDigits: 0})}</span><span class="fee-period">per month</span></div>
                <div class="fee-result-num"><span class="fee-big green">${calcYearlyFee.toLocaleString(undefined, {maximumFractionDigits: 0})}</span><span class="fee-period">per year</span></div>
              </div>
            </div>
            <div class="fee-result-card">
              <div class="fee-result-header">Judge rewards <span class="fee-pct">{evalPct}% on challenges</span></div>
              <div class="fee-result-nums">
                <div class="fee-result-num"><span class="fee-big amber">-${calcMonthlyEval.toLocaleString(undefined, {maximumFractionDigits: 0})}</span><span class="fee-period">per month</span></div>
                <div class="fee-result-num"><span class="fee-big amber">-${(calcMonthlyEval * 12).toLocaleString(undefined, {maximumFractionDigits: 0})}</span><span class="fee-period">per year</span></div>
              </div>
            </div>
          </div>

          <div class="fee-net">
            <span class="fee-net-icon">💡</span>
            <span>{calcBounties} bounties × ${(calcVolume / calcBounties).toFixed(0)} avg × {feePct}% fee = <strong class="green">${calcMonthlyNet.toLocaleString(undefined, {maximumFractionDigits: 0})}/mo</strong></span>
          </div>
        </div>
      </div>
    {/if}

    {#if activeTab === "analytics" && analytics}
      <div class="analytics-section">
        <!-- Activity -->
        <div class="an-row">
          <div class="an-card">
            <h4>Activity</h4>
            <div class="an-metrics">
              <div class="an-metric"><span class="an-val">{analytics.last24h}</span><span class="an-label">Last 24h</span></div>
              <div class="an-metric"><span class="an-val">{analytics.last7d}</span><span class="an-label">Last 7d</span></div>
              <div class="an-metric"><span class="an-val">{analytics.last30d}</span><span class="an-label">Last 30d</span></div>
            </div>
          </div>
          <div class="an-card">
            <h4>Health</h4>
            <div class="an-metrics">
              <div class="an-metric"><span class="an-val green">{analytics.completionRate.toFixed(0)}%</span><span class="an-label">Completion</span></div>
              <div class="an-metric"><span class="an-val red">{analytics.cancelRate.toFixed(0)}%</span><span class="an-label">Cancel rate</span></div>
              <div class="an-metric"><span class="an-val">{analytics.challengeRate.toFixed(0)}%</span><span class="an-label">Challenge rate</span></div>
            </div>
          </div>
          <div class="an-card">
            <h4>Averages</h4>
            <div class="an-metrics">
              <div class="an-metric"><span class="an-val">{analytics.avgSize.toFixed(2)}</span><span class="an-label">ICP / bounty</span></div>
              <div class="an-metric"><span class="an-val">{analytics.avgSubs.toFixed(1)}</span><span class="an-label">Subs / bounty</span></div>
              <div class="an-metric"><span class="an-val">{formatDuration(analytics.avgSettleTime)}</span><span class="an-label">Avg settle</span></div>
            </div>
          </div>
        </div>

        <!-- Status breakdown -->
        <div class="an-row">
          <div class="an-card wide">
            <h4>Status</h4>
            <div class="an-bar-row">
              {#if analytics.settled > 0}
                <div class="an-bar-seg" style="flex: {analytics.settled}; background: var(--green);" title="{analytics.settled} settled"></div>
              {/if}
              {#if analytics.active > 0}
                <div class="an-bar-seg" style="flex: {analytics.active}; background: var(--cyan);" title="{analytics.active} active"></div>
              {/if}
              {#if analytics.cancelled > 0}
                <div class="an-bar-seg" style="flex: {analytics.cancelled}; background: var(--text-muted);" title="{analytics.cancelled} cancelled"></div>
              {/if}
            </div>
            <div class="an-bar-legend">
              <span><span class="dot" style="background:var(--green)"></span> Settled {analytics.settled}</span>
              <span><span class="dot" style="background:var(--cyan)"></span> Active {analytics.active}</span>
              <span><span class="dot" style="background:var(--text-muted)"></span> Cancelled {analytics.cancelled}</span>
            </div>
          </div>
        </div>

        <!-- 30-day heatmap -->
        <div class="an-card wide">
          <h4>30-day activity</h4>
          <div class="heatmap">
            {#each analytics.heatmap as val, i}
              <div class="heatmap-cell" style="opacity: {0.15 + (val / analytics.heatmapMax) * 0.85}" title="{val} bounties, {30 - i}d ago"></div>
            {/each}
          </div>
          <div class="heatmap-labels"><span>30d ago</span><span>today</span></div>
        </div>

        <!-- Top creators & categories -->
        <div class="an-row">
          <div class="an-card">
            <h4>Top Creators</h4>
            <div class="an-list">
              {#each analytics.topCreators as c, i}
                <div class="an-list-item">
                  <span class="an-rank">{i + 1}</span>
                  <button class="an-name" onclick={() => onviewprofile?.(c.principal)}>{c.name}</button>
                  <span class="an-detail">{c.count} bounties, {c.volume.toFixed(2)} ICP</span>
                </div>
              {/each}
              {#if analytics.topCreators.length === 0}
                <span class="an-empty">No data</span>
              {/if}
            </div>
          </div>
          <div class="an-card">
            <h4>Top Categories</h4>
            <div class="an-list">
              {#each analytics.topCategories as c, i}
                <div class="an-list-item">
                  <span class="an-rank">{i + 1}</span>
                  <span class="an-name">{c.name}</span>
                  <span class="an-detail">{c.count} bounties, {c.volume.toFixed(2)} ICP</span>
                </div>
              {/each}
              {#if analytics.topCategories.length === 0}
                <span class="an-empty">No data</span>
              {/if}
            </div>
          </div>
        </div>
      </div>
    {/if}
  {/if}
</div>

<style>
  /* Fee calculator */
  .fee-section { display: flex; flex-direction: column; gap: 24px; }
  .fee-collected h3, .fee-calc h3 { font-size: 1.1rem; margin-bottom: 12px; }
  .fee-tokens { display: flex; gap: 12px; flex-wrap: wrap; }
  .fee-token-card { background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.08); border-radius: 12px; padding: 16px 20px; display: flex; align-items: center; gap: 14px; min-width: 220px; }
  .fee-token-name { font-weight: 600; font-size: 0.9rem; color: var(--accent); }
  .fee-token-amount { font-size: 1.2rem; font-weight: 700; }
  .fee-token-usd { font-size: 0.82rem; color: rgba(255,255,255,0.45); }
  .fee-withdraw-btn { margin-left: auto; background: var(--accent); color: #000; border: none; padding: 6px 14px; border-radius: 6px; font-size: 0.78rem; font-weight: 600; cursor: pointer; }
  .fee-withdraw-btn:disabled { opacity: 0.4; cursor: not-allowed; }
  .fee-empty { color: rgba(255,255,255,0.35); font-size: 0.85rem; }
  .fee-calc { background: rgba(255,255,255,0.03); border: 1px solid rgba(255,255,255,0.06); border-radius: 16px; padding: 32px; }
  .fee-calc-tag { display: inline-block; background: rgba(76,175,80,0.15); color: var(--green); font-size: 0.72rem; font-weight: 700; padding: 4px 14px; border-radius: 20px; text-transform: uppercase; letter-spacing: 1.5px; margin-bottom: 12px; }
  .fee-calc-sub { color: rgba(255,255,255,0.45); font-size: 0.85rem; margin-bottom: 24px; }
  .fee-calc-card { background: rgba(0,0,0,0.25); border: 1px solid rgba(255,255,255,0.06); border-radius: 12px; padding: 24px; margin-bottom: 20px; }
  .fee-slider-row { display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px; }
  .fee-slider-row label { font-size: 0.88rem; font-weight: 500; }
  .fee-slider-val { background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.12); border-radius: 6px; padding: 4px 12px; font-size: 0.88rem; font-weight: 600; min-width: 80px; text-align: right; }
  .fee-range { width: 100%; appearance: none; height: 6px; border-radius: 3px; background: rgba(255,255,255,0.08); outline: none; margin-bottom: 4px; }
  .fee-range::-webkit-slider-thumb { appearance: none; width: 18px; height: 18px; border-radius: 50%; background: var(--green); cursor: pointer; border: 2px solid #000; }
  .fee-range-labels { display: flex; justify-content: space-between; font-size: 0.7rem; color: rgba(255,255,255,0.3); margin-bottom: 18px; }
  .fee-results { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-bottom: 16px; }
  .fee-result-card { background: rgba(0,0,0,0.3); border: 1px solid rgba(255,255,255,0.06); border-radius: 12px; padding: 18px; }
  .fee-result-header { font-size: 0.82rem; color: rgba(255,255,255,0.5); margin-bottom: 12px; display: flex; align-items: center; gap: 8px; }
  .fee-pct { background: rgba(255,255,255,0.06); padding: 2px 8px; border-radius: 4px; font-size: 0.7rem; }
  .fee-result-nums { display: flex; gap: 24px; }
  .fee-result-num { display: flex; flex-direction: column; }
  .fee-big { font-size: 1.4rem; font-weight: 700; }
  .fee-big.green { color: var(--green); }
  .fee-big.amber { color: var(--orange); }
  .fee-period { font-size: 0.72rem; color: rgba(255,255,255,0.35); text-transform: uppercase; }
  .fee-net { background: rgba(255,255,255,0.03); border: 1px solid rgba(255,255,255,0.06); border-radius: 10px; padding: 14px 18px; font-size: 0.85rem; color: rgba(255,255,255,0.7); display: flex; align-items: center; gap: 10px; }
  .fee-net-icon { font-size: 1.2rem; }
  .green { color: var(--green); }
  @media (max-width: 600px) {
    .fee-results { grid-template-columns: 1fr; }
    .fee-calc { padding: 20px; }
  }

  .admin {
    width: 100%;
    max-width: 1100px;
    margin: 0 auto;
  }

  .admin-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    margin-bottom: 32px;
  }

  .admin-header h1 {
    font-size: 28px;
    font-weight: 700;
    letter-spacing: -0.5px;
  }

  .subtitle {
    color: var(--text-dim);
    font-size: 14px;
    margin-top: 4px;
  }

  .loading-state {
    text-align: center;
    color: var(--text-dim);
    padding: 80px 20px;
    font-size: 15px;
    background: var(--bg-card);
    border-radius: var(--radius-lg);
    border: 1px solid var(--border);
  }

  /* Stats Grid */
  .stats-grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-bottom: 24px;
  }

  .stat-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stat-card.accent { border-color: rgba(232, 162, 48, 0.3); }
  .stat-card.green { border-color: rgba(52, 199, 89, 0.3); }
  .stat-card.red { border-color: rgba(232, 64, 64, 0.3); }

  .stat-value {
    font-size: 28px;
    font-weight: 700;
    letter-spacing: -0.5px;
    color: var(--text);
  }

  .stat-card.accent .stat-value { color: var(--accent); }
  .stat-card.green .stat-value { color: var(--green); }
  .stat-card.red .stat-value { color: var(--red); }

  .stat-label {
    font-size: 12px;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    font-weight: 500;
  }

  /* Breakdown */
  .breakdown-row {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 12px;
    margin-bottom: 32px;
  }

  .breakdown-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 20px 24px;
  }

  .breakdown-card h3 {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-dim);
    text-transform: uppercase;
    letter-spacing: 0.5px;
    margin-bottom: 14px;
  }

  .breakdown-items {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .breakdown-item {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
  }

  .breakdown-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }

  .breakdown-label {
    color: var(--text);
    flex: 1;
  }

  .breakdown-count {
    color: var(--text-dim);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  /* Earnings Chart */
  .chart-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 24px;
    margin-bottom: 32px;
  }

  .chart-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 16px;
  }

  .chart-header h3 {
    font-size: 15px;
    font-weight: 600;
    color: var(--text);
  }

  .chart-range-btns {
    display: flex;
    gap: 4px;
    background: var(--bg-input);
    border-radius: 8px;
    padding: 3px;
  }

  .range-btn {
    padding: 6px 14px;
    font-size: 12px;
    font-weight: 500;
    color: var(--text-dim);
    background: none;
    border-radius: 6px;
    transition: all 0.15s;
  }
  .range-btn:hover { color: var(--text); }
  .range-btn.active {
    background: var(--accent);
    color: #000;
    font-weight: 600;
  }

  .chart-total {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin-bottom: 12px;
  }

  .chart-total-val {
    font-size: 24px;
    font-weight: 700;
    color: var(--accent);
    letter-spacing: -0.5px;
  }

  .chart-total-label {
    font-size: 12px;
    color: var(--text-muted);
  }

  .chart-wrap {
    width: 100%;
    height: 180px;
  }

  .chart-svg {
    width: 100%;
    height: 100%;
  }

  .chart-labels {
    position: relative;
    height: 20px;
    margin-top: 4px;
  }

  .chart-label {
    position: absolute;
    transform: translateX(-50%);
    font-size: 10px;
    color: var(--text-muted);
    white-space: nowrap;
  }

  .chart-empty {
    text-align: center;
    color: var(--text-muted);
    padding: 50px 20px;
    font-size: 13px;
  }

  /* Tabs */
  .tabs {
    display: flex;
    gap: 4px;
    margin-bottom: 20px;
    border-bottom: 1px solid var(--border);
    padding-bottom: 0;
  }

  .tab {
    padding: 12px 24px;
    font-size: 13px;
    font-weight: 500;
    color: var(--text-dim);
    background: none;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    transition: all 0.15s;
  }

  .tab:hover { color: var(--text); }
  .tab.active {
    color: var(--accent);
    border-bottom-color: var(--accent);
    font-weight: 600;
  }

  /* Table Controls */
  .table-controls {
    margin-bottom: 16px;
  }

  .search {
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 10px 16px;
    color: var(--text);
    font-size: 13px;
    width: 280px;
    transition: all 0.2s;
  }
  .search:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-glow);
  }
  .search::placeholder { color: var(--text-muted); }

  /* Table */
  .table-wrap {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    overflow: hidden;
  }

  .admin-table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }

  .admin-table th {
    text-align: left;
    padding: 12px 16px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--text-muted);
    border-bottom: 1px solid var(--border);
    background: rgba(0, 0, 0, 0.2);
  }

  .admin-table td {
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
    color: var(--text);
    vertical-align: middle;
  }

  .admin-table tbody tr:last-child td {
    border-bottom: none;
  }

  .bounty-row {
    cursor: pointer;
    transition: background 0.15s;
  }
  .bounty-row:hover { background: var(--bg-hover); }
  .bounty-row.expanded { background: var(--bg-hover); }

  .expanded-row td {
    padding: 0 16px 16px;
    background: var(--bg-hover);
    border-bottom: 1px solid var(--border);
  }

  .expanded-content {
    padding: 12px 16px;
    background: rgba(0, 0, 0, 0.2);
    border-radius: var(--radius);
  }

  .expanded-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 8px 24px;
    font-size: 13px;
    margin-bottom: 12px;
  }

  .expanded-grid strong { color: var(--text-dim); }

  .expanded-desc {
    font-size: 13px;
  }
  .expanded-desc strong {
    color: var(--text-dim);
    display: block;
    margin-bottom: 4px;
  }
  .expanded-desc p {
    color: var(--text);
    line-height: 1.5;
  }

  .mono {
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 12px;
    color: var(--text-dim);
  }

  .desc-cell {
    max-width: 240px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cat-tag {
    font-size: 11px;
    background: var(--bg-input);
    padding: 3px 10px;
    border-radius: 20px;
    border: 1px solid var(--border);
    color: var(--text-dim);
  }

  .type-cell {
    font-size: 12px;
    color: var(--text-dim);
  }

  .phase-badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 12%, transparent);
    padding: 4px 10px;
    border-radius: 20px;
  }

  .amount-cell {
    font-weight: 600;
    color: var(--accent);
    font-variant-numeric: tabular-nums;
  }

  .date-cell {
    font-size: 12px;
    color: var(--text-dim);
    white-space: nowrap;
  }

  .center { text-align: center; }

  .name-cell {
    font-weight: 500;
  }

  /* Reputation */
  .rep-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rep-item {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }

  .rep-cat {
    width: 80px;
    color: var(--text-dim);
    flex-shrink: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rep-bar-wrap {
    flex: 1;
    height: 6px;
    background: rgba(255, 255, 255, 0.05);
    border-radius: 3px;
    overflow: hidden;
    min-width: 60px;
  }

  .rep-bar {
    height: 100%;
    border-radius: 3px;
    transition: width 0.3s;
  }

  .rep-val {
    width: 36px;
    text-align: right;
    font-weight: 600;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }

  .no-rep {
    font-size: 12px;
    color: var(--text-muted);
  }

  .table-empty {
    text-align: center;
    color: var(--text-dim);
    padding: 40px 20px;
    font-size: 14px;
  }

  /* ── Bounty Cards ── */
  .bounty-cards { display: flex; flex-direction: column; gap: 10px; }

  .bounty-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 18px 20px;
    cursor: pointer;
    transition: border-color 0.15s;
  }
  .bounty-card:hover { border-color: var(--text-muted); }

  .bc-top { display: flex; justify-content: space-between; align-items: center; margin-bottom: 8px; }
  .bc-left { display: flex; align-items: center; gap: 8px; }
  .bc-id { font-size: 12px; color: var(--text-muted); font-family: monospace; }
  .bc-amount { font-size: 16px; font-weight: 700; color: var(--accent); }
  .type-tag { font-size: 10px; color: var(--text-muted); background: var(--bg-input); padding: 2px 8px; border-radius: 10px; border: 1px solid var(--border); }

  .bc-desc { font-size: 13px; color: var(--text-dim); line-height: 1.5; margin-bottom: 12px; }

  .bc-meta { display: flex; align-items: center; gap: 14px; flex-wrap: wrap; margin-bottom: 8px; }
  .bc-creator { display: flex; align-items: center; gap: 5px; font-size: 12px; color: var(--accent); background: none; cursor: pointer; transition: opacity 0.15s; }
  .bc-creator:hover { opacity: 0.7; }
  .bc-stat { display: flex; align-items: center; gap: 4px; font-size: 12px; color: var(--text-dim); }
  .bc-stat.paid { color: var(--green); }

  .bc-footer { display: flex; gap: 16px; align-items: center; }
  .bc-date { font-size: 11px; color: var(--text-muted); }
  .bc-challenged { font-size: 10px; font-weight: 700; text-transform: uppercase; color: var(--red); background: rgba(239,68,68,0.1); padding: 2px 8px; border-radius: 10px; }

  .bc-expanded { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--border); }

  .link-btn { background: none; color: var(--accent); cursor: pointer; font-size: 13px; }
  .link-btn:hover { text-decoration: underline; }

  /* ── Evaluator Cards ── */
  .eval-cards { display: flex; flex-direction: column; gap: 10px; }

  .eval-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius-lg);
    padding: 18px 20px;
  }

  .ec-top { display: flex; align-items: center; justify-content: space-between; margin-bottom: 14px; }
  .ec-name { display: flex; align-items: center; gap: 8px; font-size: 15px; font-weight: 600; color: var(--text); background: none; cursor: pointer; transition: color 0.15s; }
  .ec-name:hover { color: var(--accent); }
  .ec-pid { font-size: 11px; color: var(--text-muted); }

  .ec-stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 12px; margin-bottom: 14px; padding-bottom: 14px; border-bottom: 1px solid var(--border); }
  .ec-stat { display: flex; flex-direction: column; align-items: center; gap: 2px; }
  .ec-stat-val { font-size: 18px; font-weight: 700; color: var(--text); }
  .ec-stat-val.accent { color: var(--accent); }
  .ec-stat-label { font-size: 10px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.3px; }

  .ec-rep { display: flex; flex-direction: column; gap: 6px; }

  @media (max-width: 768px) {
    .stats-grid { grid-template-columns: repeat(2, 1fr); }
    .breakdown-row { grid-template-columns: 1fr; }
    .table-wrap { overflow-x: auto; }
    .admin-table { min-width: 700px; }
  }

  /* Suggestions */
  .tab-badge {
    display: inline-flex; align-items: center; justify-content: center;
    min-width: 18px; height: 18px; padding: 0 5px;
    background: var(--red, #ef4444); color: var(--text);
    font-size: 0.65rem; font-weight: 700;
    border-radius: 9px; margin-left: 6px;
  }

  .sg-heading { font-size: 0.82rem; font-weight: 600; color: var(--text-dim); margin-bottom: 10px; margin-top: 4px; }
  .sg-heading.muted { color: var(--text-muted); margin-top: 20px; }

  .sg-list { display: flex; flex-direction: column; gap: 6px; }

  .sg-card {
    display: flex; align-items: center; justify-content: space-between;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 10px; padding: 14px 16px; gap: 12px;
  }
  .sg-card.resolved { opacity: 0.6; }

  .sg-main { display: flex; flex-direction: column; gap: 4px; flex: 1; min-width: 0; }
  .sg-top { display: flex; align-items: center; gap: 6px; }
  .sg-text { font-size: 0.88rem; font-weight: 500; }
  .sg-meta { font-size: 0.72rem; color: var(--text-muted); }

  .sg-type-badge {
    font-size: 0.65rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.4px;
    background: rgba(96,165,250,0.1); color: #60a5fa;
    padding: 2px 8px; border-radius: 6px;
  }
  .sg-role-badge {
    font-size: 0.65rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.4px;
    background: rgba(232,185,49,0.05); color: var(--text-muted);
    padding: 2px 8px; border-radius: 6px;
  }
  .sg-role-badge.evaluator { background: rgba(168,85,247,0.1); color: #a855f7; }
  .sg-role-badge.creator { background: rgba(232,185,49,0.1); color: #e8b931; }
  .sg-role-badge.hunter { background: rgba(34,197,94,0.1); color: #22c55e; }

  .sg-status {
    font-size: 0.7rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.5px;
  }
  .sg-status.approved { color: var(--green, #22c55e); }
  .sg-status.rejected { color: var(--red, #ef4444); }

  .sg-actions { display: flex; gap: 6px; flex-shrink: 0; }

  .sg-approve {
    display: flex; align-items: center; gap: 4px;
    background: rgba(34,197,94,0.08); border: 1px solid rgba(34,197,94,0.2);
    color: #22c55e; padding: 6px 12px; border-radius: 7px;
    font-size: 0.75rem; font-weight: 600; transition: all 0.12s;
  }
  .sg-approve:hover:not(:disabled) { background: rgba(34,197,94,0.15); }
  .sg-approve:disabled { opacity: 0.4; }

  .sg-reject {
    display: flex; align-items: center; gap: 4px;
    background: rgba(239,68,68,0.06); border: 1px solid rgba(239,68,68,0.15);
    color: #ef4444; padding: 6px 12px; border-radius: 7px;
    font-size: 0.75rem; font-weight: 600; transition: all 0.12s;
  }
  .sg-reject:hover:not(:disabled) { background: rgba(239,68,68,0.12); }
  .sg-reject:disabled { opacity: 0.4; }

  /* ── Analytics ── */
  .analytics-section { display: flex; flex-direction: column; gap: 1rem; }
  .an-row { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: 1rem; }
  .an-card {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 12px; padding: 1rem;
  }
  .an-card.wide { grid-column: 1 / -1; }
  .an-card h4 { font-size: 0.78rem; color: var(--accent); text-transform: uppercase; letter-spacing: 0.06em; margin-bottom: 0.75rem; opacity: 0.7; }
  .an-metrics { display: flex; gap: 1.5rem; }
  .an-metric { display: flex; flex-direction: column; }
  .an-val { font-size: 1.4rem; font-weight: 700; color: var(--text); }
  .an-val.green { color: var(--green); }
  .an-val.red { color: var(--red); }
  .an-label { font-size: 0.7rem; color: var(--text-muted); margin-top: 2px; }

  .an-bar-row { display: flex; height: 10px; border-radius: 5px; overflow: hidden; gap: 2px; margin-bottom: 0.5rem; }
  .an-bar-seg { border-radius: 5px; min-width: 4px; }
  .an-bar-legend { display: flex; gap: 1rem; font-size: 0.72rem; color: var(--text-dim); }
  .an-bar-legend .dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; margin-right: 4px; vertical-align: middle; }

  .heatmap { display: flex; gap: 3px; }
  .heatmap-cell { flex: 1; height: 28px; background: var(--accent); border-radius: 3px; min-width: 0; }
  .heatmap-labels { display: flex; justify-content: space-between; font-size: 0.65rem; color: var(--text-muted); margin-top: 4px; }

  .an-list { display: flex; flex-direction: column; gap: 0.3rem; }
  .an-list-item { display: flex; align-items: center; gap: 0.5rem; padding: 0.3rem 0; }
  .an-rank { font-size: 0.7rem; color: var(--text-muted); width: 18px; text-align: center; font-weight: 600; }
  .an-name { font-size: 0.82rem; color: var(--text); flex: 1; background: none; border: none; text-align: left; cursor: pointer; padding: 0; font-family: inherit; }
  .an-name:hover { color: var(--accent); }
  button.an-name { cursor: pointer; }
  span.an-name { cursor: default; }
  span.an-name:hover { color: var(--text); }
  .an-detail { font-size: 0.7rem; color: var(--text-muted); white-space: nowrap; }
  .an-empty { font-size: 0.78rem; color: var(--text-muted); padding: 1rem; text-align: center; }
</style>
