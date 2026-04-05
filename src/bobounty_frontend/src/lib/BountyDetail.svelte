<script>
  import { shortPrincipal, principalToString, tokenPrices, tokenAmountToUsd, parseError } from '$lib/utils.js';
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

  let { bounty, backend, onback, principal, onviewprofile, onregister } = $props();

  let b = $state(bounty);
  let error = $state("");
  let success = $state("");
  let actionLoading = $state("");
  let coverUrl = $state(null);

  // Load bounty cover image (once on mount, not on every b update)
  let coverBountyId = $state(null);
  $effect(() => {
    const id = b.id;
    if (id === coverBountyId) return; // already loaded for this bounty
    coverBountyId = id;
    if (coverUrl) { URL.revokeObjectURL(coverUrl); coverUrl = null; }
    (async () => {
      try {
        const bytes = await backend.get_bounty_image(id);
        if (bytes && bytes.length > 0) {
          coverUrl = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
        }
      } catch {}
    })();
  });
  // Nickname cache: principal_str → nickname
  let nicknames = $state({});

  async function loadNicknames() {
    // Collect raw principal objects (not strings)
    const toFetch = [];
    const seen = new Set();
    function add(p) {
      const key = principalToString(p);
      if (!seen.has(key) && !nicknames[key]) { seen.add(key); toFetch.push([key, p]); }
    }
    add(b.creator);
    for (const [p] of b.commitments) add(p);
    if (b.challenger?.length > 0) add(b.challenger[0]);
    for (const e of (b.evaluators || [])) add(e);
    for (const c of (comments || [])) add(c.author);

    for (const [key, p] of toFetch) {
      try {
        const res = await backend.get_profile(p);
        if (res.length > 0 && res[0].nickname) {
          nicknames[key] = res[0].nickname;
        }
      } catch {}
    }
    if (toFetch.length > 0) nicknames = { ...nicknames };
  }

  $effect(() => { void b.id; loadNicknames(); });

  function displayName(p) {
    const pid = principalToString(p);
    return nicknames[pid] || shortPrincipal(p);
  }

  let showSubmitWizard = $state(false);
  let expandedSubmission = $state(null); // principal string of expanded submission
  let rejectTarget = $state(null); // principal to reject
  let rejectReason = $state("");

  // Comments
  let comments = $state([]);
  let commentText = $state("");
  let commentSending = $state(false);
  let commentsLoading = $state(false);

  async function loadComments() {
    commentsLoading = true;
    try {
      comments = await backend.get_comments(b.id);
    } catch { comments = []; }
    commentsLoading = false;
    loadNicknames(); // fetch nicknames for comment authors
  }

  async function postComment() {
    if (!commentText.trim() || commentSending) return;
    commentSending = true;
    try {
      await backend.post_comment(b.id, commentText.trim());
      commentText = "";
      await loadComments();
    } catch (e) { error = parseError(e); }
    commentSending = false;
  }

  function commentTimeAgo(ns) {
    const ms = Number(ns) / 1e6;
    const diff = Date.now() - ms;
    if (diff < 60000) return "just now";
    if (diff < 3600000) return Math.floor(diff / 60000) + "m ago";
    if (diff < 86400000) return Math.floor(diff / 3600000) + "h ago";
    return Math.floor(diff / 86400000) + "d ago";
  }

  // Reset UI state when bounty changes
  $effect(() => {
    void b.id;
    showSubmitWizard = false;
    expandedSubmission = null;
    rejectTarget = null;
    rejectReason = "";
    error = "";
    success = "";
    loadComments();
  });

  // Creator evaluation
  let showProposeForm = $state(false);
  let proposeScores = $state({});   // principal_str → score 0-100
  let proposeDist = $state({});     // principal_str → ICP amount
  let proposing = $state(false);

  let isCreator = $derived(principal && principalToString(b.creator) === principalToString(principal));
  let isSubmitter = $derived(principal && b.commitments.some(([p, _]) => principalToString(p) === principalToString(principal)));
  let revealedSubmitters = $derived(
    b.commitments.filter(([_, c]) => c.revealed).map(([p, _]) => p)
  );

  // Auto-reveal for BestOfPool: when phase is Reveal and user has unrevealed commit
  let autoRevealStatus = $state(""); // "", "revealing", "done", "error"
  let autoRevealAttempted = $state(false);

  $effect(() => {
    const phase = getPhaseKey(b);
    if (autoRevealAttempted) return;
    if (bountyType !== "BestOfPool") return;
    if (phase !== "Reveal" && phase !== "Commit") return;
    if (!principal || !isSubmitter) return;

    // Check if user already revealed
    const myCommit = b.commitments.find(([p]) => principalToString(p) === principalToString(principal));
    if (!myCommit || myCommit[1].revealed) return;

    // Only auto-reveal if deadline has passed (Reveal phase, or Commit with expired deadline)
    if (phase === "Commit") {
      const deadlineMs = Number(b.deadline) / 1e6;
      if (Date.now() < deadlineMs) return;
    }

    // Check localStorage for stored solution
    const stored = localStorage.getItem(`bobounty_solution_${b.id}`);
    if (!stored) return;

    autoRevealAttempted = true;
    doAutoReveal(stored);
  });

  async function doAutoReveal(storedJson) {
    autoRevealStatus = "revealing";
    try {
      const data = JSON.parse(storedJson);
      const solutionBytes = Uint8Array.from(atob(data.solutionBase64), c => c.charCodeAt(0));
      const saltBytes = new TextEncoder().encode(data.salt);
      await backend.reveal(b.id, Array.from(solutionBytes), Array.from(saltBytes));
      autoRevealStatus = "done";
      success = "Your solution was automatically revealed!";
      localStorage.removeItem(`bobounty_solution_${b.id}`);
      await refresh();
    } catch (e) {
      autoRevealStatus = "error";
      error = `Auto-reveal failed: ${parseError(e)}`;
    }
  }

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
        proposeDist[key] = Math.max(0, amount - distributed); // remainder to last, never negative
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
    } catch (e) { error = parseError(e); }
    proposing = false;
  }

  // FirstAccepted: accept/reject
  async function doAcceptSubmission(submitter) {
    error = ""; success = ""; actionLoading = "accept";
    try {
      await backend.accept_submission(b.id, submitter);
      success = "Submission accepted! Bounty settled.";
      await refresh();
    } catch (e) { error = parseError(e); }
    actionLoading = "";
  }

  function openRejectModal(submitter) {
    rejectTarget = submitter;
    rejectReason = "";
  }

  async function doRejectSubmission() {
    if (!rejectTarget) return;
    error = ""; success = ""; actionLoading = "reject";
    try {
      await backend.reject_submission(b.id, rejectTarget, rejectReason);
      success = "Submission rejected.";
      rejectTarget = null;
      rejectReason = "";
      await refresh();
    } catch (e) { error = parseError(e); }
    actionLoading = "";
  }

  // Continuous: pay submission
  let payAmounts = $state({});
  async function doPaySubmission(submitter) {
    error = ""; success = ""; actionLoading = "pay";
    const key = principalToString(submitter);
    const amount = payAmounts[key];
    const e8s = Math.floor((amount || 0) * 1e8);
    if (!amount || amount <= 0 || e8s <= 0) { error = "Enter a valid amount"; actionLoading = ""; return; }
    try {
      await backend.pay_submission(b.id, submitter, BigInt(e8s));
      success = `Paid ${amount} ${TOKENS[tokenKey].symbol}!`;
      await refresh();
    } catch (e) { error = parseError(e); }
    actionLoading = "";
  }

  function getBountyType() {
    if (b.bounty_type?.BestOfPool !== undefined) return "BestOfPool";
    if (b.bounty_type?.FirstAccepted !== undefined) return "FirstAccepted";
    if (b.bounty_type?.Continuous !== undefined) return "Continuous";
    return "";
  }

  let bountyType = $derived(getBountyType());

  // Auto-refresh with adaptive interval (faster during active phases)
  $effect(() => {
    const phase = getPhaseKey(b);
    if (phase === 'Settled' || phase === 'Cancelled') return;
    // Active phases (challenge, BTS) poll faster; idle phases poll slower
    const ms = (phase === 'ChallengeWindow' || phase === 'BtsEvaluation' || phase === 'EvaluatorAcceptance')
      ? 8_000 : 15_000;
    const interval = setInterval(() => {
      if (!document.hidden) refresh();
    }, ms);
    return () => clearInterval(interval);
  });

  const phaseColors = {
    Commit: "var(--cyan)", Reveal: "var(--orange)", ChallengeWindow: "var(--yellow)",
    EvaluatorAcceptance: "var(--purple, #a855f7)", BtsEvaluation: "var(--red)",
    Settled: "var(--green)", Cancelled: "var(--text-muted)",
  };
  const phaseLabels = {
    Commit: "Commit", Reveal: "Reveal", ChallengeWindow: "Challenge",
    EvaluatorAcceptance: "Accepting Judges", BtsEvaluation: "BTS",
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

  let showChallengeConfirm = $state(false);
  let challengeBondAmount = $derived(Number(b.amount) * 10 / 100);

  function requestChallenge() {
    showChallengeConfirm = true;
  }

  async function doChallenge() {
    showChallengeConfirm = false;
    error = ""; success = ""; actionLoading = "challenge";
    try {
      await backend.challenge(b.id);
      success = "Challenge submitted!";
      await refresh();
    } catch (e) { error = parseError(e); }
    actionLoading = "";
  }

  async function doFinalize() {
    error = ""; success = ""; actionLoading = "finalize";
    try {
      await backend.finalize_no_challenge(b.id);
      success = "Bounty finalized!";
      await refresh();
    } catch (e) { error = parseError(e); }
    actionLoading = "";
  }

  async function doAcceptEvaluation() {
    error = ""; success = ""; actionLoading = "acceptEval";
    try {
      await backend.accept_evaluation(b.id);
      success = "Accepted! You are now an evaluator for this bounty.";
      await refresh();
    } catch (e) { error = parseError(e); }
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
    } catch (e) { error = parseError(e); }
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

  <div class="desc">{@html b.description}</div>

  {#if error}<div class="msg error">{error}</div>{/if}
  {#if success}<div class="msg success">{success}</div>{/if}

  <div class="info-grid">
    <div class="info-item">
      <span class="info-label">Creator</span>
      <button class="info-value mono creator-link" onclick={() => onviewprofile?.(principalToString(b.creator))}>
        {displayName(b.creator)}
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
      </button>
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
      {#if autoRevealStatus === "revealing"}
        <div class="auto-reveal-banner">
          <div class="spinner-sm"></div> Revealing your solution...
        </div>
      {/if}
      <div class="submissions-list">
        {#each b.commitments as [sub, commitment]}
          {@const subKey = principalToString(sub)}
          {@const isExpanded = expandedSubmission === subKey}
          {@const solutionParsed = (() => {
            if (!commitment.solution_data?.length) return null;
            const raw = new Uint8Array(commitment.solution_data[0]);
            // Find separator [0,0,0,0] between text and file
            let sepIdx = -1;
            for (let i = 0; i <= raw.length - 4; i++) {
              if (raw[i] === 0 && raw[i+1] === 0 && raw[i+2] === 0 && raw[i+3] === 0) { sepIdx = i; break; }
            }
            if (sepIdx > 0 && sepIdx < raw.length - 4) {
              const text = new TextDecoder().decode(raw.slice(0, sepIdx));
              const fileBytes = raw.slice(sepIdx + 4);
              let fileUrl = null;
              if (fileBytes.length > 0) {
                const mime = fileBytes[0]===0x89 && fileBytes[1]===0x50 ? 'image/png'
                  : fileBytes[0]===0xFF && fileBytes[1]===0xD8 ? 'image/jpeg'
                  : fileBytes[0]===0x47 && fileBytes[1]===0x49 ? 'image/gif'
                  : 'application/octet-stream';
                fileUrl = URL.createObjectURL(new Blob([fileBytes], { type: mime }));
              }
              return { text, fileUrl, fileSize: fileBytes.length };
            }
            // No separator — plain text
            return { text: new TextDecoder().decode(raw), fileUrl: null, fileSize: 0 };
          })()}
          {@const solutionText = solutionParsed?.text || null}
          {@const paidEntry = b.payouts.find(([p]) => principalToString(p) === subKey)}
          <div class="submission-card" class:expanded={isExpanded}>
            <button class="submission-header" onclick={() => expandedSubmission = isExpanded ? null : subKey}>
              <div class="submission-header-left">
                <span class="profile-link mono" role="button" tabindex="0" onclick={(e) => { e.stopPropagation(); onviewprofile?.(subKey); }} onkeydown={(e) => { if (e.key === 'Enter') { e.stopPropagation(); onviewprofile?.(subKey); } }}>{displayName(sub)}</span>
                <span class="status-badge" class:revealed={commitment.revealed} class:committed={!commitment.revealed}>
                  {commitment.revealed ? "Revealed" : "Committed"}
                </span>
                {#if paidEntry}
                  <span class="status-badge paid">Paid {formatTokenAmount(paidEntry[1], tokenKey)} {TOKENS[tokenKey].symbol}</span>
                {/if}
              </div>
              <svg class="chevron" class:open={isExpanded} width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="6 9 12 15 18 9"/></svg>
            </button>

            {#if isExpanded}
              <div class="submission-body">
                {#if solutionParsed && (isCreator || subKey === principalToString(principal))}
                  <div class="solution-content">
                    <span class="solution-label">Solution</span>
                    <pre class="solution-text">{solutionText}</pre>
                    {#if solutionParsed.fileUrl}
                      <div class="solution-attachment">
                        {#if solutionParsed.fileUrl.includes('image') || solutionParsed.fileSize < 5_000_000}
                          <img src={solutionParsed.fileUrl} alt="Attachment" class="solution-img" />
                        {/if}
                        <a href={solutionParsed.fileUrl} download="attachment" class="btn-sm download-btn">
                          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>
                          Download ({(solutionParsed.fileSize / 1024).toFixed(1)} KB)
                        </a>
                      </div>
                    {/if}
                  </div>
                {:else if !commitment.revealed}
                  <p class="solution-pending">Solution not yet revealed.</p>
                {:else if !isCreator && subKey !== principalToString(principal)}
                  <p class="solution-pending">Only the bounty creator can view solution details.</p>
                {/if}

                <div class="submission-meta">
                  <span class="meta-item">Principal: <span class="mono">{subKey}</span></span>
                </div>

                <!-- Creator actions -->
                {#if isCreator && phase === "Commit" && commitment.revealed}
                  <div class="submission-actions">
                    {#if bountyType === "FirstAccepted"}
                      <button class="btn-sm accept" onclick={() => doAcceptSubmission(sub)} disabled={!!actionLoading}>
                        {#if actionLoading === "accept"}<div class="spinner-sm"></div> Accepting...{:else}Accept{/if}
                      </button>
                      <button class="btn-sm reject" onclick={() => openRejectModal(sub)} disabled={!!actionLoading}>Reject</button>
                    {:else if bountyType === "Continuous"}
                      <input type="number" class="pay-input" step="0.01" placeholder={TOKENS[tokenKey].symbol}
                        bind:value={payAmounts[subKey]}
                      />
                      <button class="btn-sm accept" onclick={() => doPaySubmission(sub)} disabled={!!actionLoading}>
                        {#if actionLoading === "pay"}<div class="spinner-sm"></div> Paying...{:else}Pay{/if}
                      </button>
                      <button class="btn-sm reject" onclick={() => openRejectModal(sub)} disabled={!!actionLoading}>Reject</button>
                    {/if}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <!-- Creator info panel (when creator views own bounty) -->
  {#if isCreator && phase === "Commit" && b.commitments.length === 0}
    <div class="section creator-waiting">
      <div class="waiting-icon">
        <svg width="40" height="40" viewBox="0 0 24 24" fill="none" stroke="var(--accent)" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/></svg>
      </div>
      <h3>Waiting for submissions</h3>
      <p class="section-desc">Hunters can see your bounty and submit solutions. You'll be able to review each submission here.</p>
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
            <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(sub))}>{displayName(sub)}</button>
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
            <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(principal))}>{displayName(principal)}</button>
            <span class="score">{score}/100</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  {#if phase === "EvaluatorAcceptance"}
    <div class="section">
      <h3>Judge Acceptance <span class="deadline-tag">{timeLeft(phaseDeadline)}</span></h3>
      <p class="section-desc">Invited evaluators must accept within the deadline. Need at least 3 to proceed.</p>
      <div class="eval-stats">
        <span>Invited: <strong>{b.invited_evaluators.length}</strong></span>
        <span>Accepted: <strong>{b.evaluators.length}</strong></span>
      </div>
      <div class="table">
        {#each b.invited_evaluators as principal}
          <div class="table-row">
            <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(principal))}>{displayName(principal)}</button>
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
      <p class="section-desc">Judges are scoring submissions. {b.evaluator_reports.length}/{b.evaluators.length} reports submitted.</p>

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
                  <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(principal))}>{displayName(principal)}</button>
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

  {#if b.final_scores?.length > 0}
    <div class="section">
      <h3>Final Scores (BTS)</h3>
      {#if b.challenger?.length > 0}
        <div class="challenge-result">
          <span class="challenge-info">Challenged by <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(b.challenger[0]))}>{displayName(b.challenger[0])}</button></span>
        </div>
      {/if}
      <div class="scores-grid">
        {#each [...b.final_scores].sort((a, c) => c[1] - a[1]) as [sub, score]}
          {@const paid = b.payouts.find(([p]) => principalToString(p) === principalToString(sub))}
          <div class="score-card">
            <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(sub))}>{displayName(sub)}</button>
            <span class="final-score" style="color: {scoreColor(score)}">{score.toFixed(1)}<small>/100</small></span>
            {#if paid}
              <span class="score-payout">{formatTokenAmount(paid[1], tokenKey)} {TOKENS[tokenKey].symbol}</span>
            {/if}
          </div>
        {/each}
      </div>
      {#if b.evaluators?.length > 0}
        <div class="eval-summary">{b.evaluator_reports?.length || 0}/{b.evaluators.length} evaluators reported</div>
      {/if}
    </div>
  {/if}

  {#if b.payouts.length > 0 && !(b.final_scores?.length > 0)}
    <div class="section">
      <h3>Payouts</h3>
      <div class="table">
        {#each b.payouts as [principal, amount]}
          <div class="table-row">
            <button class="profile-link mono" onclick={() => onviewprofile?.(principalToString(principal))}>{displayName(principal)}</button>
            <span class="payout">{formatTokenAmount(amount, tokenKey)} {TOKENS[tokenKey].symbol} {#if prices[tokenKey] != null}<span class="detail-usd-sm">{tokenAmountToUsd(amount, tokenKey, prices)}</span>{/if}</span>
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <div class="actions">
    {#if !principal && (phase === "Commit" || phase === "Reveal")}
      <button class="btn-primary register-btn" onclick={() => onregister?.()}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M16 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2"/><circle cx="8.5" cy="7" r="4"/><line x1="20" y1="8" x2="20" y2="14"/><line x1="23" y1="11" x2="17" y2="11"/></svg>
        Sign up to submit a solution
      </button>
    {/if}
    {#if phase === "Commit" && !isCreator && principal}
      <button class="btn-primary submit-btn" onclick={() => showSubmitWizard = true}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
        Submit Solution
      </button>
    {/if}
    {#if phase === "ChallengeWindow" && isSubmitter && !isCreator}
      <button class="btn-danger" onclick={requestChallenge} disabled={!!actionLoading}>
        {#if actionLoading === "challenge"}<div class="spinner-sm"></div> Challenging...{:else}Challenge{/if}
      </button>
    {/if}
    {#if phase === "EvaluatorAcceptance" && principal && b.invited_evaluators?.some(e => principalToString(e) === principalToString(principal))}
      <button class="btn-primary" onclick={doAcceptEvaluation} disabled={!!actionLoading}>
        {#if actionLoading === "acceptEval"}<div class="spinner-sm"></div> Accepting...{:else}Accept as Judge{/if}
      </button>
    {/if}
    <button class="btn-ghost" onclick={refresh}>Refresh</button>
  </div>

  <!-- Comments -->
  <div class="comments-section">
    <h3>Discussion ({comments.length})</h3>
    {#if commentsLoading && comments.length === 0}
      <p class="section-desc">Loading...</p>
    {:else if comments.length === 0}
      <p class="section-desc">No comments yet. Be the first to ask a question or share feedback.</p>
    {:else}
      <div class="comments-list">
        {#each comments as comment}
          <div class="comment">
            <div class="comment-header">
              <button class="comment-author" onclick={() => onviewprofile?.(comment.author)}>
                {displayName(comment.author)}
                {#if principalToString(comment.author) === principalToString(b.creator)}
                  <span class="comment-badge creator">Creator</span>
                {/if}
              </button>
              <span class="comment-time">{commentTimeAgo(comment.created_at)}</span>
            </div>
            <p class="comment-text">{comment.text}</p>
          </div>
        {/each}
      </div>
    {/if}
    {#if principal}
      <div class="comment-input">
        <textarea bind:value={commentText} placeholder="Write a comment..." maxlength="2000" rows="2" onkeydown={(e) => { if (e.key === 'Enter' && !e.shiftKey) { e.preventDefault(); postComment(); } }}></textarea>
        <button class="btn-primary" onclick={postComment} disabled={commentSending || !commentText.trim()}>
          {commentSending ? "..." : "Post"}
        </button>
      </div>
    {:else}
      <p class="section-desc">Log in to join the discussion.</p>
    {/if}
  </div>
</div>

{#if showSubmitWizard}
  <SubmitSolution bounty={b} {backend} onclose={() => showSubmitWizard = false} onsubmitted={() => refresh()} />
{/if}

{#if showChallengeConfirm}
  <div class="reject-overlay" onclick={() => showChallengeConfirm = false}>
    <div class="reject-modal" onclick={(e) => e.stopPropagation()}>
      <h3>Challenge Evaluation</h3>
      <p>This will lock a <strong>10% bond ({(challengeBondAmount / 1e8).toFixed(4)} ICP)</strong> from your balance.</p>
      <p>If the jury agrees with you, you get your bond back + the creator's 8% bond. If not, you lose your bond.</p>
      <div style="display:flex;gap:10px;margin-top:16px;justify-content:flex-end">
        <button class="btn-ghost" onclick={() => showChallengeConfirm = false} disabled={actionLoading === "challenge"}>Cancel</button>
        <button class="btn-danger" onclick={doChallenge} disabled={actionLoading === "challenge"}>
          {actionLoading === "challenge" ? "Challenging..." : "Yes, Challenge"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if rejectTarget}
  <div class="reject-overlay" onclick={() => rejectTarget = null}>
    <div class="reject-modal" onclick={(e) => e.stopPropagation()}>
      <h3>Reject Submission</h3>
      <p class="reject-sub">from {displayName(rejectTarget)}</p>
      <label class="reject-label">
        Reason (will be sent to submitter)
        <textarea bind:value={rejectReason} placeholder="Explain why this submission was rejected..." rows="3" maxlength="500"></textarea>
      </label>
      <div class="reject-actions">
        <button class="btn-ghost" onclick={() => rejectTarget = null}>Cancel</button>
        <button class="btn-sm reject" onclick={doRejectSubmission} disabled={actionLoading === "reject"}>
          {actionLoading === "reject" ? "Rejecting..." : "Reject Submission"}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .comments-section { margin-top: 24px; padding-top: 20px; border-top: 1px solid rgba(255,255,255,0.06); }
  .comments-section h3 { font-size: 0.95rem; margin-bottom: 12px; }
  .comments-list { display: flex; flex-direction: column; gap: 10px; margin-bottom: 14px; max-height: 400px; overflow-y: auto; }
  .comment { padding: 10px 14px; background: rgba(255,255,255,0.03); border-radius: 8px; border: 1px solid rgba(255,255,255,0.05); }
  .comment-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 4px; }
  .comment-author { background: none; border: none; color: var(--accent); font-size: 0.78rem; font-weight: 600; cursor: pointer; padding: 0; display: flex; align-items: center; gap: 6px; }
  .comment-author:hover { text-decoration: underline; }
  .comment-badge { font-size: 0.65rem; padding: 1px 6px; border-radius: 4px; font-weight: 500; }
  .comment-badge.creator { background: rgba(232,185,49,0.15); color: var(--accent); }
  .comment-time { font-size: 0.72rem; color: rgba(255,255,255,0.35); }
  .comment-text { font-size: 0.82rem; color: rgba(255,255,255,0.8); line-height: 1.45; white-space: pre-wrap; word-break: break-word; }
  .comment-input { display: flex; gap: 8px; align-items: flex-end; }
  .comment-input textarea { flex: 1; background: rgba(255,255,255,0.04); border: 1px solid rgba(255,255,255,0.1); border-radius: 8px; padding: 8px 12px; color: #fff; font-size: 0.82rem; resize: none; font-family: inherit; }
  .comment-input textarea:focus { outline: none; border-color: var(--accent); }
  .comment-input .btn-primary { padding: 8px 16px; font-size: 0.8rem; white-space: nowrap; }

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

  .creator-link {
    background: none; border: none; cursor: pointer;
    color: var(--accent); display: inline-flex; align-items: center; gap: 5px;
    padding: 0; font-family: inherit; font-size: 14px; font-weight: 500;
    transition: opacity 0.15s;
  }
  .creator-link:hover { opacity: 0.8; text-decoration: underline; }
  .creator-link svg { opacity: 0.6; }

  .profile-link {
    background: none; border: none; cursor: pointer;
    color: var(--text); padding: 0; font-family: inherit; font-size: inherit;
    transition: color 0.15s;
  }
  .profile-link:hover { color: var(--accent); text-decoration: underline; }

  .register-btn {
    background: linear-gradient(135deg, var(--accent), #d4a017) !important;
    color: #000 !important; font-weight: 600 !important;
    display: inline-flex; align-items: center; gap: 8px;
  }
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

  /* ── Submission cards ── */
  .submissions-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .submission-card {
    background: var(--bg);
    border: 1px solid rgba(232,185,49,0.08);
    border-radius: var(--radius);
    overflow: hidden;
    transition: border-color 0.15s;
  }
  .submission-card:hover { border-color: rgba(232,185,49,0.2); }
  .submission-card.expanded { border-color: rgba(232,185,49,0.25); }

  .submission-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    padding: 12px 14px;
    background: none;
    border: none;
    color: var(--text);
    cursor: pointer;
    text-align: left;
  }
  .submission-header:hover { background: rgba(232,185,49,0.03); }

  .submission-header-left {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .chevron {
    transition: transform 0.2s;
    color: var(--text-muted);
    flex-shrink: 0;
  }
  .chevron.open { transform: rotate(180deg); }

  .status-badge {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 10px;
  }
  .status-badge.revealed { background: rgba(52,199,89,0.12); color: var(--green); }
  .status-badge.committed { background: rgba(232,185,49,0.1); color: var(--accent); }
  .status-badge.paid { background: rgba(52,199,89,0.12); color: var(--green); }

  .submission-body {
    padding: 0 14px 14px;
    border-top: 1px solid rgba(232,185,49,0.06);
  }

  .solution-content {
    margin-top: 12px;
  }
  .solution-label {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.4px;
    display: block;
    margin-bottom: 6px;
  }
  .solution-text {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 12px;
    font-size: 13px;
    line-height: 1.5;
    color: var(--text);
    white-space: pre-wrap;
    word-break: break-word;
    max-height: 300px;
    overflow-y: auto;
  }
  .solution-attachment { margin-top: 0.5rem; }
  .solution-img { max-width: 100%; max-height: 400px; border-radius: var(--radius); border: 1px solid var(--border); }
  .download-btn {
    display: inline-flex; align-items: center; gap: 0.3rem; margin-top: 0.4rem;
    color: var(--accent); text-decoration: none; font-size: 0.78rem;
  }
  .download-btn:hover { text-decoration: underline; }
  .solution-pending {
    font-size: 13px;
    color: var(--text-muted);
    font-style: italic;
    margin-top: 10px;
  }

  .submission-meta {
    margin-top: 10px;
    font-size: 12px;
    color: var(--text-dim);
  }
  .meta-item { display: block; margin-bottom: 2px; }

  .submission-actions {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid rgba(232,185,49,0.06);
  }

  /* Creator waiting state */
  .creator-waiting {
    text-align: center;
    padding: 32px 20px;
    background: rgba(232,185,49,0.02);
    border: 1px dashed rgba(232,185,49,0.15);
    border-radius: var(--radius-lg);
  }
  .waiting-icon { margin-bottom: 12px; }
  .creator-waiting h3 { font-size: 16px; color: var(--text); margin-bottom: 6px; }

  .reject-overlay {
    position: fixed; inset: 0; background: rgba(0,0,0,0.6); z-index: 1000;
    display: flex; align-items: center; justify-content: center;
  }
  .reject-modal {
    background: var(--bg-card); border: 1px solid rgba(232,185,49,0.15);
    border-radius: var(--radius-lg); padding: 1.5rem; width: min(420px, 90vw);
  }
  .reject-modal h3 { font-size: 1.1rem; margin-bottom: 0.25rem; }
  .reject-sub { font-size: 0.8rem; color: var(--text-muted); margin-bottom: 1rem; }
  .reject-label { display: block; font-size: 0.82rem; color: var(--text-dim); margin-bottom: 0.3rem; }
  .reject-label textarea {
    width: 100%; margin-top: 0.4rem; background: var(--bg); border: 1px solid rgba(232,185,49,0.1);
    border-radius: var(--radius); padding: 0.6rem; color: var(--text); font-size: 0.85rem;
    font-family: inherit; resize: vertical;
  }
  .reject-label textarea:focus { outline: none; border-color: var(--accent); }
  .reject-actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }

  /* BTS Results */
  .challenge-result { margin-bottom: 0.75rem; display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .challenge-info { font-size: 0.82rem; color: var(--text-dim); }
  .verdict {
    font-size: 0.75rem; font-weight: 600; padding: 0.2rem 0.6rem; border-radius: 999px;
  }
  .verdict.proposer-won { background: rgba(34,197,94,0.1); color: #22c55e; }
  .verdict.challenger-won { background: rgba(239,68,68,0.1); color: #ef4444; }
  .scores-grid { display: flex; flex-direction: column; gap: 0.4rem; }
  .score-card {
    display: flex; align-items: center; gap: 0.75rem;
    padding: 0.5rem 0.75rem; background: rgba(232,185,49,0.03);
    border: 1px solid rgba(232,185,49,0.08); border-radius: var(--radius);
  }
  .score-card .mono { flex: 1; font-size: 0.8rem; }
  .final-score { font-size: 1rem; font-weight: 700; }
  .final-score small { font-size: 0.7rem; opacity: 0.5; }
  .score-payout { font-size: 0.78rem; color: var(--accent); font-weight: 500; }
  .eval-summary { font-size: 0.75rem; color: var(--text-muted); margin-top: 0.5rem; }

  .auto-reveal-banner {
    display: flex; align-items: center; gap: 0.5rem;
    padding: 0.5rem 0.75rem; margin-bottom: 0.5rem;
    background: rgba(232,185,49,0.08); border: 1px solid rgba(232,185,49,0.15);
    border-radius: var(--radius); font-size: 0.82rem; color: var(--accent);
  }
  .spinner-sm {
    display: inline-block; vertical-align: middle;
    width: 14px; height: 14px; border: 2px solid rgba(232,185,49,0.2);
    border-top-color: var(--accent); border-radius: 50%;
    animation: spin 0.6s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
</style>
