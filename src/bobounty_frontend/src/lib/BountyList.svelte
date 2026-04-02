<script>
  import { shortPrincipal, formatICP, e8sToUsd, icpPrice } from '$lib/utils.js';
  import { backend } from '$lib/canisters';
  import { onMount } from 'svelte';

  let price = $state(null);
  icpPrice.subscribe(v => price = v);

  let { bounties, getPhaseKey, onselect } = $props();

  // Lazy-load bounty cover images
  let imageUrls = $state({});

  async function loadImage(bountyId) {
    const id = Number(bountyId);
    if (imageUrls[id] !== undefined) return;
    imageUrls[id] = null; // mark as loading
    try {
      const bytes = await backend.get_bounty_image(BigInt(id));
      if (bytes && bytes.length > 0) {
        const blob = new Blob([new Uint8Array(bytes)]);
        imageUrls[id] = URL.createObjectURL(blob);
      } else {
        imageUrls[id] = ""; // no image
      }
      imageUrls = { ...imageUrls };
    } catch {
      imageUrls[id] = "";
    }
  }

  $effect(() => {
    for (const b of bounties) {
      loadImage(b.id);
    }
  });

  const phaseColors = {
    Commit: "var(--cyan)", Reveal: "var(--orange)", ChallengeWindow: "var(--yellow)",
    EvaluatorAcceptance: "var(--purple, #a855f7)", BtsEvaluation: "var(--red)",
    Settled: "var(--green)", Cancelled: "var(--text-muted)",
  };

  const phaseLabels = {
    Commit: "Open", Reveal: "Reveal", ChallengeWindow: "Challenge",
    EvaluatorAcceptance: "Evaluating", BtsEvaluation: "BTS Vote",
    Settled: "Completed", Cancelled: "Cancelled",
  };

  function getBountyTypeLabel(b) {
    const bt = b.bounty_type;
    if (bt?.BestOfPool !== undefined) return "Best of Pool";
    if (bt?.FirstAccepted !== undefined) return "First Accepted";
    if (bt?.Continuous !== undefined) return "Continuous";
    return "";
  }

  function timeLeft(ns) {
    const diff = Number(ns) / 1e6 - Date.now();
    if (!ns || Number(ns) === 0) return "";
    if (diff <= 0) return "Ended";
    const d = Math.floor(diff / 86400000);
    const h = Math.floor((diff % 86400000) / 3600000);
    if (d > 0) return `${d}d ${h}h left`;
    const m = Math.floor((diff % 3600000) / 60000);
    if (h > 0) return `${h}h ${m}m left`;
    return `${m}m left`;
  }

  function getTitle(desc) {
    const nl = desc.indexOf('\n');
    if (nl > 0 && nl < 120) return desc.slice(0, nl);
    if (desc.length > 80) return desc.slice(0, 80) + '...';
    return desc;
  }

  function getBody(desc) {
    const nl = desc.indexOf('\n');
    if (nl > 0 && nl < 120) return desc.slice(nl + 1).trim();
    return '';
  }
</script>

<div class="bounty-grid">
  {#each bounties as b (b.id)}
    {@const phase = getPhaseKey(b)}
    {@const isActive = phase !== 'Settled' && phase !== 'Cancelled'}
    {@const imgUrl = imageUrls[Number(b.id)]}
    <button class="card" class:settled={!isActive} class:has-image={imgUrl} onclick={() => onselect(b)}>
      {#if imgUrl}
        <div class="card-image">
          <img src={imgUrl} alt="" />
        </div>
      {/if}
      <div class="card-content">
        <div class="card-header">
          <span class="phase" style="--c: {phaseColors[phase]}">{phaseLabels[phase]}</span>
          <span class="amount">
            {formatICP(b.amount)} ICP
            {#if price != null}
              <span class="amount-usd">{e8sToUsd(b.amount, price)}</span>
            {/if}
          </span>
        </div>

        <h3 class="title">{getTitle(b.description)}</h3>
        {#if getBody(b.description)}
          <p class="body">{getBody(b.description).slice(0, 140)}</p>
        {/if}

        <div class="tags">
          <span class="tag category">{b.category}</span>
          <span class="tag type">{getBountyTypeLabel(b)}</span>
        </div>

        <div class="card-footer">
          <div class="footer-left">
            <span class="creator">
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>
              {shortPrincipal(b.creator)}
            </span>
            <span class="stat">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
              {b.commitments ? b.commitments.length : 0}
            </span>
          </div>
          {#if timeLeft(b.deadline)}
            <span class="deadline" class:urgent={timeLeft(b.deadline).includes('m left') || timeLeft(b.deadline).includes('Ended')}>
              {timeLeft(b.deadline)}
            </span>
          {/if}
        </div>
      </div>
    </button>
  {/each}
</div>

<style>
  .bounty-grid {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .card {
    background: var(--bg-card);
    border: 1px solid var(--border);
    border-radius: 16px;
    padding: 0;
    text-align: left;
    width: 100%;
    transition: all 0.2s;
    position: relative;
    overflow: hidden;
  }

  .card:not(.has-image) { padding: 24px 28px; }
  .card.has-image { display: flex; align-items: stretch; }

  .card-image {
    width: 160px;
    flex-shrink: 0;
    overflow: hidden;
    background: rgba(255,255,255,0.03);
  }
  .card-image img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .card-content {
    flex: 1;
    min-width: 0;
    padding: 24px 28px;
  }

  .card:not(.has-image) .card-content { padding: 0; }

  .card:hover {
    border-color: rgba(245,158,11,0.3);
    background: var(--bg-hover);
    transform: translateY(-2px);
    box-shadow: 0 8px 30px rgba(0,0,0,0.25);
  }

  .card.settled { opacity: 0.6; }
  .card.settled:hover { opacity: 0.85; }

  .card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 14px;
  }

  .phase {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--c);
    padding: 5px 14px;
    border-radius: 999px;
    background: color-mix(in srgb, var(--c) 14%, transparent);
  }

  .amount {
    font-size: 20px;
    font-weight: 800;
    color: var(--accent-light);
    letter-spacing: -0.02em;
    display: flex;
    align-items: baseline;
    gap: 6px;
  }

  .amount-usd {
    font-size: 13px;
    font-weight: 500;
    color: var(--text-muted);
    letter-spacing: 0;
  }

  .title {
    font-size: 18px;
    font-weight: 600;
    color: #fff;
    line-height: 1.4;
    margin-bottom: 6px;
  }

  .body {
    font-size: 14px;
    color: var(--text-dim);
    line-height: 1.6;
    margin-bottom: 4px;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .tags {
    display: flex;
    gap: 6px;
    margin: 14px 0;
    flex-wrap: wrap;
  }

  .tag {
    font-size: 12px;
    font-weight: 500;
    padding: 4px 12px;
    border-radius: 999px;
    border: 1px solid rgba(255,255,255,0.06);
  }

  .tag.category {
    color: var(--cyan, #22d3ee);
    background: rgba(34,211,238,0.08);
    border-color: rgba(34,211,238,0.15);
  }

  .tag.type {
    color: var(--text-dim);
    background: rgba(255,255,255,0.03);
  }

  .card-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 14px;
    border-top: 1px solid rgba(255,255,255,0.05);
  }

  .footer-left {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .creator, .stat {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 13px;
    color: var(--text-muted);
  }

  .deadline {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-dim);
    background: rgba(255,255,255,0.04);
    padding: 4px 12px;
    border-radius: 999px;
  }

  .deadline.urgent {
    color: var(--orange);
    background: rgba(245,158,11,0.1);
  }
</style>
