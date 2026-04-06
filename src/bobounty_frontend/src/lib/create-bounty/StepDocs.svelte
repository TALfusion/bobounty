<script>
  import { onMount, onDestroy, tick } from 'svelte';
  import { Editor } from '@tiptap/core';
  import StarterKit from '@tiptap/starter-kit';
  import Placeholder from '@tiptap/extension-placeholder';
  import Link from '@tiptap/extension-link';
  import Underline from '@tiptap/extension-underline';
  import TaskList from '@tiptap/extension-task-list';
  import TaskItem from '@tiptap/extension-task-item';

  let { draft, onvalidate } = $props();

  let editorEl = $state(null);
  let bubbleEl = $state(null);
  let editor = $state(null);
  let mode = $state("write");
  let dragOver = $state(false);
  let attachments = $state(draft.attachments || []);
  let links = $state(draft.links || []);
  let newLinkLabel = $state("");
  let newLinkUrl = $state("");

  // Slash command state
  let showSlash = $state(false);
  let slashQuery = $state("");
  let slashIdx = $state(0);
  let slashPos = $state({ top: 0, left: 0 });

  // Link input modal (replaces prompt())
  let showLinkInput = $state(false);
  let linkInputUrl = $state("");

  // Bubble menu state
  let showBubble = $state(false);
  let bubblePos = $state({ top: 0, left: 0 });
  let bIsBold = $state(false);
  let bIsItalic = $state(false);
  let bIsUnderline = $state(false);
  let bIsCode = $state(false);
  let bIsLink = $state(false);

  if (!draft.docs) draft.docs = "";
  let isValid = $derived((draft.docs && draft.docs.replace(/<[^>]*>/g, '').trim().length > 0) || attachments.length > 0);
  $effect(() => { onvalidate(isValid); });
  $effect(() => { draft.attachments = attachments; });
  $effect(() => { draft.links = links; });

  function addLink() {
    const url = newLinkUrl.trim();
    const label = newLinkLabel.trim() || url;
    if (!url) return;
    links = [...links, { label, url }];
    newLinkLabel = "";
    newLinkUrl = "";
  }

  function removeLink(idx) {
    links = links.filter((_, i) => i !== idx);
  }

  function getLinkIcon(url) {
    if (url.includes('github.com')) return 'GH';
    if (url.includes('figma.com')) return 'FG';
    if (url.includes('notion.so') || url.includes('notion.site')) return 'NT';
    if (url.includes('docs.google')) return 'GD';
    if (url.includes('drive.google')) return 'GD';
    if (url.includes('youtube.com') || url.includes('youtu.be')) return '▶️';
    if (url.includes('twitter.com') || url.includes('x.com')) return 'X';
    if (url.includes('discord')) return 'DC';
    if (url.includes('telegram')) return 'TG';
    return '#';
  }

  const slashCommands = [
    { label: "Heading 1", desc: "Large section heading", icon: "H1", action: (e) => e.chain().focus().toggleHeading({ level: 1 }).run() },
    { label: "Heading 2", desc: "Medium section heading", icon: "H2", action: (e) => e.chain().focus().toggleHeading({ level: 2 }).run() },
    { label: "Heading 3", desc: "Small section heading", icon: "H3", action: (e) => e.chain().focus().toggleHeading({ level: 3 }).run() },
    { label: "Bullet List", desc: "Unordered list", icon: "•", action: (e) => e.chain().focus().toggleBulletList().run() },
    { label: "Numbered List", desc: "Ordered list", icon: "1.", action: (e) => e.chain().focus().toggleOrderedList().run() },
    { label: "Task List", desc: "Checklist with checkboxes", icon: "[ ]", action: (e) => e.chain().focus().toggleTaskList().run() },
    { label: "Quote", desc: "Blockquote for callouts", icon: "\"", action: (e) => e.chain().focus().toggleBlockquote().run() },
    { label: "Code Block", desc: "Code snippet", icon: "⌨", action: (e) => e.chain().focus().toggleCodeBlock().run() },
    { label: "Divider", desc: "Horizontal line", icon: "—", action: (e) => e.chain().focus().setHorizontalRule().run() },
  ];

  let filteredSlash = $derived(
    slashCommands.filter(c => !slashQuery || c.label.toLowerCase().includes(slashQuery.toLowerCase()))
  );

  onMount(() => {
    editor = new Editor({
      element: editorEl,
      extensions: [
        StarterKit.configure({
          heading: { levels: [1, 2, 3] },
        }),
        Placeholder.configure({
          placeholder: ({ node }) => {
            if (node.type.name === 'heading') return 'Heading';
            return "Type '/' for commands...";
          },
        }),
        Link.configure({ openOnClick: false }),
        Underline,
        TaskList,
        TaskItem.configure({ nested: true }),
      ],
      content: draft.docs || '<p></p>',
      onUpdate: ({ editor: e }) => {
        draft.docs = e.getHTML();
      },
      onSelectionUpdate: ({ editor: e }) => {
        updateBubble(e);
      },
      onTransaction: ({ editor: e }) => {
        updateBubble(e);
      },
    });

    // Listen for / key to trigger slash commands
    editorEl.addEventListener('keydown', handleEditorKeydown);
  });

  onDestroy(() => {
    editorEl?.removeEventListener('keydown', handleEditorKeydown);
    editor?.destroy();
  });

  function handleEditorKeydown(e) {
    if (showSlash) {
      if (e.key === 'ArrowDown') { e.preventDefault(); slashIdx = Math.min(slashIdx + 1, filteredSlash.length - 1); return; }
      if (e.key === 'ArrowUp') { e.preventDefault(); slashIdx = Math.max(slashIdx - 1, 0); return; }
      if (e.key === 'Enter') {
        e.preventDefault();
        if (filteredSlash[slashIdx]) execSlashCommand(filteredSlash[slashIdx]);
        return;
      }
      if (e.key === 'Escape') { e.preventDefault(); showSlash = false; return; }
      // Update query on next tick
      setTimeout(() => {
        const text = getTextBeforeCursor();
        const slashMatch = text?.match(/\/([a-zA-Z0-9]*)$/);
        if (slashMatch) { slashQuery = slashMatch[1]; slashIdx = 0; }
        else { showSlash = false; }
      }, 0);
      return;
    }

    if (e.key === '/' && !e.ctrlKey && !e.metaKey) {
      // Check if at start of empty block
      const text = getTextBeforeCursor();
      if (text === '' || text === undefined) {
        setTimeout(() => {
          showSlash = true;
          slashQuery = "";
          slashIdx = 0;
          positionSlash();
        }, 10);
      }
    }
  }

  function getTextBeforeCursor() {
    if (!editor) return '';
    const { from } = editor.state.selection;
    const textBefore = editor.state.doc.textBetween(
      Math.max(0, from - 50), from, '\n'
    );
    return textBefore;
  }

  function positionSlash() {
    if (!editor) return;
    const { view } = editor;
    const coords = view.coordsAtPos(editor.state.selection.from);
    const editorRect = editorEl.getBoundingClientRect();
    slashPos = {
      top: coords.bottom - editorRect.top + 4,
      left: coords.left - editorRect.left,
    };
  }

  function execSlashCommand(cmd) {
    // Delete the "/" character
    const { from } = editor.state.selection;
    const text = getTextBeforeCursor();
    const deleteFrom = from - (text.match(/\/[a-zA-Z0-9]*$/)?.[0]?.length || 1);
    editor.chain().focus().deleteRange({ from: deleteFrom, to: from }).run();
    cmd.action(editor);
    showSlash = false;
  }

  function updateBubble(e) {
    const { from, to, empty } = e.state.selection;
    if (empty || to - from < 1) {
      showBubble = false;
      return;
    }
    bIsBold = e.isActive('bold');
    bIsItalic = e.isActive('italic');
    bIsUnderline = e.isActive('underline');
    bIsCode = e.isActive('code');
    bIsLink = e.isActive('link');
    showBubble = true;

    // Position
    const { view } = e;
    const start = view.coordsAtPos(from);
    const end = view.coordsAtPos(to);
    const editorRect = editorEl.getBoundingClientRect();
    bubblePos = {
      top: start.top - editorRect.top - 44,
      left: (start.left + end.right) / 2 - editorRect.left,
    };
  }

  function bubbleAction(action) {
    action();
    editor?.commands.focus();
  }

  function setLink() {
    if (bIsLink) {
      editor?.chain().focus().unsetLink().run();
    } else {
      linkInputUrl = "";
      showLinkInput = true;
    }
  }

  function applyLink() {
    const url = linkInputUrl.trim();
    if (url) {
      editor?.chain().focus().setLink({ href: url }).run();
    }
    showLinkInput = false;
    linkInputUrl = "";
  }

  function cancelLink() {
    showLinkInput = false;
    linkInputUrl = "";
    editor?.commands.focus();
  }

  function applyTemplate(tmpl) {
    const templates = {
      task: '<h2>Overview</h2><p>What needs to be done and why.</p><h2>Requirements</h2><ul><li>Requirement 1</li><li>Requirement 2</li></ul><h2>Deliverables</h2><p>What should be submitted?</p><h2>Acceptance Criteria</h2><ul><li>Criteria 1</li><li>Criteria 2</li></ul>',
      bug: '<h2>Bug Description</h2><p>What is broken?</p><h2>Steps to Reproduce</h2><ol><li>Step 1</li><li>Step 2</li></ol><h2>Expected Behavior</h2><p>What should happen?</p><h2>Actual Behavior</h2><p>What happens instead?</p>',
      research: '<h2>Research Question</h2><p>What needs to be investigated?</p><h2>Background</h2><p>Context and existing work.</p><h2>Scope</h2><ul><li>In scope</li><li>Out of scope</li></ul><h2>Expected Output</h2><p>Report format, length, sources.</p>',
      design: '<h2>Design Brief</h2><p>What needs to be designed?</p><h2>Specifications</h2><ul><li>Dimensions / formats</li><li>File types needed</li></ul><h2>Examples</h2><p>Links or descriptions of similar work.</p>',
    };
    if (editor && templates[tmpl]) {
      editor.commands.setContent(templates[tmpl]);
      draft.docs = editor.getHTML();
    }
  }

  // File handling
  function handleFiles(fileList) {
    for (const file of fileList) {
      if (file.size > 5 * 1024 * 1024) continue;
      const reader = new FileReader();
      reader.onload = () => { attachments = [...attachments, { name: file.name, size: file.size, type: file.type, data: reader.result }]; };
      reader.readAsDataURL(file);
    }
  }
  function handleDrop(e) { e.preventDefault(); dragOver = false; if (e.dataTransfer?.files?.length) handleFiles(e.dataTransfer.files); }
  function selectFiles(e) { if (e.target.files) handleFiles(e.target.files); e.target.value = ''; }
  function removeAttachment(idx) { attachments = attachments.filter((_, i) => i !== idx); }
  function formatSize(b) { return b < 1024 ? b + ' B' : b < 1048576 ? (b/1024).toFixed(1) + ' KB' : (b/1048576).toFixed(1) + ' MB'; }
  function getFileIcon(t) { return t?.startsWith('image/') ? 'IMG' : t?.includes('pdf') ? 'PDF' : t?.includes('zip') ? 'ZIP' : 'FILE'; }
</script>

<div class="docs-step">
  <!-- Mode tabs -->
  <div class="mode-bar">
    <button class="mode-tab" class:active={mode === 'write'} onclick={() => mode = 'write'}>Write</button>
    <button class="mode-tab" class:active={mode === 'files'} onclick={() => mode = 'files'}>
      Files {#if attachments.length > 0}<span class="badge">{attachments.length}</span>{/if}
    </button>
    <button class="mode-tab" class:active={mode === 'links'} onclick={() => mode = 'links'}>
      Links {#if links.length > 0}<span class="badge">{links.length}</span>{/if}
    </button>
  </div>

  {#if mode === 'write'}
    <!-- Empty state with templates -->
    {#if !draft.docs || draft.docs.replace(/<[^>]*>/g, '').trim().length < 3}
      <div class="empty-state">
        <p class="empty-text">Start from a template or just start typing</p>
        <div class="template-cards">
          <button class="tcard" onclick={() => applyTemplate('task')}>
            <svg class="tcard-icon" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M9 12l2 2 4-4"/></svg>
            <span class="tcard-label">Task</span>
          </button>
          <button class="tcard" onclick={() => applyTemplate('bug')}>
            <svg class="tcard-icon" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="6" width="8" height="14" rx="4"/><path d="M19 7l-3 2M5 7l3 2M19 13h-3M5 13h3M19 19l-3-2M5 19l3-2M12 2v4"/></svg>
            <span class="tcard-label">Bug Bounty</span>
          </button>
          <button class="tcard" onclick={() => applyTemplate('research')}>
            <svg class="tcard-icon" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="M21 21l-4.35-4.35"/></svg>
            <span class="tcard-label">Research</span>
          </button>
          <button class="tcard" onclick={() => applyTemplate('design')}>
            <svg class="tcard-icon" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="13.5" cy="6.5" r="0.5" fill="currentColor"/><circle cx="17.5" cy="10.5" r="0.5" fill="currentColor"/><circle cx="8.5" cy="7.5" r="0.5" fill="currentColor"/><circle cx="6.5" cy="12.5" r="0.5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.83 0 1.5-.67 1.5-1.5 0-.39-.15-.74-.39-1.01-.23-.26-.38-.61-.38-.99 0-.83.67-1.5 1.5-1.5H16c3.31 0 6-2.69 6-6 0-5.52-4.5-10-10-10z"/></svg>
            <span class="tcard-label">Design</span>
          </button>
        </div>
      </div>
    {/if}

    <!-- Editor -->
    <div class="editor-area">
      <div bind:this={editorEl} class="editor-mount"></div>

      <!-- Floating bubble menu on selection -->
      {#if showBubble}
        <div class="bubble" style="top:{bubblePos.top}px; left:{bubblePos.left}px" bind:this={bubbleEl}>
          <button class="bb" class:on={bIsBold} aria-label="Bold" onmousedown={(e) => { e.preventDefault(); bubbleAction(() => editor.chain().focus().toggleBold().run()); }}>B</button>
          <button class="bb it" class:on={bIsItalic} aria-label="Italic" onmousedown={(e) => { e.preventDefault(); bubbleAction(() => editor.chain().focus().toggleItalic().run()); }}>I</button>
          <button class="bb ul" class:on={bIsUnderline} aria-label="Underline" onmousedown={(e) => { e.preventDefault(); bubbleAction(() => editor.chain().focus().toggleUnderline().run()); }}>U</button>
          <button class="bb" class:on={bIsCode} aria-label="Code" onmousedown={(e) => { e.preventDefault(); bubbleAction(() => editor.chain().focus().toggleCode().run()); }}>&lt;&gt;</button>
          <span class="bb-sep"></span>
          <button class="bb" class:on={bIsLink} aria-label="Link" onmousedown={(e) => { e.preventDefault(); setLink(); }}>↗</button>
        </div>
      {/if}

      <!-- Link URL input (replaces browser prompt) -->
      {#if showLinkInput}
        <div class="link-input-bar">
          <input
            type="url"
            bind:value={linkInputUrl}
            placeholder="https://..."
            onkeydown={(e) => { if (e.key === 'Enter') { e.preventDefault(); applyLink(); } if (e.key === 'Escape') cancelLink(); }}
          />
          <button class="link-apply" onclick={applyLink}>Apply</button>
          <button class="link-cancel" onclick={cancelLink}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
          </button>
        </div>
      {/if}

      <!-- Slash command palette -->
      {#if showSlash}
        <div class="slash" style="top:{slashPos.top}px; left:{slashPos.left}px">
          <div class="slash-header">Commands</div>
          {#each filteredSlash as cmd, i}
            <button
              class="slash-item" class:selected={i === slashIdx}
              onmousedown={(e) => { e.preventDefault(); execSlashCommand(cmd); }}
            >
              <span class="slash-icon">{cmd.icon}</span>
              <div class="slash-text">
                <span class="slash-label">{cmd.label}</span>
                <span class="slash-desc">{cmd.desc}</span>
              </div>
            </button>
          {/each}
          {#if filteredSlash.length === 0}
            <div class="slash-empty">No matching commands</div>
          {/if}
        </div>
      {/if}
    </div>

    <div class="editor-hint">
      Type <kbd>/</kbd> for commands &middot; Select text to format
    </div>

  {:else if mode === 'files'}
    <!-- Files -->
    <div class="files-area"
      ondrop={handleDrop}
      ondragover={(e) => { e.preventDefault(); dragOver = true; }}
      ondragleave={() => dragOver = false}
      class:drag-over={dragOver}
    >
      <label class="drop" for="doc-file">
        <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>
        <span>Drop files here or click to browse</span>
        <small>Up to 5MB per file</small>
      </label>
      <input id="doc-file" type="file" multiple onchange={selectFiles} hidden />

      {#if attachments.length > 0}
        <div class="flist">
          {#each attachments as file, i}
            <div class="fcard">
              <span class="ficon">{getFileIcon(file.type)}</span>
              <div class="fmeta">
                <span class="fname">{file.name}</span>
                <span class="fsize">{formatSize(file.size)}</span>
              </div>
              {#if file.type?.startsWith('image/')}
                <img src={file.data} alt="" class="fthumb" />
              {/if}
              <button class="fremove" onclick={() => removeAttachment(i)}>✕</button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

  {:else if mode === 'links'}
    <!-- Links -->
    <div class="links-area">
      <div class="link-form">
        <input class="link-input" type="text" bind:value={newLinkLabel} placeholder="Label (e.g. GitHub Repo)" />
        <input class="link-input url" type="url" bind:value={newLinkUrl} placeholder="https://..." onkeydown={(e) => { if (e.key === 'Enter') addLink(); }} />
        <button class="link-add" onclick={addLink} disabled={!newLinkUrl.trim()}>Add</button>
      </div>

      {#if links.length > 0}
        <div class="link-list">
          {#each links as link, i}
            <div class="link-card">
              <span class="link-icon">{getLinkIcon(link.url)}</span>
              <div class="link-info">
                <span class="link-label">{link.label}</span>
                <a class="link-url" href={link.url} target="_blank" rel="noopener">{link.url}</a>
              </div>
              <button class="link-remove" onclick={() => removeLink(i)}>✕</button>
            </div>
          {/each}
        </div>
      {:else}
        <p class="no-links">No links added. Add GitHub repos, Figma files, docs, or any reference.</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .docs-step { display: flex; flex-direction: column; height: 100%; }

  /* Mode bar */
  .mode-bar { display: flex; gap: 0; border-bottom: 1px solid var(--border); padding: 0 4px; }
  .mode-tab {
    padding: 10px 20px; background: none; font-size: 13px; font-weight: 500;
    color: var(--text-muted); border-bottom: 2px solid transparent;
    margin-bottom: -1px; transition: all 0.15s;
  }
  .mode-tab:hover { color: var(--text); }
  .mode-tab.active { color: var(--text); border-bottom-color: var(--accent); }
  .badge { background: var(--accent); color: #000; font-size: 10px; font-weight: 700; padding: 1px 6px; border-radius: 10px; margin-left: 4px; }

  /* Empty state */
  .empty-state { padding: 24px; text-align: center; }
  .empty-text { font-size: 14px; color: var(--text-muted); margin-bottom: 16px; }
  .template-cards { display: flex; gap: 10px; justify-content: center; flex-wrap: wrap; }
  .tcard {
    display: flex; flex-direction: column; align-items: center; gap: 8px;
    padding: 18px 24px; background: var(--bg-input); border: 1px solid var(--border);
    border-radius: 12px; transition: all 0.15s; min-width: 100px;
  }
  .tcard:hover { border-color: var(--accent); transform: translateY(-2px); box-shadow: 0 4px 16px rgba(0,0,0,0.2); }
  .tcard-icon { font-size: 24px; }
  .tcard-label { font-size: 12px; font-weight: 600; color: var(--text-dim); }

  /* Editor */
  .editor-area { flex: 1; overflow-y: auto; position: relative; }

  .editor-mount :global(.tiptap) {
    min-height: 340px; padding: 28px 32px; outline: none;
    color: var(--text); font-size: 16px; line-height: 1.85;
  }

  /* Placeholder */
  .editor-mount :global(.tiptap p.is-editor-empty:first-child::before) {
    content: attr(data-placeholder); color: rgba(255,255,255,0.15);
    pointer-events: none; float: left; height: 0;
  }
  .editor-mount :global(.tiptap .is-empty::before) {
    content: attr(data-placeholder); color: rgba(232,185,49,0.12);
    pointer-events: none; float: left; height: 0;
  }

  /* Typography */
  .editor-mount :global(.tiptap h1) { font-size: 30px; font-weight: 700; margin: 24px 0 12px; color: var(--text); letter-spacing: -0.02em; }
  .editor-mount :global(.tiptap h2) { font-size: 23px; font-weight: 700; margin: 20px 0 10px; color: var(--text); }
  .editor-mount :global(.tiptap h3) { font-size: 18px; font-weight: 600; margin: 16px 0 8px; color: #eee; }
  .editor-mount :global(.tiptap p) { margin-bottom: 8px; }
  .editor-mount :global(.tiptap ul), .editor-mount :global(.tiptap ol) { padding-left: 24px; margin: 4px 0 8px; }
  .editor-mount :global(.tiptap li) { margin-bottom: 2px; }
  .editor-mount :global(.tiptap li p) { margin-bottom: 2px; }
  .editor-mount :global(.tiptap li::marker) { color: var(--accent); }
  .editor-mount :global(.tiptap blockquote) {
    border-left: 3px solid var(--accent); padding: 4px 16px; margin: 12px 0;
    background: rgba(232,185,49,0.03); border-radius: 0 8px 8px 0;
  }
  .editor-mount :global(.tiptap blockquote p) { color: var(--text-dim); }
  .editor-mount :global(.tiptap pre) {
    background: rgba(0,0,0,0.4); border: 1px solid rgba(232,185,49,0.06);
    border-radius: 10px; padding: 16px 20px; margin: 12px 0;
    font-family: 'JetBrains Mono', 'Fira Code', monospace; font-size: 13.5px; overflow-x: auto;
  }
  .editor-mount :global(.tiptap code) {
    font-family: 'JetBrains Mono', monospace;
    background: rgba(232,185,49,0.06); padding: 2px 6px; border-radius: 4px; font-size: 14px;
  }
  .editor-mount :global(.tiptap pre code) { background: none; padding: 0; font-size: 13.5px; }
  .editor-mount :global(.tiptap a) { color: var(--accent); text-decoration: underline; }
  .editor-mount :global(.tiptap hr) { border: none; border-top: 1px solid rgba(232,185,49,0.08); margin: 24px 0; }
  .editor-mount :global(.tiptap strong) { font-weight: 600; color: var(--text); }

  /* Task list */
  .editor-mount :global(.tiptap ul[data-type="taskList"]) { padding-left: 4px; list-style: none; }
  .editor-mount :global(.tiptap ul[data-type="taskList"] li) { display: flex; align-items: flex-start; gap: 8px; }
  .editor-mount :global(.tiptap ul[data-type="taskList"] li label) { margin-top: 4px; }
  .editor-mount :global(.tiptap ul[data-type="taskList"] input[type="checkbox"]) {
    width: 16px; height: 16px; accent-color: var(--accent); cursor: pointer; margin-top: 3px;
  }

  /* Bubble menu */
  .bubble {
    position: absolute; z-index: 100; transform: translateX(-50%);
    background: #1e1f2e; border: 1px solid rgba(232,185,49,0.12);
    border-radius: 10px; padding: 4px; display: flex; gap: 2px;
    box-shadow: 0 8px 30px rgba(0,0,0,0.5);
    animation: bubbleIn 0.1s ease-out;
  }
  @keyframes bubbleIn { from { opacity: 0; transform: translateX(-50%) translateY(4px); } to { opacity: 1; transform: translateX(-50%) translateY(0); } }

  .bb {
    background: none; color: var(--text-muted); padding: 6px 10px;
    border-radius: 6px; font-size: 13px; transition: all 0.1s; min-width: 32px; text-align: center;
  }
  .bb:hover { background: rgba(232,185,49,0.08); color: var(--text); }
  .bb.on { background: rgba(232,185,49,0.2); color: var(--accent); }
  .bb.it { font-style: italic; }
  .bb.ul { text-decoration: underline; }
  .bb-sep { width: 1px; background: rgba(232,185,49,0.1); margin: 4px 2px; }

  /* Slash commands */
  .slash {
    position: absolute; z-index: 100;
    background: #1e1f2e; border: 1px solid rgba(232,185,49,0.1);
    border-radius: 12px; padding: 6px; min-width: 240px; max-height: 320px; overflow-y: auto;
    box-shadow: 0 12px 40px rgba(0,0,0,0.5);
    animation: slashIn 0.12s ease-out;
  }
  @keyframes slashIn { from { opacity: 0; transform: translateY(-8px); } to { opacity: 1; transform: translateY(0); } }

  .slash-header { font-size: 10px; font-weight: 700; color: var(--text-muted); text-transform: uppercase; letter-spacing: 0.6px; padding: 6px 10px 4px; }

  .slash-item {
    display: flex; align-items: center; gap: 12px; width: 100%; text-align: left;
    padding: 8px 10px; background: none; border-radius: 8px; transition: background 0.08s;
  }
  .slash-item:hover, .slash-item.selected { background: rgba(232,185,49,0.1); }

  .slash-icon {
    width: 36px; height: 36px; display: flex; align-items: center; justify-content: center;
    background: rgba(232,185,49,0.04); border: 1px solid rgba(232,185,49,0.06);
    border-radius: 8px; font-size: 13px; font-weight: 700; color: var(--text-dim);
    font-family: monospace; flex-shrink: 0;
  }
  .slash-text { display: flex; flex-direction: column; gap: 1px; }
  .slash-label { font-size: 13px; font-weight: 500; color: var(--text); }
  .slash-desc { font-size: 11px; color: var(--text-muted); }
  .slash-empty { padding: 12px; text-align: center; font-size: 12px; color: var(--text-muted); }

  /* Hint */
  .editor-hint {
    padding: 8px 20px; font-size: 11px; color: rgba(255,255,255,0.2);
    border-top: 1px solid rgba(232,185,49,0.04);
  }
  .editor-hint kbd {
    background: rgba(232,185,49,0.06); border: 1px solid rgba(232,185,49,0.08);
    border-radius: 3px; padding: 1px 5px; font-size: 10px; font-family: monospace;
  }

  /* Files */
  .files-area { flex: 1; padding: 20px; overflow-y: auto; }
  .drop {
    display: flex; flex-direction: column; align-items: center; gap: 10px;
    padding: 40px; border: 2px dashed var(--border); border-radius: 14px;
    cursor: pointer; transition: all 0.15s; color: var(--text-muted); text-align: center;
  }
  .drop:hover, .drag-over .drop { border-color: var(--accent); color: var(--accent); }
  .drop span { font-size: 14px; }
  .drop small { font-size: 12px; color: var(--text-muted); }

  .flist { display: flex; flex-direction: column; gap: 8px; margin-top: 16px; }
  .fcard { display: flex; align-items: center; gap: 12px; background: var(--bg-input); border: 1px solid var(--border); border-radius: 12px; padding: 12px 16px; }
  .ficon { font-size: 20px; }
  .fmeta { flex: 1; min-width: 0; }
  .fname { display: block; font-size: 13px; font-weight: 500; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .fsize { font-size: 11px; color: var(--text-muted); }
  .fthumb { width: 44px; height: 44px; object-fit: cover; border-radius: 8px; }
  .fremove { background: none; color: var(--text-muted); font-size: 14px; padding: 4px 8px; border-radius: 6px; transition: all 0.15s; }
  .fremove:hover { color: var(--red); background: rgba(239,68,68,0.1); }

  /* Links */
  .links-area { flex: 1; padding: 20px; overflow-y: auto; }

  .link-form { display: flex; gap: 8px; margin-bottom: 16px; }
  .link-input {
    background: var(--bg-input); border: 1px solid var(--border); border-radius: 10px;
    padding: 10px 14px; color: var(--text); font-size: 13px; transition: border-color 0.15s;
  }
  .link-input:focus { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-glow); }
  .link-input::placeholder { color: var(--text-muted); }
  .link-input:first-child { width: 35%; }
  .link-input.url { flex: 1; }
  .link-add {
    background: var(--accent); color: #000; font-size: 13px; font-weight: 600;
    padding: 10px 20px; border-radius: 10px; white-space: nowrap; transition: opacity 0.15s;
  }
  .link-add:disabled { opacity: 0.3; }
  .link-add:hover:not(:disabled) { opacity: 0.85; }

  .link-list { display: flex; flex-direction: column; gap: 8px; }
  .link-card {
    display: flex; align-items: center; gap: 12px;
    background: var(--bg-input); border: 1px solid var(--border); border-radius: 12px; padding: 12px 16px;
  }
  .link-icon { font-size: 20px; flex-shrink: 0; }
  .link-info { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .link-label { font-size: 13px; font-weight: 500; color: var(--text); }
  .link-url { font-size: 11px; color: var(--accent); text-decoration: none; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .link-url:hover { text-decoration: underline; }
  .link-remove { background: none; color: var(--text-muted); font-size: 14px; padding: 4px 8px; border-radius: 6px; transition: all 0.15s; }
  .link-remove:hover { color: var(--red); background: rgba(239,68,68,0.1); }

  .no-links { text-align: center; color: var(--text-muted); font-size: 13px; padding: 40px 20px; }

  .link-input-bar {
    position: absolute; top: -44px; left: 50%; transform: translateX(-50%);
    display: flex; gap: 4px; padding: 4px 6px; z-index: 20;
    background: var(--bg-card, #1a1b26); border: 1px solid rgba(232,185,49,0.2);
    border-radius: 8px; box-shadow: 0 4px 16px rgba(0,0,0,0.4);
  }
  .link-input-bar input {
    width: 220px; padding: 4px 8px; font-size: 12px; border-radius: 4px;
    background: var(--bg, #12131e); border: 1px solid rgba(232,185,49,0.1);
    color: var(--text); font-family: inherit;
  }
  .link-input-bar input:focus { outline: none; border-color: var(--accent); }
  .link-apply {
    padding: 4px 10px; font-size: 11px; font-weight: 600; border-radius: 4px;
    background: var(--accent); color: #000; border: none; cursor: pointer;
  }
  .link-cancel { background: none; border: none; color: var(--text-muted); cursor: pointer; padding: 2px; }
  .link-cancel:hover { color: var(--text); }
</style>
