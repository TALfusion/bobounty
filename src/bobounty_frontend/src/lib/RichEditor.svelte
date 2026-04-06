<script>
  let { value = $bindable(""), placeholder = "", rows = 8, id = "" } = $props();

  let showPreview = $state(false);
  let textareaEl = $state(null);

  function insert(before, after = "") {
    if (!textareaEl) return;
    const start = textareaEl.selectionStart;
    const end = textareaEl.selectionEnd;
    const selected = value.slice(start, end);
    const replacement = before + (selected || "text") + after;
    value = value.slice(0, start) + replacement + value.slice(end);
    // Set cursor after insertion
    setTimeout(() => {
      textareaEl.focus();
      const pos = start + before.length + (selected || "text").length + after.length;
      textareaEl.setSelectionRange(start + before.length, start + before.length + (selected || "text").length);
    }, 0);
  }

  function insertLine(prefix) {
    if (!textareaEl) return;
    const start = textareaEl.selectionStart;
    // Find start of current line
    const lineStart = value.lastIndexOf('\n', start - 1) + 1;
    value = value.slice(0, lineStart) + prefix + value.slice(lineStart);
    setTimeout(() => {
      textareaEl.focus();
      textareaEl.setSelectionRange(lineStart + prefix.length, lineStart + prefix.length);
    }, 0);
  }

  function renderMarkdown(text) {
    if (!text) return '<p style="color: var(--text-muted)">Nothing to preview</p>';
    let html = text
      // Code blocks
      .replace(/```(\w*)\n([\s\S]*?)```/g, '<pre><code>$2</code></pre>')
      // Inline code
      .replace(/`([^`]+)`/g, '<code class="inline">$1</code>')
      // Headers
      .replace(/^### (.+)$/gm, '<h4>$1</h4>')
      .replace(/^## (.+)$/gm, '<h3>$1</h3>')
      .replace(/^# (.+)$/gm, '<h2>$1</h2>')
      // Bold & italic
      .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
      .replace(/\*(.+?)\*/g, '<em>$1</em>')
      // Links
      .replace(/\[([^\]]+)\]\(([^)]+)\)/g, '<a href="$2" target="_blank">$1</a>')
      // Unordered lists
      .replace(/^[-*] (.+)$/gm, '<li>$1</li>')
      // Ordered lists
      .replace(/^\d+\. (.+)$/gm, '<li>$1</li>')
      // Paragraphs (lines not already wrapped)
      .replace(/^(?!<[hluop]|<li|<pre|<code)(.+)$/gm, '<p>$1</p>')
      // Wrap consecutive <li> in <ul>
      .replace(/(<li>.*<\/li>\n?)+/g, '<ul>$&</ul>')
      // Line breaks
      .replace(/\n\n/g, '');
    return html;
  }

  const tools = [
    { icon: "H", label: "Heading", action: () => insertLine("## ") },
    { icon: "B", label: "Bold", action: () => insert("**", "**"), style: "font-weight:700" },
    { icon: "I", label: "Italic", action: () => insert("*", "*"), style: "font-style:italic" },
    { icon: "—", label: "List", action: () => insertLine("- ") },
    { icon: "1.", label: "Numbered", action: () => insertLine("1. ") },
    { icon: "<>", label: "Code", action: () => insert("`", "`") },
    { icon: "```", label: "Code block", action: () => insert("```\n", "\n```") },
    { icon: "↗", label: "Link", action: () => insert("[", "](https://)") },
  ];
</script>

<div class="editor">
  <div class="toolbar">
    <div class="tool-group">
      {#each tools as tool}
        <button
          class="tool-btn"
          title={tool.label}
          style={tool.style || ""}
          onclick={tool.action}
          type="button"
        >{tool.icon}</button>
      {/each}
    </div>
    <button
      class="preview-toggle"
      class:active={showPreview}
      onclick={() => showPreview = !showPreview}
      type="button"
    >
      {showPreview ? "Edit" : "Preview"}
    </button>
  </div>

  {#if showPreview}
    <div class="preview" style="min-height: {rows * 1.5}em">
      {@html renderMarkdown(value)}
    </div>
  {:else}
    <textarea
      {id}
      bind:this={textareaEl}
      bind:value
      {placeholder}
      {rows}
      class="editor-textarea"
    ></textarea>
  {/if}
</div>

<style>
  .editor {
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
    background: var(--bg-input);
    transition: border-color 0.15s;
  }

  .editor:focus-within {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-glow);
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 6px 10px;
    background: rgba(255,255,255,0.02);
    border-bottom: 1px solid var(--border);
  }

  .tool-group {
    display: flex;
    gap: 2px;
  }

  .tool-btn {
    background: none;
    color: var(--text-muted);
    font-size: 12px;
    font-weight: 500;
    padding: 4px 8px;
    border-radius: 6px;
    transition: all 0.12s;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    min-width: 28px;
    text-align: center;
  }

  .tool-btn:hover {
    background: rgba(232,185,49,0.06);
    color: var(--text);
  }

  .preview-toggle {
    background: none;
    color: var(--text-muted);
    font-size: 11px;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 6px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
    transition: all 0.12s;
  }

  .preview-toggle:hover { color: var(--text); }
  .preview-toggle.active { color: var(--accent); background: rgba(232,185,49,0.08); }

  .editor-textarea {
    width: 100%;
    background: transparent;
    border: none;
    padding: 14px 16px;
    color: var(--text);
    font-size: 14px;
    line-height: 1.7;
    resize: vertical;
    font-family: 'JetBrains Mono', 'Fira Code', monospace;
    font-size: 13px;
  }

  .editor-textarea:focus { outline: none; }
  .editor-textarea::placeholder { color: var(--text-muted); }

  .preview {
    padding: 16px 18px;
    color: var(--text);
    font-size: 14px;
    line-height: 1.7;
    overflow-y: auto;
  }

  .preview :global(h2) { font-size: 20px; font-weight: 700; margin: 16px 0 8px; color: var(--text); }
  .preview :global(h3) { font-size: 17px; font-weight: 600; margin: 14px 0 6px; color: var(--text); }
  .preview :global(h4) { font-size: 15px; font-weight: 600; margin: 12px 0 4px; color: var(--text-dim); }
  .preview :global(p) { margin-bottom: 8px; color: var(--text-dim); }
  .preview :global(strong) { color: var(--text); font-weight: 600; }
  .preview :global(em) { font-style: italic; }
  .preview :global(a) { color: var(--accent); text-decoration: underline; }
  .preview :global(ul) { padding-left: 20px; margin-bottom: 8px; }
  .preview :global(li) { color: var(--text-dim); margin-bottom: 4px; }
  .preview :global(pre) {
    background: rgba(0,0,0,0.3);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 12px 14px;
    margin: 8px 0;
    overflow-x: auto;
  }
  .preview :global(code) { font-family: 'JetBrains Mono', 'Fira Code', monospace; font-size: 13px; }
  .preview :global(code.inline) {
    background: rgba(232,185,49,0.06);
    padding: 2px 6px;
    border-radius: 4px;
    font-size: 12px;
  }
</style>
