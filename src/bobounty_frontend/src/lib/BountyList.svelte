<script>
  import { shortPrincipal, tokenPrices, tokenAmountToUsd, relativeTime } from '$lib/utils.js';
  import { TOKENS, parseTokenId, formatTokenAmount } from '$lib/tokens.js';
  import { backend } from '$lib/canisters';
  import { onMount, onDestroy } from 'svelte';

  // Live countdown: re-evaluate timeLeft every 30s
  let tick = $state(0);
  let tickInterval;
  onMount(() => { tickInterval = setInterval(() => tick++, 30_000); });
  onDestroy(() => clearInterval(tickInterval));

  let prices = $state({});
  const unsubPrice = tokenPrices.subscribe(v => prices = v);
  onDestroy(() => unsubPrice());

  let { bounties, getPhaseKey, onselect } = $props();

  // Nickname cache for creators
  let nicknames = $state({});

  $effect(() => {
    for (const b of bounties) {
      const key = shortPrincipal(b.creator); // use as cache key
      const pid = b.creator;
      if (nicknames[key] !== undefined) continue;
      nicknames[key] = null; // loading
      backend.get_profile(pid).then(res => {
        if (res.length > 0 && res[0].nickname) {
          nicknames[key] = res[0].nickname;
          nicknames = { ...nicknames };
        } else {
          nicknames[key] = "";
        }
      }).catch(() => { nicknames[key] = ""; });
    }
  });

  function creatorName(b) {
    const key = shortPrincipal(b.creator);
    return nicknames[key] || key;
  }

  // Lazy-load bounty cover images
  let imageUrls = $state({});

  function revokeAllUrls() {
    for (const url of Object.values(imageUrls)) {
      if (url && url.startsWith('blob:')) URL.revokeObjectURL(url);
    }
  }

  onDestroy(() => revokeAllUrls());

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
    tick; // reactive dependency — re-evaluates every 30s
    const diff = Number(ns) / 1e6 - Date.now();
    if (!ns || Number(ns) === 0) return "";
    if (diff <= 0) return "Ended";
    const d = Math.floor(diff / 86400000);
    const h = Math.floor((diff % 86400000) / 3600000);
    const m = Math.floor((diff % 3600000) / 60000);
    if (d > 0) return `${d}d ${h}h left`;
    if (h > 0) return `${h}h ${m}m left`;
    const s = Math.floor((diff % 60000) / 1000);
    return `${m}m ${s}s left`;
  }

  function isNewBounty(b) {
    return Date.now() - Number(b.created_at) / 1e6 < 86_400_000;
  }

  function stripHtml(html) {
    return html.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim();
  }

  function getTitle(desc) {
    // Extract first heading content, or first line, or first 80 chars
    const h1 = desc.match(/<h[12][^>]*>(.*?)<\/h[12]>/i);
    if (h1) return stripHtml(h1[1]);
    const plain = stripHtml(desc);
    const nl = plain.indexOf('\n');
    if (nl > 0 && nl < 120) return plain.slice(0, nl);
    if (plain.length > 80) return plain.slice(0, 80) + '...';
    return plain;
  }

  function getBody(desc) {
    // Get text after first heading, stripping all HTML
    const h1 = desc.match(/<h[12][^>]*>.*?<\/h[12]>/i);
    if (h1) {
      const afterTitle = desc.slice(h1.index + h1[0].length);
      // Get content of next paragraph or section
      const nextP = afterTitle.match(/<p[^>]*>(.*?)<\/p>/i);
      if (nextP) return stripHtml(nextP[1]);
      return stripHtml(afterTitle).slice(0, 140);
    }
    const plain = stripHtml(desc);
    const nl = plain.indexOf('\n');
    if (nl > 0 && nl < 120) return plain.slice(nl + 1).trim();
    if (plain.length > 80) return plain.slice(80).trim();
    return '';
  }
</script>

<div class="bounty-grid">
  {#each bounties as b (b.id)}
    {@const phase = getPhaseKey(b)}
    {@const isActive = phase !== 'Settled' && phase !== 'Cancelled'}
    {@const tokenKey = parseTokenId(b.token)}
    {@const imgUrl = imageUrls[Number(b.id)]}
    <button class="card" class:settled={!isActive} class:has-image={imgUrl} onclick={() => onselect(b)}>
      {#if imgUrl}
        <div class="card-image">
          <img src={imgUrl} alt="" />
        </div>
      {/if}
      <div class="card-content">
        {#if isActive && isNewBounty(b)}
          <span class="badge-new">NEW</span>
        {/if}
        <div class="card-header">
          <span class="phase" style="--c: {phaseColors[phase]}">{phaseLabels[phase]}</span>
          <span class="amount">
            {formatTokenAmount(b.amount, tokenKey)} {TOKENS[tokenKey].symbol}
            {#if prices[tokenKey] != null}
              <span class="amount-usd">{tokenAmountToUsd(b.amount, tokenKey, prices)}</span>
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
              {creatorName(b)}
            </span>
            <span class="stat">
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
              {b.commitments ? b.commitments.length : 0}
            </span>
            <span class="stat time">{relativeTime(b.created_at)}</span>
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
    gap: 10px;
  }

  .card {
    background: var(--bg-card);
    border: 1px solid rgba(232,185,49,0.06);
    border-radius: var(--radius-lg);
    padding: 0;
    text-align: left;
    width: 100%;
    transition: all 0.2s;
    position: relative;
    overflow: hidden;
  }

  .card:not(.has-image) { padding: 22px 26px; }
  .card.has-image { display: flex; align-items: stretch; }

  .card-image {
    width: 150px;
    flex-shrink: 0;
    overflow: hidden;
    background: var(--bg);
    border-right: 1px solid rgba(232,185,49,0.06);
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
    padding: 22px 26px;
  }

  .card:not(.has-image) .card-content { padding: 0; }

  .card:hover {
    border-color: rgba(232,185,49,0.25);
    background: var(--bg-hover);
    box-shadow: 0 0 20px rgba(232,185,49,0.05), 0 8px 30px rgba(0,0,0,0.3);
    transform: translateY(-2px);
    border-left: 2px solid var(--accent);
  }

  .card.settled { opacity: 0.5; }
  .card.settled:hover { opacity: 0.8; }

  .card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }

  .phase {
    font-size: 10px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--c);
    padding: 4px 12px;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--c) 25%, transparent);
    background: color-mix(in srgb, var(--c) 8%, transparent);
  }

  .amount {
    font-size: 20px;
    font-weight: 800;
    color: var(--accent);
    letter-spacing: -0.02em;
    display: flex;
    align-items: baseline;
    gap: 6px;
    text-shadow: 0 0 20px rgba(232,185,49,0.2);
  }

  .amount-usd {
    font-size: 12px;
    font-weight: 500;
    color: var(--text-muted);
    letter-spacing: 0;
    text-shadow: none;
  }

  .title {
    font-size: 17px;
    font-weight: 600;
    color: var(--text);
    line-height: 1.4;
    margin-bottom: 6px;
  }

  .body {
    font-size: 13px;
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
    margin: 12px 0;
    flex-wrap: wrap;
  }

  .tag {
    font-size: 11px;
    font-weight: 600;
    padding: 3px 10px;
    border-radius: 999px;
  }

  .tag.category {
    color: var(--accent);
    background: rgba(232,185,49,0.08);
    border: 1px solid rgba(232,185,49,0.15);
  }

  .tag.type {
    color: var(--text-dim);
    background: rgba(232,185,49,0.03);
    border: 1px solid rgba(232,185,49,0.06);
  }

  .card-footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding-top: 12px;
    border-top: 1px solid rgba(232,185,49,0.06);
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
    font-size: 12px;
    color: var(--text-muted);
  }

  .deadline {
    font-size: 11px;
    font-weight: 700;
    color: var(--text-dim);
    background: rgba(232,185,49,0.05);
    border: 1px solid rgba(232,185,49,0.08);
    padding: 4px 12px;
    border-radius: 999px;
  }

  .deadline.urgent {
    color: var(--accent);
    background: rgba(232,185,49,0.1);
    border-color: rgba(232,185,49,0.2);
  }

  .badge-new {
    position: absolute;
    top: 12px;
    right: 12px;
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    background: var(--accent);
    color: #000;
    padding: 2px 8px;
    border-radius: 999px;
    z-index: 2;
    box-shadow: 0 0 12px rgba(232,185,49,0.3);
  }

  .stat.time {
    color: var(--text-muted);
    font-style: italic;
  }
</style>
