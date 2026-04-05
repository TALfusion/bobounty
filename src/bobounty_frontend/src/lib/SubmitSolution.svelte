<script>
  import { shortPrincipal, tokenPrices, tokenAmountToUsd, parseError } from '$lib/utils.js';
  import { TOKENS, parseTokenId, formatTokenAmount } from '$lib/tokens.js';
  import { onDestroy } from 'svelte';

  let { bounty, backend, onclose, onsubmitted } = $props();

  let prices = $state({});
  const unsubPrice = tokenPrices.subscribe(v => prices = v);
  onDestroy(() => unsubPrice());

  let tokenKey = $derived(parseTokenId(bounty.token));

  let step = $state(1); // 1=describe, 2=files, 3=review
  let title = $state("");
  let description = $state("");
  let files = $state([]);
  let submitting = $state(false);
  let error = $state("");

  // For BestOfPool commit/reveal
  let salt = $state("");
  let committed = $state(false);

  function getBountyType() {
    if (bounty.bounty_type?.BestOfPool !== undefined) return "BestOfPool";
    if (bounty.bounty_type?.FirstAccepted !== undefined) return "FirstAccepted";
    if (bounty.bounty_type?.Continuous !== undefined) return "Continuous";
    return "";
  }

  let bountyType = $derived(getBountyType());
  let isBestOfPool = $derived(bountyType === "BestOfPool");

  function canNext() {
    if (step === 1) return title.trim().length > 0 && description.trim().length > 0;
    if (step === 2) return true; // files optional
    return true;
  }

  function next() { if (canNext() && step < 3) step++; }
  function back() { if (step > 1) step--; }

  function generateSalt() {
    const arr = new Uint8Array(16);
    crypto.getRandomValues(arr);
    return Array.from(arr).map(b => b.toString(16).padStart(2, '0')).join('');
  }

  async function handleFileSelect(e) {
    const selected = Array.from(e.target.files || []);
    for (const file of selected) {
      const bytes = new Uint8Array(await file.arrayBuffer());
      files = [...files, { name: file.name, size: file.size, bytes }];
    }
    e.target.value = '';
  }

  function removeFile(idx) {
    files = files.filter((_, i) => i !== idx);
  }

  function formatSize(bytes) {
    if (bytes < 1024) return bytes + ' B';
    if (bytes < 1048576) return (bytes / 1024).toFixed(1) + ' KB';
    return (bytes / 1048576).toFixed(1) + ' MB';
  }

  function buildSolutionBytes() {
    // Combine title + description + all files into a blob
    // Format: textBytes + [0,0,0,0] separator + fileCount(1 byte) + for each file: nameLen(2 bytes) + name + dataLen(4 bytes) + data
    const text = `# ${title}\n\n${description}`;
    const encoder = new TextEncoder();

    if (files.length === 0) {
      return encoder.encode(text);
    }

    const textBytes = encoder.encode(text);
    const separator = new Uint8Array([0, 0, 0, 0]);

    // Build file chunks
    const fileChunks = [];
    let totalFileSize = 0;
    for (const file of files) {
      const nameBytes = encoder.encode(file.name || "file");
      const nameLen = new Uint8Array([(nameBytes.length >> 8) & 0xff, nameBytes.length & 0xff]);
      const dataLen = new Uint8Array([
        (file.bytes.length >> 24) & 0xff, (file.bytes.length >> 16) & 0xff,
        (file.bytes.length >> 8) & 0xff, file.bytes.length & 0xff,
      ]);
      fileChunks.push({ nameLen, nameBytes, dataLen, data: file.bytes });
      totalFileSize += 2 + nameBytes.length + 4 + file.bytes.length;
    }

    const combined = new Uint8Array(textBytes.length + 4 + 1 + totalFileSize);
    let offset = 0;
    combined.set(textBytes, offset); offset += textBytes.length;
    combined.set(separator, offset); offset += 4;
    combined[offset] = files.length; offset += 1;
    for (const chunk of fileChunks) {
      combined.set(chunk.nameLen, offset); offset += 2;
      combined.set(chunk.nameBytes, offset); offset += chunk.nameBytes.length;
      combined.set(chunk.dataLen, offset); offset += 4;
      combined.set(chunk.data, offset); offset += chunk.data.length;
    }
    return combined;
  }

  async function submit() {
    error = "";
    submitting = true;
    try {
      const solutionBytes = buildSolutionBytes();

      if (isBestOfPool) {
        // Commit phase: hash(solution + salt)
        salt = generateSalt();
        const saltBytes = new TextEncoder().encode(salt);
        const combined = new Uint8Array(solutionBytes.length + saltBytes.length);
        combined.set(solutionBytes, 0);
        combined.set(saltBytes, solutionBytes.length);

        const hashBuffer = await crypto.subtle.digest('SHA-256', combined);
        const hash = Array.from(new Uint8Array(hashBuffer));

        await backend.commit(bounty.id, hash);
        // Store solution + salt locally for reveal later
        // Use chunked btoa to avoid stack overflow on large arrays
        let binary = '';
        const chunkSize = 8192;
        for (let i = 0; i < solutionBytes.length; i += chunkSize) {
          binary += String.fromCharCode.apply(null, solutionBytes.subarray(i, i + chunkSize));
        }
        localStorage.setItem(`bobounty_solution_${bounty.id}`, JSON.stringify({
          title, description,
          fileNames: files.map(f => f.name),
          salt,
          solutionBase64: btoa(binary),
        }));
        committed = true;
        step = 4; // success
      } else {
        // Direct submit for FirstAccepted / Continuous
        await backend.submit_solution(bounty.id, Array.from(solutionBytes));
        step = 4; // success
      }
    } catch (e) {
      error = parseError(e);
    }
    submitting = false;
  }
</script>

<div class="wizard-overlay">
  <div class="wizard">
    <div class="wizard-header">
      <h2>Submit Solution</h2>
      <button class="close-btn" onclick={onclose}>
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
      </button>
    </div>

    <!-- Progress -->
    {#if step <= 3}
      <div class="progress">
        {#each ["Describe", "Attachments", "Review"] as label, i}
          <div class="prog-step" class:active={step === i + 1} class:done={step > i + 1}>
            <div class="prog-dot">{step > i + 1 ? "✓" : i + 1}</div>
            <span>{label}</span>
          </div>
          {#if i < 2}<div class="prog-line" class:done={step > i + 1}></div>{/if}
        {/each}
      </div>
    {/if}

    <div class="wizard-body">
      {#if step === 1}
        <!-- Step 1: Describe -->
        <div class="step">
          <div class="bounty-context">
            <span class="ctx-label">Submitting to</span>
            <span class="ctx-title">Bounty #{Number(bounty.id)} — {formatTokenAmount(bounty.amount, tokenKey)} {TOKENS[tokenKey].symbol} {#if prices[tokenKey] != null}<span style="color: var(--text-muted); font-size: 13px; font-weight: 400; margin-left: 4px;">{tokenAmountToUsd(bounty.amount, tokenKey, prices)}</span>{/if}</span>
          </div>

          <div class="field">
            <label for="sol-title">Solution Title</label>
            <input id="sol-title" type="text" bind:value={title} placeholder="Brief title of your solution" class="input" />
          </div>

          <div class="field">
            <label for="sol-desc">Description</label>
            <p class="hint">Explain what you've done, how it works, and why it's the best approach.</p>
            <textarea id="sol-desc" rows="6" bind:value={description} placeholder="Describe your solution in detail..." class="textarea"></textarea>
          </div>
        </div>

      {:else if step === 2}
        <!-- Step 2: Files -->
        <div class="step">
          <div class="field">
            <label>Attachments <span class="optional">(optional)</span></label>
            <p class="hint">Upload files, screenshots, or archives related to your solution.</p>

            <label class="file-drop" for="file-input">
              <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
              <span>Click to upload or drag files here</span>
              <span class="file-hint">Max 2MB per file</span>
            </label>
            <input id="file-input" type="file" multiple onchange={handleFileSelect} style="display:none" />

            {#if files.length > 0}
              <div class="file-list">
                {#each files as file, i}
                  <div class="file-item">
                    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>
                    <div class="file-info">
                      <span class="file-name">{file.name}</span>
                      <span class="file-size">{formatSize(file.size)}</span>
                    </div>
                    <button class="file-remove" onclick={() => removeFile(i)}>
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
                    </button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </div>

      {:else if step === 3}
        <!-- Step 3: Review -->
        <div class="step">
          <div class="review-section">
            <span class="rev-label">Solution Title</span>
            <p class="rev-value">{title}</p>
          </div>
          <div class="review-section">
            <span class="rev-label">Description</span>
            <p class="rev-value desc">{description}</p>
          </div>
          {#if files.length > 0}
            <div class="review-section">
              <span class="rev-label">Attachments ({files.length})</span>
              <div class="rev-files">
                {#each files as file}
                  <span class="rev-file">{file.name} ({formatSize(file.size)})</span>
                {/each}
              </div>
            </div>
          {/if}
          <div class="review-section">
            <span class="rev-label">Submission Type</span>
            <p class="rev-value">{isBestOfPool ? "Commit (hash) — you'll reveal later" : "Direct submission"}</p>
          </div>

          {#if isBestOfPool}
            <div class="notice">
              Your solution will be hashed and committed. After the deadline, you'll need to reveal it. <strong>Save your salt!</strong> — it will be stored locally.
            </div>
          {/if}
        </div>

      {:else if step === 4}
        <!-- Success -->
        <div class="step success-step">
          <div class="success-icon">
            <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="var(--green)" stroke-width="2"><path d="M22 11.08V12a10 10 0 1 1-5.93-9.14"/><polyline points="22 4 12 14.01 9 11.01"/></svg>
          </div>
          <h3>{isBestOfPool ? "Solution Committed!" : "Solution Submitted!"}</h3>
          {#if isBestOfPool && salt}
            <p class="success-desc">Your commitment hash has been recorded. Remember to reveal before the deadline.</p>
            <div class="salt-box">
              <span class="salt-label">Your salt (saved locally):</span>
              <code class="salt-value">{salt}</code>
            </div>
          {:else}
            <p class="success-desc">Your solution has been submitted and is now visible to the bounty creator.</p>
          {/if}
        </div>
      {/if}

      {#if error}
        <div class="error-msg">{error}</div>
      {/if}
    </div>

    <!-- Actions -->
    <div class="wizard-actions">
      {#if step <= 3}
        <button class="btn-ghost" onclick={onclose}>Cancel</button>
        <div class="actions-right">
          {#if step > 1}
            <button class="btn-ghost" onclick={back}>Back</button>
          {/if}
          {#if step < 3}
            <button class="btn-primary" onclick={next} disabled={!canNext()}>Continue</button>
          {:else}
            <button class="btn-primary" onclick={submit} disabled={submitting}>
              {submitting ? "Submitting..." : isBestOfPool ? "Commit Solution" : "Submit Solution"}
            </button>
          {/if}
        </div>
      {:else}
        <div></div>
        <button class="btn-primary" onclick={() => { onsubmitted?.(); onclose(); }}>Done</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .wizard-overlay {
    position: fixed; inset: 0; background: rgba(0,0,0,0.7);
    display: flex; align-items: center; justify-content: center;
    z-index: 200; backdrop-filter: blur(4px);
  }

  .wizard {
    background: var(--bg-card); border: 1px solid var(--border);
    border-radius: 20px; width: 600px; max-width: 95vw;
    max-height: 90vh; display: flex; flex-direction: column;
  }

  .wizard-header {
    display: flex; justify-content: space-between; align-items: center;
    padding: 24px 28px 0;
  }
  .wizard-header h2 { font-size: 20px; font-weight: 700; }
  .close-btn { background: none; color: var(--text-muted); transition: color 0.15s; }
  .close-btn:hover { color: var(--text); }

  /* Progress */
  .progress {
    display: flex; align-items: center; justify-content: center;
    padding: 20px 28px 0; gap: 0;
  }
  .prog-step {
    display: flex; flex-direction: column; align-items: center; gap: 4px;
    min-width: 80px;
  }
  .prog-dot {
    width: 28px; height: 28px; border-radius: 50%;
    display: flex; align-items: center; justify-content: center;
    font-size: 12px; font-weight: 700;
    background: var(--bg-input); border: 2px solid var(--border); color: var(--text-muted);
  }
  .prog-step.active .prog-dot { border-color: var(--accent); color: var(--accent); background: rgba(232,185,49,0.1); }
  .prog-step.done .prog-dot { border-color: var(--green); color: var(--green); background: rgba(52,199,89,0.1); }
  .prog-step span { font-size: 11px; color: var(--text-muted); font-weight: 500; }
  .prog-step.active span { color: var(--accent); }
  .prog-step.done span { color: var(--green); }
  .prog-line { flex: 1; height: 2px; background: var(--border); max-width: 60px; }
  .prog-line.done { background: var(--green); }

  .wizard-body { padding: 24px 28px; flex: 1; overflow-y: auto; }

  .step { animation: fadeIn 0.2s ease-out; }
  @keyframes fadeIn { from { opacity: 0; } to { opacity: 1; } }

  .bounty-context {
    background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 12px; padding: 14px 18px; margin-bottom: 20px;
    display: flex; flex-direction: column; gap: 4px;
  }
  .ctx-label { font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.5px; }
  .ctx-title { font-size: 14px; font-weight: 600; color: var(--accent); }

  .field { margin-bottom: 20px; }
  label { display: block; font-size: 12px; font-weight: 600; color: var(--text-dim); text-transform: uppercase; letter-spacing: 0.5px; margin-bottom: 6px; }
  .optional { font-weight: 400; color: var(--text-muted); text-transform: none; }
  .hint { font-size: 12px; color: var(--text-muted); margin-bottom: 8px; }

  .input, .textarea {
    width: 100%; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 10px; padding: 12px 16px; color: var(--text); font-size: 14px; transition: border-color 0.15s;
  }
  .textarea { resize: vertical; line-height: 1.6; }
  .input:focus, .textarea:focus { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-glow); }
  .input::placeholder, .textarea::placeholder { color: var(--text-muted); }

  /* File upload */
  .file-drop {
    display: flex; flex-direction: column; align-items: center; gap: 8px;
    padding: 32px; border: 2px dashed var(--border); border-radius: 14px;
    cursor: pointer; transition: all 0.15s; color: var(--text-muted); text-align: center;
  }
  .file-drop:hover { border-color: var(--accent); color: var(--accent); }
  .file-drop span { font-size: 13px; }
  .file-hint { font-size: 11px !important; color: var(--text-muted) !important; }

  .file-list { display: flex; flex-direction: column; gap: 6px; margin-top: 12px; }
  .file-item {
    display: flex; align-items: center; gap: 10px;
    background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 10px; padding: 10px 14px;
  }
  .file-item svg { color: var(--text-dim); flex-shrink: 0; }
  .file-info { flex: 1; display: flex; flex-direction: column; gap: 1px; }
  .file-name { font-size: 13px; font-weight: 500; }
  .file-size { font-size: 11px; color: var(--text-muted); }
  .file-remove { background: none; color: var(--text-muted); padding: 4px; transition: color 0.15s; }
  .file-remove:hover { color: var(--red); }

  /* Review */
  .review-section { margin-bottom: 18px; }
  .rev-label { font-size: 11px; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.5px; display: block; margin-bottom: 4px; }
  .rev-value { font-size: 14px; color: var(--text); line-height: 1.6; }
  .rev-value.desc { max-height: 120px; overflow-y: auto; white-space: pre-wrap; color: var(--text-dim); font-size: 13px; }
  .rev-files { display: flex; flex-wrap: wrap; gap: 6px; }
  .rev-file { font-size: 12px; background: var(--bg-input); padding: 4px 10px; border-radius: 8px; border: 1px solid var(--border); color: var(--text-dim); }

  .notice {
    background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.15);
    border-radius: 10px; padding: 14px 16px; font-size: 13px; color: var(--accent); line-height: 1.5; margin-top: 8px;
  }

  /* Success */
  .success-step { text-align: center; padding: 20px 0; }
  .success-icon { margin-bottom: 16px; }
  .success-step h3 { font-size: 20px; font-weight: 700; color: var(--green); margin-bottom: 8px; }
  .success-desc { font-size: 14px; color: var(--text-dim); margin-bottom: 16px; }

  .salt-box {
    background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 10px; padding: 14px; text-align: left;
  }
  .salt-label { font-size: 12px; color: var(--text-muted); display: block; margin-bottom: 6px; }
  .salt-value { font-size: 13px; color: var(--accent); word-break: break-all; }

  .error-msg {
    background: rgba(239,68,68,0.08); border: 1px solid rgba(239,68,68,0.2);
    border-radius: 10px; padding: 12px 16px; font-size: 13px; color: var(--red); margin-top: 12px;
  }

  /* Actions */
  .wizard-actions {
    display: flex; justify-content: space-between; align-items: center;
    padding: 16px 28px 24px; border-top: 1px solid var(--border);
  }
  .actions-right { display: flex; gap: 8px; }
</style>
