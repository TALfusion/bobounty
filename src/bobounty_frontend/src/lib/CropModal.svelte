<script>
  const { imageSrc, onConfirm, onCancel, onReupload } = $props();

  let cropContainer = $state(null);
  let cropX = $state(0);
  let cropY = $state(0);
  let cropScale = $state(1);
  let baseScale = $state(1);
  let dragging = $state(false);
  let dragStart = $state({ x: 0, y: 0, cx: 0, cy: 0 });
  let imgNatW = $state(0);
  let imgNatH = $state(0);
  let ready = $state(false);

  const CROP_OUTPUT = 256;
  const MAX_BYTES = 150_000;
  const VP = 300;

  $effect(() => {
    if (imageSrc) {
      const img = new Image();
      img.onload = () => {
        imgNatW = img.width;
        imgNatH = img.height;
        baseScale = VP / Math.min(img.width, img.height);
        cropScale = 1;
        cropX = (VP - img.width * baseScale) / 2;
        cropY = (VP - img.height * baseScale) / 2;
        ready = true;
      };
      img.src = imageSrc;
    }
  });

  let imgStyle = $derived(
    `transform: translate(${cropX}px, ${cropY}px) scale(${baseScale * cropScale}); transform-origin: 0 0; width: ${imgNatW}px; height: ${imgNatH}px;`
  );

  function onPointerDown(e) {
    dragging = true;
    cropContainer?.setPointerCapture?.(e.pointerId);
    dragStart = { x: e.clientX, y: e.clientY, cx: cropX, cy: cropY };
  }
  function onPointerMove(e) {
    if (!dragging) return;
    e.preventDefault();
    cropX = dragStart.cx + (e.clientX - dragStart.x);
    cropY = dragStart.cy + (e.clientY - dragStart.y);
  }
  function onPointerUp() { dragging = false; }

  function onWheel(e) {
    e.preventDefault();
    zoom(e.deltaY > 0 ? -1 : 1);
  }

  function zoom(dir) {
    const factor = dir > 0 ? 1.1 : 0.9;
    const ns = Math.max(0.3, Math.min(5, cropScale * factor));
    const c = VP / 2;
    cropX = c - (c - cropX) * (ns / cropScale);
    cropY = c - (c - cropY) * (ns / cropScale);
    cropScale = ns;
  }

  async function confirm() {
    const out = document.createElement('canvas');
    out.width = CROP_OUTPUT;
    out.height = CROP_OUTPUT;
    const ctx = out.getContext('2d');
    const ratio = CROP_OUTPUT / VP;
    const s = baseScale * cropScale * ratio;
    const ox = cropX * ratio;
    const oy = cropY * ratio;

    const img = new Image();
    img.src = imageSrc;
    await new Promise((resolve) => {
      if (img.complete && img.naturalWidth > 0) { resolve(); return; }
      img.onload = resolve;
    });
    ctx.drawImage(img, ox, oy, img.width * s, img.height * s);

    let quality = 0.85;
    let blob;
    do {
      blob = await new Promise(r => out.toBlob(r, 'image/jpeg', quality));
      quality -= 0.1;
    } while (blob && blob.size > MAX_BYTES && quality > 0.1);

    if (!blob || blob.size > MAX_BYTES) {
      alert('Image too large even after compression.');
      return;
    }

    onConfirm(blob);
  }
</script>

{#if imageSrc && ready}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="crop-overlay">
    <div class="crop-header">
      <button class="crop-close" onclick={onCancel}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
      </button>
      <span class="crop-title">Drag to reposition</span>
      {#if onReupload}
        <label class="crop-reupload">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 4v6h6"/><path d="M3.51 15a9 9 0 1 0 2.13-9.36L1 10"/></svg>
          Re-upload
          <input type="file" accept="image/*" onchange={onReupload} hidden />
        </label>
      {:else}
        <div></div>
      {/if}
    </div>

    <div
      class="crop-viewport"
      bind:this={cropContainer}
      onpointerdown={onPointerDown}
      onpointermove={onPointerMove}
      onpointerup={onPointerUp}
      onpointercancel={onPointerUp}
      onwheel={onWheel}
    >
      <img src={imageSrc} alt="" class="crop-img" style={imgStyle} draggable="false" />
      <svg class="crop-mask" viewBox="0 0 {VP} {VP}">
        <defs>
          <mask id="cmask">
            <rect width={VP} height={VP} fill="white"/>
            <circle cx={VP/2} cy={VP/2} r={VP/2 - 10} fill="black"/>
          </mask>
        </defs>
        <rect width={VP} height={VP} fill="rgba(0,0,0,0.6)" mask="url(#cmask)"/>
        <circle cx={VP/2} cy={VP/2} r={VP/2 - 10} fill="none" stroke="rgba(255,255,255,0.3)" stroke-width="1.5"/>
      </svg>
    </div>

    <div class="crop-zoom">
      <button class="zoom-btn" onclick={() => zoom(1)}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
      </button>
      <button class="zoom-btn" onclick={() => zoom(-1)}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="5" y1="12" x2="19" y2="12"/></svg>
      </button>
    </div>

    <button class="crop-confirm" onclick={confirm}>
      <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><polyline points="20 6 9 17 4 12"/></svg>
    </button>
  </div>
{/if}

<style>
  .crop-overlay {
    position: fixed; inset: 0; background: #111; z-index: 10001;
    display: flex; flex-direction: column; align-items: center; justify-content: center;
  }
  .crop-header {
    position: absolute; top: 0; left: 0; right: 0;
    display: flex; align-items: center; justify-content: space-between;
    padding: 0.75rem 1rem; z-index: 10;
  }
  .crop-close { background: none; border: none; color: #ccc; cursor: pointer; padding: 0.5rem; }
  .crop-close:hover { color: var(--text); }
  .crop-title { color: #ddd; font-size: 0.9rem; font-weight: 500; }
  .crop-reupload {
    display: flex; align-items: center; gap: 0.4rem;
    color: #ccc; font-size: 0.85rem; cursor: pointer;
    padding: 0.4rem 0.6rem; border-radius: 6px; transition: background 0.2s;
  }
  .crop-reupload:hover { background: rgba(232,185,49,0.08); color: var(--text); }

  .crop-viewport {
    position: relative; width: 300px; height: 300px;
    overflow: hidden; cursor: grab; touch-action: none; border-radius: 8px;
  }
  .crop-viewport:active { cursor: grabbing; }
  .crop-img {
    position: absolute; top: 0; left: 0;
    pointer-events: none; user-select: none; -webkit-user-drag: none;
  }
  .crop-mask { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }

  .crop-zoom {
    position: absolute; right: 1rem; top: 50%; transform: translateY(-50%);
    display: flex; flex-direction: column; gap: 0.25rem;
  }
  .zoom-btn {
    width: 36px; height: 36px; border-radius: 8px;
    border: 1px solid rgba(255,255,255,0.15); background: rgba(232,185,49,0.08);
    color: #ddd; cursor: pointer; display: flex; align-items: center; justify-content: center;
    transition: background 0.2s;
  }
  .zoom-btn:hover { background: rgba(255,255,255,0.15); color: var(--text); }

  .crop-confirm {
    position: absolute; bottom: 2rem; right: 2rem;
    width: 56px; height: 56px; border-radius: 50%; border: none;
    background: #22c55e; color: var(--text); cursor: pointer;
    display: flex; align-items: center; justify-content: center;
    box-shadow: 0 4px 16px rgba(34,197,94,0.4);
    transition: transform 0.15s, background 0.2s;
  }
  .crop-confirm:hover { transform: scale(1.08); background: #16a34a; }
</style>
