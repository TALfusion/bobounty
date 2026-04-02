<script>
  import { shortPrincipal, principalToString, tokenPrices, tokenAmountToUsd } from '$lib/utils.js';
  import { TOKENS, parseTokenId, formatTokenAmount } from '$lib/tokens.js';
  import SubmitSolution from '$lib/SubmitSolution.svelte';
  import { fireConfetti } from '$lib/confetti.js';

  import { onDestroy } from 'svelte';

  let prices = $state({});
  const unsubPrice = tokenPrices.subscribe(v => prices = v);
  onDestroy(() => {
    unsubPrice();
    if (coverUrl) URL.revokeObjectURL(coverUrl);
  });

  let { bounty, backend, onback, principal } = $props();

  let b = $state(bounty);
  let error = $state("");
  let success = $state("");
  let actionLoading = $state("");
  let coverUrl = $state(null);

  // Load bounty cover image
  $effect(() => {
    // Revoke previous URL before loading new one
    if (coverUrl) { URL.revokeObjectURL(coverUrl); coverUrl = null; }
    (async () => {
      try {
        const bytes = await backend.get_bounty_image(b.id);
        if (bytes && bytes.length > 0) {
          coverUrl = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
        }
      } catch {}
    })();
  });
  let showSubmitWizard = $state(false);

  // Creator evaluation
  let showProposeForm = $state(false);
  let proposeScores = $state({});   // principal_str → score 0-100
  let proposeDist = $state({});     // principal_str → ICP amount
  let proposing = $state(false);

  let isCreator = $derived(principal && principalToString(b.creator) === principalToString(principal));
  let revealedSubmitters = $derived(
    b.commitments.filter(([_, c]) => c.revealed).map(([p, _]) => p)
  );

  function initProposeForm() {
    const scores = {};
    const dist = {};
    for (const sub of revealedSubmitters) {
      const key = principalToString(sub);
      scores[key] = 50;
      dist[key] = 0;
    }
    proposeScores = scores;
    proposeDist = dist;
    showProposeForm = true;
  }

  function autoDistribute() {
    // Distribute proportionally to scores
    const totalScore = Object.values(proposeScores).reduce((s, v) => s + v, 0);
    if (totalScore === 0) return;
    const amount = Number(b.amount);
    let distributed = 0;
    const keys = Object.keys(proposeScores);
    for (let i = 0; i < keys.length; i++) {
      const key = keys[i];
      if (i === keys.length - 1) {
        proposeDist[key] = amount - distributed; // remainder to last
      } else {
        const share = Math.floor((proposeScores[key] / totalScore) * amount);
        proposeDist[key] = share;
        distributed += share;
      }
    }
    proposeDist = { ...proposeDist };
  }

  async function doPropose() {
    error = ""; success = "";
    proposing = true;
    try {
      const scores = revealedSubmitters.map(p => {
        const key = principalToString(p);
        return [p, proposeScores[key] ?? 0];
      });
      const distribution = revealedSubmitters.map(p => {
        const key = principalToString(p);
        return [p, BigInt(proposeDist[key] ?? 0)];
      });
      await backend.propose_evaluation(b.id, scores, distribution);
      success = "Evaluation proposed! Challenge window started (24h).";
      showProposeForm = false;
      await refresh();
    } catch (e) { error = e.message || String(e); }
    proposing = false;
  }

  // FirstAccepted: accept/reject
  async function doAcceptSubmission(submitter) {
    error = ""; success = ""; actionLoading = "accept";
    try {
      await backend.accept_submission(b.id, submitter);
      success = "Submission accepted! Bounty settled.";
      await refresh();
    } catch (e) { error = e.message || String(e); }
    actionLoading = "";
  }

  async function doRejectSubmission(submitter) {
    error = ""; success = ""; actionLoading = "reject";
    try {
      await backend.reject_submission(b.id, submitter);
      success = "Submission rejected.";
      await refresh();
    } catch (e) { error = e.message || String(e); }
    actionLoading = "";
  }

  // Continuous: pay submission
  let payAmounts = $state({});
  async function doPaySubmission(submitter) {
    error = ""; success = ""; actionLoading = "pay";
    const key = principalToString(submitter);
    const amount = payAmounts[key];
    if (!amount || amount <= 0) { error = "Enter an amount"; actionLoading = ""; return; }
    try {
      await backend.pay_submission(b.id, submitter, BigInt(Math.floor(amount * 1e8)));
      success = `Paid ${amount} ${TOKENS[tokenKey].symbol}!`;
      await refresh();
    } catch (e) { error = e.message || String(e); }
    actionLoading = "";
  }

  function getBountyType() {
    if (b.bounty_type?.BestOfPool !== undefined) return "BestOfPool";
    if (b.bounty_type?.FirstAccepted !== undefined) return "FirstAccepted";
    if (b.bounty_type?.Continuous !== undefined) return "Continuous";
    return "";
  }

  let bountyType = $derived(getBountyType());

  // Auto-refresh every 10s (pause when tab hidden or bounty is settled)
  $effect(() => {
    const phase = getPhaseKey(b);
    if (phase === 'Settled' || phase === 'Cancelled') return;
    const interval = setInterval(() => {
      if (!document.hidden) refresh();
    }, 10_000);
    return () => clearInterval(interval);
  });

  const phaseColors = {
    Commit: "var(--cyan)", Reveal: "var(--orange)", ChallengeWindow: "var(--yellow)",
    EvaluatorAcceptance: "var(--purple, #a855f7)", BtsEvaluation: "var(--red)",
    Settled: "var(--green)", Cancelled: "var(--text-muted)",
  };
  const phaseLabels = {
    Commit: "Commit", Reveal: "Reveal", ChallengeWindow: "Challenge",
    EvaluatorAcceptance: "Accepting Evaluators", BtsEvaluation: "BTS",
    Settled: "Finalized", Cancelled: "Cancelled",
  };

  function getPhaseKey(bounty) {
    const p = bounty.phase;
    if (p.Commit !== undefined) return "Commit";
    if (p.Reveal !== undefined) return "Reveal";
    if (p.ChallengeWindow !== undefined) return "ChallengeWindow";
    if (p.EvaluatorAcceptance !== undefined) return "EvaluatorAcceptance";
    if (p.BtsEvaluation !== undefined) return "BtsEvaluation";
    if (p.Settled !== undefined) return "Settled";
    if (p.ProposedEvaluation !== undefined) return "ChallengeWindow";
    return "Cancelled";
  }


  function formatTime(ns) {
    return new Date(Number(ns) / 1e6).toLocaleString();
  }

  let prevPhase = $state(getPhaseKey(b));

  async function refresh() {
    try {
      const oldPhase = getPhaseKey(b);
      const res = await backend.get_bounty(b.id);
      if (res.length > 0) {
        b = res[0];
        const newPhase = getPhaseKey(b);
        // Confetti when bounty settles and user won
        if (oldPhase !== 'Settled' && newPhase === 'Settled' && principal) {
          const userWon = b.payouts?.some(([p]) => principalToString(p) === principalToString(principal));
          if (userWon) fireConfetti();
        }
      }
    } catch (e) { /* ignore */ }
  }

  async function doChallenge() {
    error = ""; success = ""; actionLoading = "challenge";
    try {
      await backend.challenge(b.id);
      success = "Challenge submitted!";
      await refresh();
    } catch (e) { error = e.message; }
    actionLoading = "";
  }

  async function doFinalize() {
    error = ""; success = ""; actionLoading = "finalize";
    try {
      await backend.finalize_no_challenge(b.id);
      success = "Bounty finalized!";
      await refresh();
    } catch (e) { error = e.message; }
    actionLoading = "";
  }

  async function doAcceptEvaluation() {
    error = ""; success = ""; actionLoading = "acceptEval";
    try {
      await backend.accept_evaluation(b.id);
      success = "Accepted! You are now an evaluator for this bounty.";
      await refresh();
    } catch (e) { error = e.message; }
    actionLoading = "";
  }

  // ── Evaluation form state ──
  let showEvalForm = $state(false);
  let evalScores = $state({});    // principal_str → score (0-100)
  let evalConfidence = $state({}); // principal_str → confidence (1-50, stddev)
  let submittingEval = $state(false);

  function initEvalForm() {
    const scores = {};
    const conf = {};
    for (const [principal, commitment] of b.commitments) {
      if (commitment.revealed) {
        const key = principal.toText ? principal.toText() : principal.toString();
        scores[key] = 50;
        conf[key] = 15;
      }
    }
    evalScores = scores;
    evalConfidence = conf;
    showEvalForm = true;
  }

  function generatePrediction(myScore, confidence) {
    // Gaussian distribution centered on myScore with stddev = confidence
    const sigma = Math.max(confidence, 1);
    const raw = [];
    let sum = 0;
    for (let i = 0; i <= 100; i++) {
      const x = Math.exp(-0.5 * ((i - myScore) / sigma) ** 2);
      raw.push(x);
      sum += x;
    }
    return raw.map(v => v / sum);
  }

  async function doSubmitEvaluation() {
    error = ""; success = "";
    submittingEval = true;
    try {
      const scores = [];
      const predictions = [];

      for (const [principal, commitment] of b.commitments) {
        if (!commitment.revealed) continue;
        const key = principal.toText ? principal.toText() : principal.toString();
        const score = evalScores[key] ?? 50;
        const conf = evalConfidence[key] ?? 15;
        scores.push([principal, score]);
        predictions.push([principal, generatePrediction(score, conf)]);
      }

      await backend.submit_evaluation(b.id, scores, predictions);
      success = "Evaluation submitted!";
      showEvalForm = false;
      await refresh();
    } catch (e) { error = e.message || String(e); }
    submittingEval = false;
  }

  function scoreColor(s) {
    if (s >= 75) return "#22c55e";
    if (s >= 50) return "#e8b931";
    if (s >= 25) return "#f97316";
    return "#ef4444";
  }

  function getDeadlineFromPhase(bounty) {
    const p = bounty.phase;
    if (p.EvaluatorAcceptance) return Number(p.EvaluatorAcceptance.deadline);
    if (p.BtsEvaluation) return Number(p.BtsEvaluation.deadline);
    if (p.ChallengeWindow) return Number(p.ChallengeWindow.deadline);
    return 0;
  }

  function timeLeft(deadlineNs) {
    const now = Date.now() * 1e6;
    const diff = deadlineNs - now;
    if (diff <= 0) return "Expired";
    const hours = Math.floor(diff / (3.6e12));
    const mins = Math.floor((diff % 3.6e12) / 6e10);
    return hours > 0 ? `${hours}h ${mins}m left` : `${mins}m left`;
  }

  let phase = $derived(getPhaseKey(b));
  let phaseDeadline = $derived(getDeadlineFromPhase(b));
  let tokenKey = $derived(parseTokenId(b.token));
</script>

<div class="detail">
  {#if coverUrl}
    <div class="detail-cover">
      <img src={coverUrl} alt="Bounty cover" />
    </div>
  {/if}

  <div class="detail-header">
    <div class="detail-title">
      <span class="badge" style="--c: {phaseColors[phase]}">{phaseLabels[phase]}</span>
      <span class="category-tag">{b.category}</span>
      <h2>Bounty #{Number(b.id)}</h2>
    </div>
    <div class="detail-amount">
      {formatTokenAmount(b.amount, tokenKey)} {TOKENS[tokenKey].symbol}
      {#if prices[tokenKey] != null}<span class="detail-usd">{tokenAmountToUsd(b.amount, tokenKey, prices)}</span>{/if}
    </div>
  </div>

  <p class="desc">{b.description}</p>

  {#if error}<div class="msg error">{error}</div>{/if}
  {#if success}<div class="msg success">{success}</div>{/if}

  <div class="info-grid">
    <div class="info-item">
      <span class="info-label">Creator</span>
      <span class="info-value mono">{shortPrincipal(b.creator)}</span>
    </div>
    <div class="info-item">
      <span class="info-label">Deadline</span>
      <span class="info-value">{formatTime(b.deadline)}</span>
    </div>
    <div class="info-item">
      <span class="info-label">Proposer Bond</span>
      <span class="info-value">{formatTokenAmount(b.proposer_bond, tokenKey)} {TOKENS[tokenKey].symbol} {#if prices[tokenKey] != null}<span class="detail-usd-sm">{tokenAmountToUsd(b.proposer_bond, tokenKey, prices)}</span>{/if}</span>
    </div>
    <div class="info-item">
      <span class="info-label">Submissions</span>
      <span class="info-value">{b.commitments.length}</span>
    </div>
  </div>

  {#if b.commitments.length > 0}
    <div class="section">
      <h3>Submissions ({b.commitments.length})</h3>
      <div class="table">
        {#each b.commitments as [sub, commitment]}
          <div class="table-row">
            <span class="mono">{shortPrincipal(sub)}</span>
            <span class="status" class:revealed={commitment.revealed}>
              {commitment.revealed ? "Revealed" : "Committed"}
            </span>
            <!-- Creator actions for FirstAccepted -->
            {#if isCreator && bountyType === "FirstAccepted" && phase === "Commit" && commitment.revealed}
              <div class="row-actions">
                <button class="btn-sm accept" onclick={() => doAcceptSubmission(sub)} disabled={!!actionLoading}>{actionLoading === "accept" ? "Accepting..." : "Accept"}</button>
                <button class="btn-sm reject" onclick={() => doRejectSubmission(sub)} disabled={!!actionLoading}>{actionLoading === "reject" ? "Rejecting..." : "Reject"}</button>
              </div>
            {/if}
            <!-- Creator actions for Continuous -->
            {#if isCreator && bountyType === "Continuous" && phase === "Commit" && commitment.revealed}
              <div class="row-actions">
                <input type="number" class="pay-input" step="0.01" placeholder={TOKENS[tokenKey].symbol}
                  bind:value={payAmounts[principalToString(sub)]}
                />
                <button class="btn-sm accept" onclick={() => doPaySubmission(sub)} disabled={!!actionLoading}>{actionLoading === "pay" ? "Paying..." : "Pay"}</button>
                <button class="btn-sm reject" onclick={() => doRejectSubmission(sub)} disabled={!!actionLoading}>{actionLoading === "reject" ? "Rejecting..." : "Reject"}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Creator: Propose Evaluation (BestOfPool, Reveal phase) -->
  {#if isCreator && bountyType === "BestOfPool" && phase === "Reveal" && revealedSubmitters.length > 0 && !showProposeForm}
    <div class="section">
      <div class="propose-cta">
        <h3>Ready to evaluate</h3>
        <p>All submissions are revealed. Score each one and propose the reward distribution.</p>
        <button class="btn-primary" onclick={initProposeForm}>Evaluate Submissions</button>
      </div>
    </div>
  {/if}

  {#if showProposeForm}
    <div class="section propose-section">
      <h3>Evaluate Submissions</h3>
      <p class="section-desc">Score each submission (0-100) and set reward distribution. Total must not exceed {formatTokenAmount(b.amount, tokenKey)} {TOKENS[tokenKey].symbol}.</p>

      {#each revealedSubmitters as sub}
        {@const key = principalToString(sub)}
        {@const score = proposeScores[key] ?? 50}
        <div class="eval-card">
          <div class="eval-header">
            <span class="mono">{shortPrincipal(sub)}</span>
            <span class="eval-score" style="color: {score >= 70 ? 'var(--green)' : score >= 40 ? 'var(--accent)' : 'var(--red)'}">{score}</span>
          </div>
          <div class="eval-row">
            <label>Score</label>
            <input type="range" min="0" max="100" value={score}
              oninput={(e) => { proposeScores[key] = parseInt(e.target.value); proposeScores = proposeScores; }}
            />
          </div>
          <div class="eval-row">
            <label>Reward</label>
            <div class="reward-input-wrap">
              <input type="number" class="reward-input" step="0.01" placeholder="0.00"
                value={Number(proposeDist[key] || 0) / 1e8}
                oninput={(e) => { proposeDist[key] = Math.floor(parseFloat(e.target.value || 0) * 1e8); proposeDist = proposeDist; }}
              />
              <span class="reward-suffix">{TOKENS[tokenKey].symbol}</span>
            </div>
          </div>
        </div>
      {/each}

      <div class="propose-footer">
        <button class="btn-ghost auto-btn" onclick={autoDistribute}>Auto-distribute by scores</button>
        <div class="propose-total">
          Total: {(Object.values(proposeDist).reduce((s, v) => s + Number(v), 0) / Math.pow(10, TOKENS[tokenKey].decimals)).toFixed(TOKENS[tokenKey].decimals <= 8 ? 4 : 6)} / {formatTokenAmount(b.amount, tokenKey)} {TOKENS[tokenKey].symbol}
        </div>
      </div>

      <div class="propose-actions">
        <button class="btn-ghost" onclick={() => showProposeForm = false}>Cancel</button>
        <button class="btn-primary" onclick={doPropose} disabled={proposing}>
          {proposing ? "Submitting..." : "Propose Evaluation"}
        </button>
      </div>
    </div>
  {/if}

  {#if b.proposed_eval.length > 0 && b.proposed_eval[0]?.scores}
    <div class="section">
      <h3>Proposed Scores</h3>
      <div class="table">
        {#each b.proposed_eval[0].scores as [principal, score]}
          <div class="table-row">
            <span class="mono">{shortPrincipal(principal)}</span>
            <span class="score">{score}/100</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if phase === "EvaluatorAcceptance"}
    <div class="section">
      <h3>Evaluator Acceptance <span class="deadline-tag">{timeLeft(phaseDeadline)}</span></h3>
      <p class="section-desc">Invited evaluators must accept within the deadline. Need at least 3 to proceed.</p>
      <div class="eval-stats">
        <span>Invited: <strong>{b.invited_evaluators.length}</strong></span>
        <span>Accepted: <strong>{b.evaluators.length}</strong></span>
      </div>
      <div class="table">
        {#each b.invited_evaluators as principal}
          <div class="table-row">
            <span class="mono">{shortPrincipal(principal)}</span>
            <span class="status" class:revealed={b.evaluators.some(e => e.toText?.() === principal.toText?.() || e.toString() === principal.toString())}>
              {b.evaluators.some(e => e.toText?.() === principal.toText?.() || e.toString() === principal.toString()) ? "Accepted" : "Pending"}
            </span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if phase === "BtsEvaluation"}
    <div class="section">
      <h3>BTS Evaluation <span class="deadline-tag">{timeLeft(phaseDeadline)}</span></h3>
      <p class="section-desc">Evaluators are scoring submissions. {b.evaluator_reports.length}/{b.evaluators.length} reports submitted.</p>

      {#if !showEvalForm}
        <div class="eval-cta">
          <button class="btn-primary" onclick={initEvalForm}>Score Submissions</button>
        </div>
      {:else}
        <div class="eval-form">
          <div class="eval-form-header">
            <h4>Score each submission</h4>
            <p>Set a score (0-100) and your confidence level for each. Low confidence = wide prediction spread, high = narrow.</p>
          </div>

          {#each b.commitments as [principal, commitment]}
            {#if commitment.revealed}
              {@const key = principal.toText ? principal.toText() : principal.toString()}
              {@const score = evalScores[key] ?? 50}
              {@const conf = evalConfidence[key] ?? 15}
              <div class="eval-card">
                <div class="eval-card-header">
                  <span class="mono">{shortPrincipal(principal)}</span>
                  <span class="eval-score-display" style="color: {scoreColor(score)}">{score}<small>/100</small></span>
                </div>

                <div class="eval-slider-group">
                  <div class="eval-slider-row">
                    <label>Score</label>
                    <input type="range" min="0" max="100" value={score}
                      oninput={(e) => { evalScores[key] = parseInt(e.target.value); evalScores = evalScores; }}
                    />
                    <input type="number" min="0" max="100" class="eval-num" value={score}
                      oninput={(e) => { evalScores[key] = Math.min(100, Math.max(0, parseInt(e.target.value) || 0)); evalScores = evalScores; }}
                    />
                  </div>
                  <div class="eval-slider-row">
                    <label>Confidence</label>
                    <input type="range" min="1" max="40" value={conf}
                      oninput={(e) => { evalConfidence[key] = parseInt(e.target.value); evalConfidence = evalConfidence; }}
                    />
                    <span class="conf-label">{conf <= 8 ? "Very high" : conf <= 15 ? "High" : conf <= 25 ? "Medium" : "Low"}</span>
                  </div>
                </div>

                <div class="prediction-preview">
                  <span class="preview-label">Prediction distribution</span>
                  <div class="mini-chart">
                    {#each generatePrediction(score, conf) as val, i}
                      {#if i % 5 === 0}
                        <div class="mini-bar" style="height: {Math.min(val * 800, 100)}%; background: {scoreColor(score)}"></div>
                      {/if}
                    {/each}
                  </div>
                  <div class="chart-axis"><span>0</span><span>25</span><span>50</span><span>75</span><span>100</span></div>
                </div>
              </div>
            {/if}
          {/each}

          <div class="eval-form-actions">
            <button class="btn-ghost" onclick={() => showEvalForm = false}>Cancel</button>
            <button class="btn-primary" onclick={doSubmitEvaluation} disabled={submittingEval}>
              {submittingEval ? "Submitting..." : "Submit Evaluation"}
            </button>
          </div>
        </div>
      {/if}
    </div>
  {/if}

  {#if b.payouts.length > 0}
    <div class="section">
      <h3>Payouts</h3>
      <div class="table">
        {#each b.payouts as [principal, amount]}
          <div class="table-row">
            <span class="mono">{shortPrincipal(principal)}</span>
            <span class="payout">{formatTokenAmount(amount, tokenKey)} {TOKENS[tokenKey].symbol} {#if prices[tokenKey] != null}<span class="detail-usd-sm">{tokenAmountToUsd(amount, tokenKey, prices)}</span>{/if}</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <div class="actions">
    {#if phase === "Commit"}
      <button class="btn-primary submit-btn" onclick={() => showSubmitWizard = true}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
        Submit Solution
      </button>
    {/if}
    {#if phase === "ChallengeWindow"}
      <button class="btn-danger" onclick={doChallenge} disabled={!!actionLoading}>{actionLoading === "challenge" ? "Challenging..." : "Challenge"}</button>
      <button class="btn-ghost" onclick={doFinalize} disabled={!!actionLoading}>{actionLoading === "finalize" ? "Finalizing..." : "Finalize (no challenge)"}</button>
    {/if}
    {#if phase === "EvaluatorAcceptance"}
      <button class="btn-primary" onclick={doAcceptEvaluation} disabled={!!actionLoading}>{actionLoading === "acceptEval" ? "Accepting..." : "Accept Evaluation"}</button>
    {/if}
    <button class="btn-ghost" onclick={refresh}>Refresh</button>
  </div>
</div>

{#if showSubmitWizard}
  <SubmitSolution bounty={b} {backend} onclose={() => showSubmitWizard = false} onsubmitted={() => refresh()} />
{/if}

<style>
  .detail {
    background: var(--bg-card);
    border: 1px solid rgba(232,185,49,0.12);
    border-radius: var(--radius-lg);
    padding: 28px;
    box-shadow: 0 0 20px rgba(232,185,49,0.04);
  }

  .detail-cover {
    margin: -28px -28px 20px -28px;
    max-height: 280px;
    overflow: hidden;
    border-radius: var(--radius-lg) var(--radius-lg) 0 0;
  }
  .detail-cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .detail-header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 16px;
  }

  .detail-title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
  }

  .detail-title h2 { font-size: 18px; font-weight: 600; width: 100%; margin-top: 6px; }

  .detail-amount {
    font-size: 22px;
    font-weight: 700;
    white-space: nowrap;
    color: var(--accent);
  }

  .detail-usd {
    display: block;
    font-size: 14px;
    font-weight: 500;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .detail-usd-sm {
    font-size: 12px;
    font-weight: 400;
    color: var(--text-muted);
    margin-left: 4px;
  }

  .badge {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.6px;
    color: var(--c);
    background: color-mix(in srgb, var(--c) 12%, transparent);
    padding: 4px 12px;
    border-radius: 20px;
  }

  .category-tag {
    font-size: 12px;
    color: var(--text-dim);
    background: var(--bg);
    padding: 4px 12px;
    border-radius: 20px;
  }

  .desc {
    color: var(--text-dim);
    font-size: 14px;
    line-height: 1.6;
    margin-bottom: 20px;
  }

  .info-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 12px;
    margin-bottom: 24px;
  }

  .info-item {
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .info-label {
    font-size: 11px;
    color: var(--accent); opacity: 0.6;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .info-value { font-size: 14px; font-weight: 500; }
  .mono { font-family: monospace; font-size: 13px; }

  .section { margin-bottom: 20px; }

  .section h3 {
    font-size: 14px;
    font-weight: 600;
    margin-bottom: 10px;
    color: var(--accent);
  }

  .table {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .table-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 14px;
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    font-size: 13px;
  }

  .status { color: var(--text-muted); font-size: 12px; }
  .status.revealed { color: var(--green); }
  .score { color: var(--cyan); font-weight: 600; }
  .payout { color: var(--accent); font-weight: 600; }

  .actions {
    display: flex;
    gap: 10px;
    margin-top: 20px;
  }

  .submit-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  /* Creator controls */
  .row-actions { display: flex; gap: 6px; align-items: center; margin-left: auto; }
  .btn-sm {
    padding: 4px 12px; font-size: 12px; font-weight: 600; border-radius: 6px; transition: all 0.15s;
  }
  .btn-sm.accept { background: rgba(52,199,89,0.12); color: var(--green); border: 1px solid rgba(52,199,89,0.2); }
  .btn-sm.accept:hover { background: rgba(52,199,89,0.2); }
  .btn-sm.reject { background: rgba(239,68,68,0.08); color: var(--red); border: 1px solid rgba(239,68,68,0.15); }
  .btn-sm.reject:hover { background: rgba(239,68,68,0.15); }

  .pay-input {
    width: 70px; background: var(--bg); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 6px; padding: 4px 8px; color: var(--text); font-size: 12px; text-align: center;
  }
  .pay-input::-webkit-inner-spin-button { -webkit-appearance: none; }
  .pay-input { -moz-appearance: textfield; }

  /* Propose CTA */
  .propose-cta {
    text-align: center; padding: 24px;
    background: rgba(232,185,49,0.03); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius-lg);
  }
  .propose-cta h3 { font-size: 16px; font-weight: 600; margin-bottom: 6px; color: var(--accent); }
  .propose-cta p { font-size: 13px; color: var(--text-dim); margin-bottom: 14px; }

  /* Propose form */
  .propose-section {
    border: 1px solid rgba(232,185,49,0.15); border-radius: var(--radius-lg);
    padding: 20px; background: rgba(232,185,49,0.02);
  }

  .eval-card {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius); padding: 14px 16px; margin-bottom: 10px;
  }
  .eval-header {
    display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px;
  }
  .eval-score { font-size: 20px; font-weight: 700; }

  .eval-row {
    display: flex; align-items: center; gap: 12px; margin-bottom: 8px;
  }
  .eval-row label {
    font-size: 11px; font-weight: 600; color: var(--text-muted);
    text-transform: uppercase; letter-spacing: 0.4px; width: 55px; flex-shrink: 0;
  }
  .eval-row input[type="range"] {
    flex: 1; height: 4px; -webkit-appearance: none; background: var(--border);
    border-radius: 2px; outline: none; cursor: pointer;
  }
  .eval-row input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none; width: 16px; height: 16px; border-radius: 50%;
    background: var(--accent); cursor: pointer; border: 2px solid var(--bg-card);
  }

  .reward-input-wrap { display: flex; align-items: center; gap: 6px; flex: 1; }
  .reward-input {
    width: 100px; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 8px; padding: 6px 10px; color: var(--text); font-size: 13px; font-weight: 600;
  }
  .reward-input:focus { border-color: var(--accent); }
  .reward-input::-webkit-inner-spin-button { -webkit-appearance: none; }
  .reward-input { -moz-appearance: textfield; }
  .reward-suffix { font-size: 12px; color: var(--text-muted); }

  .propose-footer {
    display: flex; justify-content: space-between; align-items: center;
    margin: 14px 0 0; padding-top: 12px; border-top: 1px solid var(--border);
  }
  .auto-btn { font-size: 12px; }
  .propose-total { font-size: 13px; color: var(--text-dim); font-weight: 500; }

  .propose-actions {
    display: flex; justify-content: flex-end; gap: 10px; margin-top: 14px;
  }

  .msg {
    padding: 10px 14px;
    border-radius: var(--radius);
    font-size: 13px;
    margin-bottom: 16px;
  }
  .msg.error { background: color-mix(in srgb, var(--red) 10%, transparent); color: var(--red); }
  .msg.success { background: color-mix(in srgb, var(--green) 10%, transparent); color: var(--green); }

  .deadline-tag {
    font-size: 11px;
    font-weight: 500;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 10%, transparent);
    padding: 2px 8px;
    border-radius: 10px;
    margin-left: 8px;
  }

  .section-desc {
    font-size: 12px;
    color: var(--text-muted);
    margin-bottom: 10px;
  }

  .eval-stats {
    display: flex;
    gap: 16px;
    font-size: 13px;
    color: var(--text-dim);
    margin-bottom: 10px;
  }
  .eval-stats strong { color: var(--text); }

  /* ── Evaluation Form ── */
  .eval-cta { margin-top: 12px; }

  .eval-form {
    margin-top: 14px;
    border: 1px solid rgba(168, 85, 247, 0.15);
    border-radius: var(--radius-lg);
    padding: 20px;
    background: rgba(168, 85, 247, 0.02);
  }

  .eval-form-header h4 {
    font-size: 0.92rem;
    font-weight: 600;
    margin-bottom: 4px;
  }
  .eval-form-header p {
    font-size: 0.78rem;
    color: var(--text-muted);
    margin-bottom: 16px;
    line-height: 1.5;
  }

  .eval-card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 16px;
    margin-bottom: 10px;
  }

  .eval-card-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
  }

  .eval-score-display {
    font-size: 1.3rem;
    font-weight: 700;
  }
  .eval-score-display small {
    font-size: 0.65rem;
    font-weight: 400;
    color: var(--text-muted);
  }

  .eval-slider-group {
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin-bottom: 14px;
  }

  .eval-slider-row {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .eval-slider-row label {
    font-size: 0.72rem;
    font-weight: 500;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    width: 75px;
    flex-shrink: 0;
  }

  .eval-slider-row input[type="range"] {
    flex: 1;
    height: 4px;
    -webkit-appearance: none;
    appearance: none;
    background: var(--border);
    border-radius: 2px;
    outline: none;
    cursor: pointer;
  }

  .eval-slider-row input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #a855f7;
    cursor: pointer;
    border: 2px solid var(--bg-card);
    box-shadow: 0 0 0 2px rgba(168, 85, 247, 0.3);
  }

  .eval-num {
    width: 52px;
    background: var(--bg-input);
    border: 1px solid var(--border);
    border-radius: 6px;
    padding: 4px 8px;
    color: var(--text);
    font-size: 0.82rem;
    text-align: center;
    font-weight: 600;
  }
  .eval-num::-webkit-inner-spin-button,
  .eval-num::-webkit-outer-spin-button { -webkit-appearance: none; }
  .eval-num { -moz-appearance: textfield; }

  .conf-label {
    font-size: 0.72rem;
    font-weight: 500;
    color: var(--text-dim);
    width: 70px;
    text-align: right;
  }

  .prediction-preview {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .preview-label {
    font-size: 0.65rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .mini-chart {
    display: flex;
    align-items: flex-end;
    gap: 1px;
    height: 32px;
  }

  .mini-bar {
    flex: 1;
    min-width: 2px;
    border-radius: 1px 1px 0 0;
    opacity: 0.7;
    transition: height 0.2s;
  }

  .chart-axis {
    display: flex;
    justify-content: space-between;
    font-size: 0.58rem;
    color: var(--text-muted);
  }

  .eval-form-actions {
    display: flex;
    justify-content: flex-end;
    gap: 10px;
    margin-top: 16px;
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }
</style>
