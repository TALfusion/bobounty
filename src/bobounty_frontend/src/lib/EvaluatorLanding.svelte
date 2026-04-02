<script>
  import { CATEGORIES } from '$lib/create-bounty/bounty-utils.js';

  let { backend, principal, onback, ongotodashboard } = $props();

  let registering = $state(false);
  let status = $state("");
  let statusType = $state("");
  let registeredAny = $state(false);
  let expandedCat = $state(null);
  let showSuggest = $state(false);
  let suggestText = $state("");
  let suggestSending = $state(false);

  let selectedCats = $state(new Set());

  function toggleCat(name) {
    const next = new Set(selectedCats);
    if (next.has(name)) next.delete(name);
    else next.add(name);
    selectedCats = next;
  }

  let suggestType = $state("category"); // "category" | "subcategory"

  async function submitSuggestion() {
    if (!suggestText.trim()) return;
    suggestSending = true;
    try {
      await backend.submit_suggestion(suggestType, suggestText.trim());
      toast("Suggestion sent! We'll review it.", "success");
      suggestText = "";
      showSuggest = false;
    } catch (e) { toast(e.message || "Failed to send", "error"); }
    suggestSending = false;
  }

  function toast(msg, type) {
    status = msg; statusType = type;
    setTimeout(() => { status = ""; }, 3000);
  }

  async function registerAll() {
    if (selectedCats.size === 0) return;
    registering = true;
    let success = 0;
    for (const cat of selectedCats) {
      try { await backend.register_as_evaluator(cat); success++; } catch {}
    }
    if (success > 0) {
      registeredAny = true;
      toast(`Registered in ${success} categor${success === 1 ? 'y' : 'ies'}`, "success");
    } else {
      toast("Already registered", "error");
    }
    registering = false;
  }
</script>

<div class="landing">
  {#if status}
    <div class="toast" class:ok={statusType === "success"} class:err={statusType === "error"}>{status}</div>
  {/if}

  <button class="back" onclick={onback}>
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M19 12H5M12 19l-7-7 7-7"/></svg>
    Back
  </button>

  <!-- ====== HERO ====== -->
  <section class="hero">
    <div class="hero-tag">Truth Market Protocol</div>
    <h1>The Decentralized Jury</h1>
    <p class="hero-p">When bounty creators and submitters disagree, <strong>you</strong> decide. Score submissions using Schelling Point consensus. Earn ICP for honest evaluation. No trust required — just math.</p>
    <a href="#register" class="hero-cta">
      Start evaluating
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M7 17l9.2-9.2M17 17V7.8H7.8"/></svg>
    </a>
  </section>

  <!-- ====== HOW IT WORKS — TIMELINE ====== -->
  <section class="timeline-section">
    <h2>How disputes get resolved</h2>
    <div class="timeline">
      <div class="tl-item">
        <div class="tl-dot"></div>
        <div class="tl-content">
          <div class="tl-num">1</div>
          <h3>Dispute triggered</h3>
          <p>A submitter challenges the creator's proposed scores by posting a 10% bond. The proposed evaluation is frozen.</p>
        </div>
      </div>
      <div class="tl-item">
        <div class="tl-dot"></div>
        <div class="tl-content">
          <div class="tl-num">2</div>
          <h3>Evaluators selected</h3>
          <p>The canister calls <code>raw_rand()</code> (on-chain VRF) to randomly select evaluators from the category pool. No one can predict or manipulate the selection.</p>
        </div>
      </div>
      <div class="tl-item">
        <div class="tl-dot"></div>
        <div class="tl-content">
          <div class="tl-num">3</div>
          <h3>Accept & bond</h3>
          <p>Selected evaluators have 4 hours to accept and lock a 5% bond. Minimum 3 evaluators required to proceed.</p>
        </div>
      </div>
      <div class="tl-item">
        <div class="tl-dot"></div>
        <div class="tl-content">
          <div class="tl-num">4</div>
          <h3>Score submissions</h3>
          <p>Each evaluator independently scores every submission 0-100. No communication — everyone converges on the natural <strong>Schelling focal point</strong>.</p>
        </div>
      </div>
      <div class="tl-item">
        <div class="tl-dot"></div>
        <div class="tl-content">
          <div class="tl-num">5</div>
          <h3>Consensus & payout</h3>
          <p>The focal score is the median. Evaluators close to it earn more. Final scores are weighted by reputation. Bonds and bounty are redistributed.</p>
        </div>
      </div>
    </div>
  </section>

  <!-- ====== THE MATH ====== -->
  <section class="math-section">
    <div class="math-card">
      <div class="math-left">
        <h2>Schelling Point Consensus</h2>
        <p>Each evaluator is incentivized to report their <em>true</em> assessment — because that's what rational others will converge on. Lying is punished by the math, not by moderators.</p>
        <div class="math-points">
          <div class="mp"><span class="mp-icon">S<sub>i</sub></span> Your Schelling score — how close you are to the consensus focal point</div>
          <div class="mp"><span class="mp-icon">m<sub>i</sub></span> Your reputation multiplier (0-3) — built over time through honest work</div>
          <div class="mp"><span class="mp-icon">w<sub>i</sub></span> Your weight = m<sub>i</sub> x S<sub>i</sub> — higher weight = more influence on final scores</div>
        </div>
      </div>
      <div class="math-right">
        <div class="formula-card">
          <div class="fc-row"><span class="fc-label">Focal point</span><span class="fc-val">median&#8321; &#123; s&#8321;,&#11388; &#125;</span></div>
          <div class="fc-divider"></div>
          <div class="fc-row"><span class="fc-label">Evaluator score</span><span class="fc-val">S&#8305; = &#931;&#11388; (1 - |s&#8305;,&#11388; - focal&#11388;| / 100)</span></div>
          <div class="fc-divider"></div>
          <div class="fc-row"><span class="fc-label">Final score</span><span class="fc-val hl">final&#11388; = &#931; w&#8305; s&#8305;,&#11388; / &#931; w&#8305;</span></div>
        </div>
        <p class="formula-note">Proposer is correct if MAD between proposed and final scores &#8804; 5 points</p>
      </div>
    </div>
  </section>

  <!-- ====== NUMBERS ====== -->
  <section class="nums-section">
    <div class="num"><span class="num-val">8%</span><span class="num-lbl">Proposer bond</span></div>
    <div class="num-sep"></div>
    <div class="num"><span class="num-val">10%</span><span class="num-lbl">Challenger bond</span></div>
    <div class="num-sep"></div>
    <div class="num"><span class="num-val">5%</span><span class="num-lbl">Evaluator bond</span></div>
    <div class="num-sep"></div>
    <div class="num"><span class="num-val">24h</span><span class="num-lbl">Challenge window</span></div>
    <div class="num-sep"></div>
    <div class="num"><span class="num-val">0.8</span><span class="num-lbl">Starting reputation</span></div>
  </section>

  <!-- ====== INCENTIVES ====== -->
  <section class="incentives">
    <h2>Why honest evaluation pays</h2>
    <div class="inc-grid">
      <div class="inc-card">
        <div class="inc-icon green">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M22 11.08V12a10 10 0 11-5.93-9.14"/><path d="M22 4L12 14.01l-3-3"/></svg>
        </div>
        <h3>Proposer correct</h3>
        <p>Gets own 8% bond back + full 10% challenger bond. Honest creators are rewarded for accurate scoring.</p>
      </div>
      <div class="inc-card">
        <div class="inc-icon amber">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M13 10V3L4 14h7v7l9-11h-7z"/></svg>
        </div>
        <h3>Challenger correct</h3>
        <p>Receives 100% of the proposer's bond + own bond back. Unfair scoring gets punished.</p>
      </div>
      <div class="inc-card">
        <div class="inc-icon purple">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 2L2 7l10 5 10-5-10-5z"/><path d="M2 17l10 5 10-5"/><path d="M2 12l10 5 10-5"/></svg>
        </div>
        <h3>Evaluator rewards</h3>
        <p>Closer to the Schelling focal point = higher S<sub>i</sub> = more weight = bigger share of rewards. Reputation compounds over time.</p>
      </div>
    </div>
  </section>

  <!-- ====== REPUTATION ====== -->
  <section class="rep-section">
    <div class="rep-card">
      <h2>Reputation system</h2>
      <p>Per-category multiplier <strong>m &#8712; [0, 3]</strong>. Built through consistent honest evaluation.</p>
      <div class="rep-formula">
        <code>m_new = m_old &#215; 0.95 + 0.15 &#215; (Si - Savg) / (Smax - Savg)</code>
      </div>
      <div class="rep-details">
        <div class="rd"><span class="rd-dot start"></span> Starts at 0.8</div>
        <div class="rd"><span class="rd-dot decay"></span> Decays 2% per 30 days of inactivity</div>
        <div class="rd"><span class="rd-dot max"></span> Capped at 3.0 — earned through sustained accuracy</div>
        <div class="rd"><span class="rd-dot zero"></span> Even at 0.0 you can still be selected — rebuild by evaluating honestly</div>
      </div>
    </div>
  </section>

  <!-- ====== REGISTER ====== -->
  <section class="register" id="register">
    <h2>Choose your categories</h2>
    <p class="reg-sub">Reputation is maintained per category. Pick areas where you have real expertise. Click a category to see subcategories.</p>

    <div class="cat-list">
      {#each CATEGORIES as cat}
        <div class="cat-group" class:expanded={expandedCat === cat.value}>
          <button class="cat-header" onclick={() => expandedCat = expandedCat === cat.value ? null : cat.value}>
            <span class="cat-label">{cat.label}</span>
            <span class="cat-count">
              {#if cat.subs}
                {@const selected = cat.subs.filter(s => selectedCats.has(s.value)).length}
                {#if selected > 0}<span class="cat-selected">{selected}</span>{/if}
              {/if}
            </span>
            <svg class="cat-chevron" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5"><path d="M6 9l6 6 6-6"/></svg>
          </button>
          {#if expandedCat === cat.value && cat.subs}
            <div class="sub-grid">
              {#each cat.subs as sub}
                <button class="sub-item" class:on={selectedCats.has(sub.value)} onclick={() => toggleCat(sub.value)}>
                  <div class="sub-check" class:checked={selectedCats.has(sub.value)}>
                    {#if selectedCats.has(sub.value)}<svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><path d="M20 6L9 17l-5-5"/></svg>{/if}
                  </div>
                  <span>{sub.label}</span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      {/each}
    </div>

    {#if selectedCats.size > 0}
      <div class="selected-tags">
        {#each [...selectedCats] as val}
          <span class="sel-tag">
            {val}
            <button class="sel-remove" onclick={() => toggleCat(val)}>
              <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><path d="M18 6L6 18M6 6l12 12"/></svg>
            </button>
          </span>
        {/each}
      </div>
    {/if}

    <div class="suggest-row">
      <span class="suggest-label">Don't see your area?</span>
      {#if !showSuggest}
        <button class="suggest-btn" onclick={() => showSuggest = true}>Suggest a category</button>
      {:else}
        <div class="suggest-form">
          <div class="suggest-type-row">
            <button class="stype" class:active={suggestType === "category"} onclick={() => suggestType = "category"}>Category</button>
            <button class="stype" class:active={suggestType === "subcategory"} onclick={() => suggestType = "subcategory"}>Subcategory</button>
          </div>
          <div class="suggest-input-row">
            <input type="text" bind:value={suggestText} placeholder={suggestType === "category" ? "e.g. Audio Engineering" : "e.g. Blender 3D (under Design)"} maxlength="100" onkeydown={(e) => e.key === "Enter" && submitSuggestion()} />
            <button class="suggest-send" onclick={submitSuggestion} disabled={!suggestText.trim() || suggestSending}>
              {suggestSending ? "..." : "Send"}
            </button>
          </div>
        </div>
      {/if}
    </div>

    {#if registeredAny}
      <div class="done-banner">
        <div class="done-text">
          <strong>You're in.</strong>
          <span>Head to your dashboard to manage categories and see incoming evaluations.</span>
        </div>
        <button class="done-btn" onclick={ongotodashboard}>Open Dashboard</button>
      </div>
    {:else}
      <button class="reg-btn" onclick={registerAll} disabled={registering || selectedCats.size === 0}>
        {registering ? "Registering..." : `Register in ${selectedCats.size} categor${selectedCats.size === 1 ? 'y' : 'ies'}`}
      </button>
    {/if}
  </section>

  <!-- ====== FAQ ====== -->
  <section class="faq-section">
    <h2>Questions</h2>
    {#each [
      ["Do I need ICP to register?", "No. Registration is free. You only need ICP when you accept a specific evaluation — the 5% bond. It's returned on honest evaluation."],
      ["Can I lose money?", "Only if you evaluate dishonestly. If your scores consistently diverge from the Schelling focal point, you lose your bond and reputation drops. Honest evaluators always profit."],
      ["What's a Schelling focal point?", "The natural convergence point that rational evaluators independently arrive at. For most subjective work, honest assessment IS the focal point — people's genuine opinions tend to cluster."],
      ["How is selection random?", "The canister calls raw_rand() — Internet Computer's verifiable random function. The randomness comes from the subnet's threshold BLS signature. No one, including node operators, can predict or influence it."],
      ["What if not enough evaluators accept?", "If fewer than 3 evaluators accept within 4 hours, the creator's original proposal is automatically accepted and all bonds are returned."],
    ] as [q, a]}
      <details class="faq">
        <summary>{q}</summary>
        <p>{a}</p>
      </details>
    {/each}
  </section>
</div>

<style>
  .landing { max-width: 780px; margin: 0 auto; padding-bottom: 60px; }

  /* Toast */
  .toast {
    position: fixed; top: 72px; left: 50%; transform: translateX(-50%);
    padding: 10px 20px; border-radius: 10px; font-size: 0.82rem; font-weight: 500;
    z-index: 300; animation: fadeDown 0.25s ease;
    box-shadow: 0 8px 24px rgba(0,0,0,0.4);
  }
  .toast.ok { background: rgba(34,197,94,0.12); color: #4ade80; border: 1px solid rgba(34,197,94,0.2); }
  .toast.err { background: rgba(239,68,68,0.12); color: #f87171; border: 1px solid rgba(239,68,68,0.2); }
  @keyframes fadeDown { from { opacity: 0; transform: translateX(-50%) translateY(-8px); } }

  .back {
    display: inline-flex; align-items: center; gap: 6px;
    background: none; color: var(--text-muted); font-size: 0.8rem;
    margin-bottom: 16px; transition: color 0.15s;
  }
  .back:hover { color: var(--text); }

  /* ====== HERO ====== */
  .hero { text-align: center; padding: 36px 0 52px; }
  .hero-tag {
    display: inline-block; font-size: 0.68rem; font-weight: 700;
    text-transform: uppercase; letter-spacing: 0.14em;
    color: var(--accent); background: rgba(245,158,11,0.06);
    border: 1px solid rgba(245,158,11,0.12);
    padding: 5px 14px; border-radius: 20px; margin-bottom: 20px;
  }
  .hero h1 {
    font-size: 2.8rem; font-weight: 800; letter-spacing: -0.045em;
    line-height: 1.1; margin-bottom: 18px;
  }
  .hero-p {
    font-size: 1.08rem; color: var(--text-dim); line-height: 1.7;
    max-width: 540px; margin: 0 auto 28px;
  }
  .hero-p strong { color: var(--text); }
  .hero-cta {
    display: inline-flex; align-items: center; gap: 8px;
    background: var(--text); color: var(--bg); padding: 13px 28px;
    border-radius: 10px; font-size: 0.92rem; font-weight: 700;
    transition: all 0.2s; text-decoration: none;
  }
  .hero-cta:hover { opacity: 0.85; transform: translateY(-1px); }

  /* ====== TIMELINE ====== */
  .timeline-section { margin-bottom: 56px; }
  .timeline-section h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 24px; letter-spacing: -0.02em; }

  .timeline { position: relative; padding-left: 28px; }
  .timeline::before {
    content: ''; position: absolute; left: 7px; top: 8px; bottom: 8px;
    width: 2px; background: var(--border);
  }

  .tl-item { position: relative; margin-bottom: 24px; }
  .tl-item:last-child { margin-bottom: 0; }
  .tl-dot {
    position: absolute; left: -28px; top: 6px;
    width: 16px; height: 16px; border-radius: 50%;
    background: var(--bg-card); border: 2px solid var(--accent);
  }
  .tl-item:last-child .tl-dot { border-color: var(--green, #22c55e); }

  .tl-content {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 12px; padding: 18px 20px; position: relative;
  }
  .tl-num {
    position: absolute; top: 14px; right: 16px;
    font-size: 2rem; font-weight: 800; color: rgba(255,255,255,0.03); line-height: 1;
  }
  .tl-content h3 { font-size: 0.92rem; font-weight: 600; margin-bottom: 4px; }
  .tl-content p { font-size: 0.82rem; color: var(--text-dim); line-height: 1.55; }
  .tl-content code {
    font-size: 0.78rem; background: rgba(245,158,11,0.06);
    padding: 1px 6px; border-radius: 4px; color: var(--accent);
  }

  /* ====== MATH ====== */
  .math-section { margin-bottom: 56px; }
  .math-card {
    display: flex; gap: 28px; align-items: flex-start;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 16px; padding: 32px;
  }
  .math-left { flex: 1; }
  .math-left h2 { font-size: 1.15rem; font-weight: 700; margin-bottom: 10px; }
  .math-left > p { font-size: 0.86rem; color: var(--text-dim); line-height: 1.6; margin-bottom: 20px; }
  .math-left em { color: var(--text); font-style: normal; font-weight: 600; }

  .math-points { display: flex; flex-direction: column; gap: 12px; }
  .mp {
    display: flex; align-items: flex-start; gap: 12px;
    font-size: 0.82rem; color: var(--text-dim); line-height: 1.4;
  }
  .mp-icon {
    display: inline-flex; align-items: center; justify-content: center;
    min-width: 32px; height: 26px; background: rgba(245,158,11,0.06);
    border-radius: 6px; font-family: Georgia, serif; font-size: 0.78rem;
    font-style: italic; color: var(--accent); flex-shrink: 0;
  }

  .math-right { width: 280px; flex-shrink: 0; }
  .formula-card {
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: 12px; padding: 18px; font-family: Georgia, serif;
  }
  .fc-row { display: flex; justify-content: space-between; align-items: center; padding: 8px 0; }
  .fc-label { font-size: 0.72rem; color: var(--text-muted); font-family: inherit; }
  .fc-val { font-size: 0.8rem; color: var(--text-dim); font-style: italic; }
  .fc-val.hl { color: var(--accent); font-weight: 600; }
  .fc-divider { height: 1px; background: var(--border); }
  .formula-note { font-size: 0.7rem; color: var(--text-muted); margin-top: 10px; text-align: center; }

  /* ====== NUMBERS ====== */
  .nums-section {
    display: flex; align-items: center; justify-content: center;
    gap: 0; margin-bottom: 56px;
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 14px; padding: 24px 0;
  }
  .num { flex: 1; text-align: center; display: flex; flex-direction: column; gap: 2px; }
  .num-val { font-size: 1.5rem; font-weight: 800; letter-spacing: -0.02em; }
  .num-lbl { font-size: 0.68rem; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.04em; }
  .num-sep { width: 1px; height: 36px; background: var(--border); }

  /* ====== INCENTIVES ====== */
  .incentives { margin-bottom: 56px; }
  .incentives h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 20px; letter-spacing: -0.02em; }
  .inc-grid { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; }
  .inc-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 14px; padding: 22px; transition: border-color 0.2s;
  }
  .inc-card:hover { border-color: rgba(255,255,255,0.08); }
  .inc-icon {
    width: 40px; height: 40px; border-radius: 11px;
    display: flex; align-items: center; justify-content: center;
    margin-bottom: 14px;
  }
  .inc-icon.green { background: rgba(34,197,94,0.08); color: #22c55e; }
  .inc-icon.amber { background: rgba(245,158,11,0.08); color: #f59e0b; }
  .inc-icon.purple { background: rgba(168,85,247,0.08); color: #a855f7; }
  .inc-card h3 { font-size: 0.9rem; font-weight: 600; margin-bottom: 6px; }
  .inc-card p { font-size: 0.78rem; color: var(--text-muted); line-height: 1.5; }

  /* ====== REPUTATION ====== */
  .rep-section { margin-bottom: 56px; }
  .rep-card {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 16px; padding: 28px 32px;
  }
  .rep-card h2 { font-size: 1.1rem; font-weight: 700; margin-bottom: 8px; }
  .rep-card > p { font-size: 0.86rem; color: var(--text-dim); margin-bottom: 16px; }
  .rep-card strong { color: var(--text); }
  .rep-formula {
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: 10px; padding: 14px 18px; margin-bottom: 18px;
    font-family: Georgia, serif; overflow-x: auto;
  }
  .rep-formula code { font-size: 0.85rem; color: var(--text-dim); font-style: italic; white-space: nowrap; }
  .rep-details { display: flex; flex-direction: column; gap: 8px; }
  .rd { display: flex; align-items: center; gap: 10px; font-size: 0.8rem; color: var(--text-dim); }
  .rd-dot { width: 8px; height: 8px; border-radius: 50%; flex-shrink: 0; }
  .rd-dot.start { background: var(--accent); }
  .rd-dot.decay { background: var(--text-muted); }
  .rd-dot.max { background: #22c55e; }
  .rd-dot.zero { background: var(--red, #ef4444); }

  /* ====== REGISTER ====== */
  .register { text-align: center; margin-bottom: 56px; }
  .register h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 8px; }
  .reg-sub { font-size: 0.86rem; color: var(--text-muted); margin-bottom: 24px; }

  .cat-list { display: flex; flex-direction: column; gap: 4px; margin-bottom: 16px; text-align: left; }

  .cat-group {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 10px; overflow: hidden; transition: border-color 0.15s;
  }
  .cat-group.expanded { border-color: rgba(245,158,11,0.2); }

  .cat-header {
    display: flex; align-items: center; gap: 10px;
    width: 100%; padding: 14px 16px; cursor: pointer;
    background: none; text-align: left; transition: all 0.15s;
  }
  .cat-header:hover { background: rgba(255,255,255,0.02); }

  .cat-label { flex: 1; font-size: 0.88rem; font-weight: 600; }
  .cat-count { display: flex; align-items: center; gap: 6px; }
  .cat-selected {
    font-size: 0.68rem; font-weight: 700; background: var(--accent);
    color: #000; padding: 1px 7px; border-radius: 8px; min-width: 18px; text-align: center;
  }
  .cat-chevron { color: var(--text-muted); transition: transform 0.2s; flex-shrink: 0; }
  .cat-group.expanded .cat-chevron { transform: rotate(180deg); }

  .sub-grid {
    display: grid; grid-template-columns: repeat(2, 1fr); gap: 4px;
    padding: 0 12px 12px;
  }

  .sub-item {
    display: flex; align-items: center; gap: 8px;
    padding: 9px 12px; border-radius: 8px; cursor: pointer;
    background: rgba(255,255,255,0.02); border: 1px solid transparent;
    font-size: 0.8rem; color: var(--text-dim); transition: all 0.12s;
    text-align: left;
  }
  .sub-item:hover { background: rgba(255,255,255,0.04); }
  .sub-item.on { border-color: var(--accent); background: rgba(245,158,11,0.04); color: var(--text); }

  .sub-check {
    width: 16px; height: 16px; border-radius: 4px;
    border: 1.5px solid var(--border); flex-shrink: 0;
    display: flex; align-items: center; justify-content: center;
    transition: all 0.12s;
  }
  .sub-check.checked { background: var(--accent); border-color: var(--accent); color: #000; }

  .selected-tags { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 16px; justify-content: center; }
  .sel-tag {
    display: inline-flex; align-items: center; gap: 5px;
    background: rgba(245,158,11,0.08); border: 1px solid rgba(245,158,11,0.15);
    border-radius: 8px; padding: 5px 10px; font-size: 0.75rem; color: var(--accent); font-weight: 500;
  }
  .sel-remove { background: none; color: var(--accent); padding: 0; opacity: 0.6; transition: opacity 0.1s; }
  .sel-remove:hover { opacity: 1; }

  .suggest-row {
    display: flex; align-items: center; justify-content: center; gap: 8px;
    margin-bottom: 20px; flex-wrap: wrap;
  }
  .suggest-label { font-size: 0.78rem; color: var(--text-muted); }
  .suggest-btn {
    background: none; color: var(--accent); font-size: 0.78rem;
    font-weight: 500; padding: 0; text-decoration: underline;
    text-underline-offset: 2px; transition: opacity 0.15s;
  }
  .suggest-btn:hover { opacity: 0.8; }
  .suggest-form { display: flex; flex-direction: column; gap: 8px; width: 100%; max-width: 400px; }
  .suggest-type-row { display: flex; gap: 4px; }
  .stype {
    flex: 1; padding: 6px 0; border-radius: 6px; font-size: 0.75rem; font-weight: 500;
    background: rgba(255,255,255,0.03); border: 1px solid var(--border);
    color: var(--text-muted); transition: all 0.12s; text-align: center;
  }
  .stype.active { background: rgba(245,158,11,0.08); border-color: var(--accent); color: var(--accent); font-weight: 600; }
  .suggest-input-row { display: flex; gap: 6px; }
  .suggest-form input {
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: 8px; padding: 7px 12px; color: var(--text);
    font-size: 0.8rem; width: 200px; transition: border-color 0.15s;
  }
  .suggest-form input:focus { border-color: var(--accent); outline: none; }
  .suggest-form input::placeholder { color: var(--text-muted); }
  .suggest-send {
    background: var(--accent); color: #000; padding: 7px 14px;
    border-radius: 8px; font-size: 0.78rem; font-weight: 600;
    transition: opacity 0.15s;
  }
  .suggest-send:hover:not(:disabled) { opacity: 0.85; }
  .suggest-send:disabled { opacity: 0.4; }

  .reg-btn {
    display: inline-flex; align-items: center; gap: 8px;
    background: var(--text); color: var(--bg); padding: 14px 32px;
    border-radius: 10px; font-size: 0.95rem; font-weight: 700;
    transition: all 0.2s;
  }
  .reg-btn:hover:not(:disabled) { opacity: 0.85; transform: translateY(-1px); }
  .reg-btn:disabled { opacity: 0.3; cursor: not-allowed; }

  .done-banner {
    display: flex; align-items: center; gap: 16px; text-align: left;
    background: rgba(34,197,94,0.06); border: 1px solid rgba(34,197,94,0.12);
    border-radius: 12px; padding: 18px 22px; max-width: 520px; margin: 0 auto;
  }
  .done-text { flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .done-text strong { font-size: 0.88rem; color: #4ade80; }
  .done-text span { font-size: 0.78rem; color: var(--text-muted); }
  .done-btn {
    background: #22c55e; color: #000; padding: 9px 18px;
    border-radius: 8px; font-size: 0.82rem; font-weight: 700;
    white-space: nowrap; transition: all 0.15s;
  }
  .done-btn:hover { background: #4ade80; }

  /* ====== FAQ ====== */
  .faq-section { margin-bottom: 40px; }
  .faq-section h2 { font-size: 1.3rem; font-weight: 700; margin-bottom: 16px; }
  .faq {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 10px; margin-bottom: 4px; overflow: hidden;
  }
  .faq summary {
    padding: 14px 18px; cursor: pointer; font-size: 0.86rem;
    font-weight: 500; color: var(--text); list-style: none;
    transition: color 0.15s;
  }
  .faq summary::-webkit-details-marker { display: none; }
  .faq summary::marker { content: ""; }
  .faq summary:hover { color: var(--accent); }
  .faq[open] summary { color: var(--accent); }
  .faq p { padding: 0 18px 16px; font-size: 0.82rem; color: var(--text-dim); line-height: 1.6; }

  @media (max-width: 700px) {
    .hero h1 { font-size: 2rem; }
    .math-card { flex-direction: column; }
    .math-right { width: 100%; }
    .inc-grid { grid-template-columns: 1fr; }
    .sub-grid { grid-template-columns: 1fr; }
    .nums-section { flex-wrap: wrap; gap: 12px; padding: 20px; }
    .num-sep { display: none; }
  }
</style>
