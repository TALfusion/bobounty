<script>
  import { CATEGORIES, validateTitle, validateDescription, validateCategory } from './bounty-utils.js';

  let { draft, onvalidate, backend, onimage } = $props();

  let titleTouched = $state(false);
  let descTouched = $state(false);
  let imagePreview = $state(draft._imagePreview || null);
  let imageError = $state("");
  let showSuggest = $state(false);
  let suggestText = $state("");
  let suggestSent = $state(false);

  // Dynamic categories from evaluator pool
  let dynamicCategories = $state([]);

  $effect(() => {
    if (backend) {
      backend.list_evaluator_categories?.().then(cats => {
        // cats = [[name, count], ...]
        // Filter out categories already in CATEGORIES
        const builtinValues = new Set(CATEGORIES.map(c => c.value));
        const builtinSubs = new Set(CATEGORIES.flatMap(c => c.subs.map(s => s.value)));
        dynamicCategories = (cats || [])
          .filter(([name]) => !builtinValues.has(name) && !builtinSubs.has(name))
          .filter(([, count]) => count >= 10)
          .sort((a, b) => Number(b[1]) - Number(a[1]));
      }).catch(() => {});
    }
  });

  // Merge built-in + dynamic for display
  let allCategories = $derived([
    ...CATEGORIES,
    ...dynamicCategories.map(([name, count]) => ({
      label: name.charAt(0).toUpperCase() + name.slice(1),
      value: name,
      subs: [],
      evaluatorCount: Number(count),
      isDynamic: true,
    })),
  ]);

  let titleResult = $derived(validateTitle(draft.title));
  let descResult = $derived(validateDescription(draft.description));
  let catResult = $derived(validateCategory(draft.category, draft.subcategory));

  let isValid = $derived(titleResult.valid && descResult.valid && catResult.valid);
  let selectedCat = $derived(allCategories.find(c => c.value === draft.category));

  $effect(() => { onvalidate(isValid); });

  function selectCategory(value) {
    if (draft.category === value) {
      draft.category = "";
      draft.subcategory = "";
    } else {
      draft.category = value;
      draft.subcategory = "";
    }
  }

  function selectSub(value) {
    draft.subcategory = draft.subcategory === value ? "" : value;
  }

  let dragOver = $state(false);

  function handleImageFile(file) {
    imageError = "";
    if (!file) return;
    if (!file.type.startsWith("image/")) { imageError = "Please select an image file"; return; }
    if (file.size > 512 * 1024) { imageError = "Image must be under 512KB"; return; }
    const reader = new FileReader();
    reader.onload = () => {
      const bytes = new Uint8Array(reader.result);
      const blob = new Blob([bytes], { type: file.type });
      const url = URL.createObjectURL(blob);
      imagePreview = url;
      draft._imagePreview = url;
      if (onimage) onimage(bytes);
    };
    reader.readAsArrayBuffer(file);
  }

  function handleImageSelect(e) {
    handleImageFile(e.target.files?.[0]);
  }

  function handleImageDrop(e) {
    e.preventDefault();
    dragOver = false;
    handleImageFile(e.dataTransfer?.files?.[0]);
  }

  function removeImage() {
    imagePreview = null;
    draft._imagePreview = null;
    if (onimage) onimage(null);
  }

  async function sendSuggestion() {
    if (!suggestText.trim()) return;
    try {
      await backend.suggest_category(suggestText.trim());
      suggestSent = true;
      setTimeout(() => { showSuggest = false; suggestSent = false; suggestText = ""; }, 2000);
    } catch (e) {
      console.error("Failed to send suggestion:", e);
    }
  }
</script>

<div class="step">
  <div class="field">
    <label for="title">Title</label>
    <input
      id="title"
      type="text"
      bind:value={draft.title}
      placeholder="Summarize your bounty in one line"
      class="title-input"
      onfocus={() => titleTouched = true}
    />
    <div class="field-footer">
      {#if titleTouched && titleResult.error}
        <span class="error">{titleResult.error}</span>
      {/if}
      <span class="counter">{draft.title.length}/100</span>
    </div>
  </div>

  <div class="field">
    <label for="desc">Short Description</label>
    <p class="hint">Brief summary. You'll write full documentation in the next step.</p>
    <textarea
      id="desc"
      rows="3"
      bind:value={draft.description}
      placeholder="Briefly describe what this bounty is about..."
      onfocus={() => descTouched = true}
    ></textarea>
    <div class="field-footer">
      {#if descTouched && descResult.error}
        <span class="error">{descResult.error}</span>
      {/if}
    </div>
  </div>

  <div class="field">
    <label>Cover Image <span class="optional">(optional)</span></label>
    <p class="hint">Add a cover image for your bounty. If skipped, your avatar will be shown instead.</p>
    {#if imagePreview}
      <div class="image-preview-wrap">
        <img src={imagePreview} alt="Cover preview" class="image-preview" />
        <button class="image-remove" onclick={removeImage}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
        </button>
      </div>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <label class="image-dropzone" for="bounty-image" class:drag-over={dragOver}
        ondrop={handleImageDrop}
        ondragover={(e) => { e.preventDefault(); dragOver = true; }}
        ondragleave={() => dragOver = false}
      >
        <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="m21 15-5-5L5 21"/></svg>
        <span>{dragOver ? 'Drop image here' : 'Click or drag to upload'}</span>
        <span class="image-hint">PNG, JPG, WebP (max 512KB)</span>
      </label>
      <input id="bounty-image" type="file" accept="image/png,image/jpeg,image/webp" onchange={handleImageSelect} hidden />
    {/if}
    {#if imageError}
      <span class="error">{imageError}</span>
    {/if}
  </div>

  <div class="field">
    <label>Category</label>
    <div class="cat-grid">
      {#each allCategories as cat}
        <button
          class="cat-chip"
          class:active={draft.category === cat.value}
          class:dynamic={cat.isDynamic}
          onclick={() => selectCategory(cat.value)}
        >
          {cat.label}
          {#if cat.evaluatorCount}<span class="cat-eval-count">{cat.evaluatorCount}</span>{/if}
        </button>
      {/each}
    </div>

    <!-- Subcategories -->
    {#if selectedCat && selectedCat.subs?.length > 0}
      <div class="sub-section">
        <span class="sub-label">Subcategory</span>
        <div class="sub-grid">
          {#each selectedCat.subs as sub}
            <button
              class="sub-chip"
              class:active={draft.subcategory === sub.value}
              onclick={() => selectSub(sub.value)}
            >{sub.label}</button>
          {/each}
        </div>
      </div>
    {/if}

    <!-- Suggest category -->
    {#if !showSuggest}
      <button class="suggest-btn" onclick={() => showSuggest = true}>
        <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14M5 12h14"/></svg>
        Suggest a category
      </button>
    {:else}
      <div class="suggest-box">
        {#if suggestSent}
          <p class="suggest-thanks">Thanks! We'll review your suggestion.</p>
        {:else}
          <input
            type="text"
            class="suggest-input"
            bind:value={suggestText}
            placeholder="e.g. Game Development → Unity, Unreal..."
            maxlength="100"
          />
          <div class="suggest-actions">
            <button class="suggest-cancel" onclick={() => { showSuggest = false; suggestText = ""; }}>Cancel</button>
            <button class="suggest-send" onclick={sendSuggestion} disabled={!suggestText.trim()}>Send</button>
          </div>
        {/if}
      </div>
    {/if}

    {#if catResult.error && (draft.category || titleTouched)}
      <span class="error">{catResult.error}</span>
    {/if}
  </div>
</div>

<style>
  .step { animation: fadeIn 0.2s ease-out; }
  @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }

  .field { margin-bottom: 20px; }

  label {
    display: block; font-size: 12px; font-weight: 600;
    color: var(--text-dim); text-transform: uppercase;
    letter-spacing: 0.5px; margin-bottom: 6px;
  }

  .hint { font-size: 12px; color: var(--text-muted); margin-bottom: 8px; }
  .optional { font-weight: 400; color: var(--text-muted); text-transform: none; letter-spacing: 0; }

  /* Image upload */
  .image-dropzone {
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    gap: 6px; padding: 24px; border: 2px dashed rgba(232,185,49,0.08);
    border-radius: var(--radius); cursor: pointer; transition: all 0.15s;
    color: var(--text-muted);
  }
  .image-dropzone:hover, .image-dropzone.drag-over {
    border-color: var(--accent);
    color: var(--accent-light);
    background: rgba(232,185,49,0.04);
  }
  .image-dropzone span { font-size: 13px; font-weight: 500; }
  .image-hint { font-size: 11px !important; color: var(--text-muted) !important; font-weight: 400 !important; }

  .image-preview-wrap {
    position: relative; display: inline-block; border-radius: var(--radius); overflow: hidden;
    border: 1px solid var(--border);
  }
  .image-preview {
    display: block; max-width: 100%; max-height: 160px; object-fit: cover; border-radius: var(--radius);
  }
  .image-remove {
    position: absolute; top: 6px; right: 6px; background: rgba(0,0,0,0.7);
    border: 1px solid rgba(255,255,255,0.15); border-radius: 8px; padding: 4px;
    color: var(--text); cursor: pointer; transition: background 0.15s;
  }
  .image-remove:hover { background: rgba(239,68,68,0.8); }

  .title-input {
    width: 100%; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 12px 16px; color: var(--text);
    font-size: 16px; font-weight: 500; transition: border-color 0.15s;
  }

  textarea {
    width: 100%; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: var(--radius); padding: 12px 16px; color: var(--text);
    font-size: 14px; line-height: 1.5; resize: vertical; transition: border-color 0.15s;
  }

  .title-input:focus, textarea:focus {
    border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-glow);
  }
  .title-input::placeholder, textarea::placeholder { color: var(--text-muted); }

  .field-footer { display: flex; justify-content: space-between; align-items: center; margin-top: 6px; min-height: 18px; }
  .counter { font-size: 11px; color: var(--text-muted); margin-left: auto; }
  .error { font-size: 12px; color: var(--red); }

  /* Categories */
  .cat-grid { display: flex; flex-wrap: wrap; gap: 6px; }

  .cat-chip {
    background: rgba(232,185,49,0.03); border: 1px solid rgba(232,185,49,0.06);
    border-radius: 999px; padding: 7px 16px; color: var(--text-dim);
    font-size: 12px; font-weight: 500; transition: all 0.15s;
  }
  .cat-chip:hover { color: #ddd; border-color: rgba(232,185,49,0.12); }
  .cat-chip.active {
    background: rgba(232,185,49,0.12); border-color: var(--accent);
    color: var(--accent-light, #f0c840); font-weight: 600;
  }
  .cat-chip.dynamic { border-style: dashed; }
  .cat-eval-count {
    font-size: 9px; background: rgba(232,185,49,0.15); color: var(--accent);
    padding: 1px 5px; border-radius: 999px; margin-left: 4px; font-weight: 600;
  }

  /* Subcategories */
  .sub-section {
    margin-top: 12px; padding-top: 12px;
    border-top: 1px solid rgba(232,185,49,0.04);
    animation: fadeIn 0.15s ease-out;
  }
  .sub-label {
    display: block; font-size: 11px; font-weight: 600;
    color: var(--text-muted); text-transform: uppercase;
    letter-spacing: 0.5px; margin-bottom: 8px;
  }
  .sub-grid { display: flex; flex-wrap: wrap; gap: 5px; }

  .sub-chip {
    background: rgba(255,255,255,0.02); border: 1px solid rgba(232,185,49,0.05);
    border-radius: 8px; padding: 6px 12px; color: var(--text-dim);
    font-size: 12px; font-weight: 500; transition: all 0.15s;
  }
  .sub-chip:hover { color: #ccc; border-color: rgba(232,185,49,0.1); }
  .sub-chip.active {
    background: rgba(232,185,49,0.1); border-color: rgba(232,185,49,0.3);
    color: var(--accent); font-weight: 600;
  }

  /* Suggest */
  .suggest-btn {
    display: inline-flex; align-items: center; gap: 6px;
    margin-top: 10px; background: none; color: var(--text-muted);
    font-size: 12px; padding: 6px 0; transition: color 0.15s;
  }
  .suggest-btn:hover { color: var(--accent); }

  .suggest-box {
    margin-top: 10px; padding: 12px;
    background: rgba(255,255,255,0.02); border: 1px solid var(--border);
    border-radius: var(--radius); animation: fadeIn 0.15s ease-out;
  }
  .suggest-input {
    width: 100%; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 8px; padding: 8px 12px; color: var(--text);
    font-size: 13px; margin-bottom: 8px;
  }
  .suggest-input:focus { border-color: var(--accent); }
  .suggest-input::placeholder { color: var(--text-muted); }

  .suggest-actions { display: flex; gap: 6px; justify-content: flex-end; }
  .suggest-cancel {
    background: none; color: var(--text-dim); font-size: 12px; padding: 4px 10px;
    border-radius: 6px; transition: color 0.15s;
  }
  .suggest-cancel:hover { color: #ccc; }
  .suggest-send {
    background: var(--accent); color: #000; font-size: 12px; font-weight: 600;
    padding: 4px 14px; border-radius: 6px; transition: opacity 0.15s;
  }
  .suggest-send:disabled { opacity: 0.4; }
  .suggest-send:hover:not(:disabled) { opacity: 0.85; }

  .suggest-thanks { font-size: 13px; color: var(--green); text-align: center; padding: 4px; }
</style>
