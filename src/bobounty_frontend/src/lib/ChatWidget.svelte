<script>
  let { principal = null, nickname = null } = $props();

  let chatOpen = $state(false);
  let chatMessages = $state([]);
  let chatInput = $state('');
  let chatStarted = $state(false);
  let chatSending = $state(false);
  let chatSessionId = $state('');
  let chatPollInterval = null;
  let chatHidden = $state(false);

  const RELAY_URL = 'https://bobounty-relay.talfusion.workers.dev';

  function getChatSessionId() {
    let id = localStorage.getItem('bobounty_chat_session');
    if (!id) {
      id = 'chat_' + Date.now() + '_' + Math.random().toString(36).slice(2, 8);
      localStorage.setItem('bobounty_chat_session', id);
    }
    chatSessionId = id;
    return id;
  }

  function saveChatMessages() {
    localStorage.setItem('bobounty_chat_messages', JSON.stringify(chatMessages));
  }

  function loadChatMessages() {
    try {
      const saved = localStorage.getItem('bobounty_chat_messages');
      if (saved) {
        chatMessages = JSON.parse(saved);
        chatStarted = chatMessages.length > 0;
      }
    } catch { chatMessages = []; }
  }

  function clearChat() {
    chatMessages = [];
    chatStarted = false;
    chatInput = '';
    localStorage.removeItem('bobounty_chat_messages');
    localStorage.removeItem('bobounty_chat_session');
    getChatSessionId();
    saveChatMessages();
  }

  async function sendChatMessage() {
    const text = chatInput.trim();
    if (!text || chatSending) return;

    chatInput = '';
    chatSending = true;

    const msg = { role: 'user', text, sender: nickname || 'You', time: Date.now() };
    chatMessages = [...chatMessages, msg];
    chatStarted = true;
    saveChatMessages();

    // Auto-reply on first message
    if (chatMessages.filter(m => m.role === 'user').length === 1) {
      setTimeout(() => {
        chatMessages = [...chatMessages, { role: 'admin', text: "Thanks for reaching out! We'll get back to you shortly.", sender: 'BoBounty Bot', time: Date.now() }];
        saveChatMessages();
      }, 800);
    }

    // Send via relay worker (no tokens in frontend)
    try {
      const esc = (s) => (s || '').replace(/[_*[\]()~`>#+=|{}.!-]/g, '\\$&');
      const name = nickname || 'Anonymous';
      const pid = principal || 'not logged in';
      const profileUrl = principal ? `${window.location.origin}/#/profile/${principal}` : '';
      let header = `💬 *BoBounty Support*\n\n👤 *${esc(name)}*\n🆔 \`${pid}\`\n`;
      if (profileUrl) header += `🔗 [Profile](${profileUrl})\n`;
      header += `📋 Session: \`${chatSessionId}\`\n\n`;
      const escaped = esc(text);
      await fetch(`${RELAY_URL}/send`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text: header + escaped }),
      });
    } catch { /* silent */ }

    chatSending = false;
    scrollToBottom();
  }

  async function pollChatMessages() {
    // Direct Telegram mode — replies come through the group, no polling available
    // Future: add relay worker for bidirectional chat
  }

  function playChatSound() {
    try {
      const ctx = new AudioContext();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.connect(gain); gain.connect(ctx.destination);
      osc.frequency.value = 800; osc.type = 'sine';
      gain.gain.setValueAtTime(0.15, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.3);
      osc.start(); osc.stop(ctx.currentTime + 0.3);
    } catch { /* silent */ }
  }

  function toggleChat() {
    chatOpen = !chatOpen;
    if (chatOpen) {
      getChatSessionId();
      loadChatMessages();
      chatPollInterval = setInterval(pollChatMessages, 5000);
      setTimeout(scrollToBottom, 100);
    } else {
      if (chatPollInterval) clearInterval(chatPollInterval);
      chatPollInterval = null;
    }
  }

  function scrollToBottom() {
    setTimeout(() => {
      const body = document.querySelector('.chat-body');
      if (body) body.scrollTop = body.scrollHeight;
    }, 50);
  }

  function handleKeydown(e) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      sendChatMessage();
    }
  }

  let hasAdminReply = $derived(chatMessages.some(m => m.role === 'admin' && m.sender !== 'BoBounty Bot'));
</script>

<div class="chat-widget" class:chat-hidden={chatHidden && !chatOpen}>
  {#if chatOpen}
    <div class="chat-panel">
      <div class="chat-header">
        <div class="chat-header-top">
          <span>BoBounty Support</span>
          <button class="chat-close" onclick={toggleChat}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
          </button>
        </div>
      </div>

      {#if !chatStarted && chatMessages.length === 0}
        <div class="chat-intro">
          <p>Have a question or feedback? We'd love to hear from you.</p>
          {#if nickname}
            <div class="chat-user-info">
              <span class="chat-user-name">{nickname}</span>
              {#if principal}<span class="chat-user-pid">{principal.slice(0, 8)}...{principal.slice(-5)}</span>{/if}
            </div>
          {/if}
        </div>
      {/if}

      <div class="chat-body">
        {#each chatMessages as msg}
          <div class="chat-msg" class:user={msg.role === 'user'} class:admin={msg.role === 'admin'}>
            <span class="chat-sender">{msg.sender}</span>
            <div class="chat-bubble">{msg.text}</div>
          </div>
        {/each}
      </div>

      {#if hasAdminReply}
        <button class="chat-resolved-btn" onclick={clearChat}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><polyline points="20 6 9 17 4 12"/></svg>
          Issue resolved — start new chat
        </button>
      {/if}

      <div class="chat-input-row">
        <textarea
          bind:value={chatInput}
          placeholder="Type a message..."
          rows="1"
          maxlength="500"
          onkeydown={handleKeydown}
        ></textarea>
        <button onclick={sendChatMessage} disabled={chatSending || !chatInput.trim()}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><line x1="22" y1="2" x2="11" y2="13"/><polygon points="22 2 15 22 11 13 2 9 22 2"/></svg>
        </button>
      </div>
    </div>
  {/if}

  <button class="chat-bubble-btn" onclick={toggleChat} title="Support">
    {#if chatOpen}
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M18 6L6 18M6 6l12 12"/></svg>
    {:else}
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
    {/if}
  </button>
</div>

<style>
  .chat-widget { position: fixed; bottom: 1.5rem; right: 1.5rem; z-index: 10000; }

  .chat-bubble-btn {
    width: 52px; height: 52px; border-radius: 50%; border: none;
    background: linear-gradient(135deg, #e8b931, #c89e20); color: var(--text);
    cursor: pointer; display: flex; align-items: center; justify-content: center;
    box-shadow: 0 4px 20px rgba(232,185,49,0.4);
    transition: transform 0.2s, box-shadow 0.2s;
  }
  .chat-bubble-btn:hover { transform: scale(1.08); box-shadow: 0 6px 24px rgba(232,185,49,0.5); }

  .chat-hidden .chat-bubble-btn {
    transform: translateY(80px); opacity: 0; pointer-events: none;
    transition: transform 0.4s ease, opacity 0.3s ease;
  }

  .chat-panel {
    position: absolute; bottom: 64px; right: 0;
    width: min(400px, calc(100vw - 1.5rem)); height: min(520px, 70vh);
    background: #1a1b26; border: 1px solid #2a2b38; border-radius: 16px;
    display: flex; flex-direction: column; overflow: hidden;
    box-shadow: 0 8px 40px rgba(0,0,0,0.5);
    animation: chatSlideUp 0.25s ease-out;
  }
  @keyframes chatSlideUp { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: translateY(0); } }

  .chat-header {
    padding: 0.7rem 1rem 0.5rem;
    background: linear-gradient(135deg, #e8b931, #c89e20); color: var(--text);
  }
  .chat-header-top { display: flex; justify-content: space-between; align-items: center; font-weight: 600; font-size: 0.9rem; }
  .chat-close { background: none; border: none; color: var(--text); cursor: pointer; opacity: 0.8; }
  .chat-close:hover { opacity: 1; }

  .chat-intro { padding: 0.8rem 1rem; }
  .chat-intro p { font-size: 0.82rem; color: #ccc; margin-bottom: 0.8rem; line-height: 1.4; }
  .chat-field { margin-bottom: 0.5rem; }
  .chat-field input {
    width: 100%; padding: 0.5rem 0.7rem; background: #12131e;
    border: 1px solid #2a2b38; border-radius: 8px; color: #e0e0e0; font-size: 0.82rem;
  }
  .chat-field input:focus { outline: none; border-color: #e8b931; }
  .chat-field input::placeholder { color: var(--text-muted); }
  .chat-user-info {
    display: flex; align-items: center; gap: 8px;
    padding: 0.5rem 0.7rem; background: rgba(232,185,49,0.06);
    border: 1px solid rgba(232,185,49,0.15); border-radius: 8px;
  }
  .chat-user-name { font-size: 0.85rem; font-weight: 600; color: #e0e0e0; }
  .chat-user-pid { font-size: 0.72rem; color: #666; font-family: monospace; }

  .chat-body { flex: 1; overflow-y: auto; padding: 0.8rem; display: flex; flex-direction: column; gap: 0.5rem; }
  .chat-msg { display: flex; flex-direction: column; }
  .chat-msg.user { align-items: flex-end; }
  .chat-msg.admin { align-items: flex-start; }
  .chat-bubble {
    max-width: 80%; padding: 0.5rem 0.8rem; border-radius: 12px;
    font-size: 0.82rem; line-height: 1.4; word-wrap: break-word; white-space: pre-wrap;
  }
  .chat-sender { font-size: 0.65rem; font-weight: 600; margin-bottom: 3px; opacity: 0.7; display: block; padding: 0 4px; }
  .chat-msg.user .chat-sender { text-align: right; color: #999; }
  .chat-msg.admin .chat-sender { text-align: left; color: #e8b931; }
  .chat-msg.user .chat-bubble { background: #2a2b38; color: #e0e0e0; border-bottom-right-radius: 4px; }
  .chat-msg.admin .chat-bubble { background: #e8b931; color: var(--text); border-bottom-left-radius: 4px; }

  .chat-resolved-btn {
    display: flex; align-items: center; gap: 0.4rem; justify-content: center;
    width: 100%; padding: 0.4rem; background: transparent;
    border: 1px solid #2a2b38; border-radius: 0; color: #22c55e;
    font-size: 0.7rem; cursor: pointer; transition: all 0.2s;
  }
  .chat-resolved-btn:hover { background: rgba(34,197,94,0.1); }

  .chat-input-row {
    display: flex; gap: 0.4rem; padding: 0.6rem 0.8rem;
    border-top: 1px solid #2a2b38; background: #12131e;
  }
  .chat-input-row textarea {
    flex: 1; padding: 0.5rem 0.7rem; background: #1a1b26;
    border: 1px solid #2a2b38; border-radius: 8px; color: #e0e0e0; font-size: 0.82rem;
    resize: none; font-family: inherit; line-height: 1.4; max-height: 80px; overflow-y: auto;
  }
  .chat-input-row textarea:focus { outline: none; border-color: #e8b931; }
  .chat-input-row textarea::placeholder { color: #444; }
  .chat-input-row button {
    background: #e8b931; border: none; border-radius: 8px; padding: 0.5rem 0.7rem;
    color: var(--text); cursor: pointer; display: flex; align-items: center;
  }
  .chat-input-row button:disabled { opacity: 0.4; cursor: not-allowed; }
  .chat-input-row button:hover:not(:disabled) { background: #c89e20; }

  @media (max-width: 480px) {
    .chat-panel { position: fixed; left: 0.5rem; right: 0.5rem; bottom: 64px; width: auto; max-height: 70vh; }
    .chat-bubble-btn { width: 48px; height: 48px; }
    .chat-widget { right: 0.75rem; bottom: 0.75rem; }
  }
</style>
