<script>
  import { getNotifications, getUnreadCount, markRead, markAllRead, startNotificationPolling, stopNotificationPolling } from './notificationStore.svelte.js';
  import { onMount } from 'svelte';

  let { backend = null, onnavigate = () => {} } = $props();

  let open = $state(false);
  let notifications = $derived(getNotifications());
  let unreadCount = $derived(getUnreadCount());

  $effect(() => {
    if (backend) {
      startNotificationPolling(backend);
    }
    return () => stopNotificationPolling();
  });

  function toggle() {
    open = !open;
  }

  function close() {
    open = false;
  }

  function handleClickOutside(e) {
    if (!e.target.closest('.notif-center')) {
      close();
    }
  }

  onMount(() => {
    document.addEventListener('click', handleClickOutside);
    return () => document.removeEventListener('click', handleClickOutside);
  });

  function handleNotifClick(n) {
    if (!n.read) {
      markRead(backend, [n.id]);
    }
    if (n.bountyId != null) {
      onnavigate(n.bountyId);
      close();
    }
  }

  function doMarkAllRead() {
    markAllRead(backend);
  }

  function timeAgo(nsTimestamp) {
    const ms = nsTimestamp / 1_000_000;
    const diff = Date.now() - ms;
    const secs = Math.floor(diff / 1000);
    if (secs < 60) return 'just now';
    const mins = Math.floor(secs / 60);
    if (mins < 60) return `${mins}m ago`;
    const hours = Math.floor(mins / 60);
    if (hours < 24) return `${hours}h ago`;
    const days = Math.floor(hours / 24);
    return `${days}d ago`;
  }

  function kindIcon(kind) {
    switch (kind) {
      case 'submission_received':
      case 'commitment_received':
      case 'solution_revealed':
        return '📥';
      case 'submission_accepted':
      case 'payment_proposed':
        return '✅';
      case 'submission_rejected':
        return '❌';
      case 'challenge_initiated':
      case 'challenge_confirmed':
      case 'challenge_window_opened':
        return '⚔️';
      case 'evaluator_invited':
      case 'evaluator_accepted':
        return '🔍';
      case 'bts_started':
      case 'bts_settled':
        return '⚖️';
      case 'payout_sent':
        return '💰';
      case 'bounty_created':
        return '🆕';
      case 'bounty_finalized':
        return '🏁';
      case 'bounty_cancelled':
        return '🚫';
      case 'evaluation_proposed':
      case 'evaluation_submitted':
        return '📝';
      case 'evaluator_bond_returned':
        return '🔓';
      case 'quorum_failed':
        return '⚠️';
      case 'suggestion_resolved':
        return '💡';
      default:
        return '🔔';
    }
  }
</script>

<div class="notif-center">
  <button class="notif-bell" onclick={toggle} title="Notifications" aria-label="Notifications">
    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M18 8A6 6 0 0 0 6 8c0 7-3 9-3 9h18s-3-2-3-9"/>
      <path d="M13.73 21a2 2 0 0 1-3.46 0"/>
    </svg>
    {#if unreadCount > 0}
      <span class="notif-badge">{unreadCount > 99 ? '99+' : unreadCount}</span>
    {/if}
  </button>

  {#if open}
    <div class="notif-dropdown">
      <div class="notif-header">
        <span class="notif-title">Notifications</span>
        {#if unreadCount > 0}
          <button class="notif-mark-all" onclick={doMarkAllRead}>Mark all read</button>
        {/if}
      </div>

      <div class="notif-list">
        {#if notifications.length === 0}
          <div class="notif-empty">No notifications yet</div>
        {:else}
          {#each notifications as n (n.id)}
            <button
              class="notif-item"
              class:unread={!n.read}
              onclick={() => handleNotifClick(n)}
            >
              <span class="notif-icon">{kindIcon(n.kind)}</span>
              <div class="notif-body">
                <span class="notif-msg">{n.message}</span>
                <span class="notif-time">{timeAgo(n.createdAt)}</span>
              </div>
              {#if !n.read}
                <span class="notif-dot"></span>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .notif-center {
    position: relative;
  }

  .notif-bell {
    background: transparent;
    border: 1px solid transparent;
    border-radius: 8px;
    color: var(--text-dim, #aaa);
    cursor: pointer;
    padding: 6px 8px;
    display: flex;
    align-items: center;
    justify-content: center;
    position: relative;
    transition: all 0.15s ease;
    font-family: inherit;
  }
  .notif-bell:hover {
    background: rgba(232,185,49,0.06);
    color: var(--text, #fff);
    border-color: rgba(232,185,49,0.1);
  }

  .notif-badge {
    position: absolute;
    top: -4px;
    right: -4px;
    background: #ef4444;
    color: #fff;
    font-size: 10px;
    font-weight: 700;
    min-width: 16px;
    height: 16px;
    border-radius: 999px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0 4px;
    line-height: 1;
  }

  .notif-dropdown {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    width: 380px;
    max-height: 480px;
    background: var(--bg-card, #1a1a1e);
    border: 1px solid rgba(232,185,49,0.12);
    border-radius: 12px;
    box-shadow: 0 8px 32px rgba(0,0,0,0.5), 0 0 0 1px rgba(232,185,49,0.05);
    z-index: 200;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .notif-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    border-bottom: 1px solid rgba(232,185,49,0.08);
  }

  .notif-title {
    font-size: 14px;
    font-weight: 700;
    color: var(--text, #fff);
  }

  .notif-mark-all {
    background: none;
    border: none;
    color: var(--accent, #e8b931);
    font-size: 12px;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    font-family: inherit;
  }
  .notif-mark-all:hover {
    background: rgba(232,185,49,0.08);
  }

  .notif-list {
    overflow-y: auto;
    max-height: 420px;
  }

  .notif-empty {
    padding: 32px 16px;
    text-align: center;
    color: var(--text-muted, #666);
    font-size: 13px;
  }

  .notif-item {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 16px;
    border: none;
    background: none;
    width: 100%;
    text-align: left;
    cursor: pointer;
    transition: background 0.15s;
    border-bottom: 1px solid rgba(255,255,255,0.03);
    font-family: inherit;
  }
  .notif-item:hover {
    background: rgba(232,185,49,0.04);
  }
  .notif-item.unread {
    background: rgba(232,185,49,0.03);
  }

  .notif-icon {
    font-size: 16px;
    flex-shrink: 0;
    margin-top: 1px;
  }

  .notif-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .notif-msg {
    font-size: 13px;
    color: var(--text, #fff);
    line-height: 1.4;
    word-break: break-word;
  }
  .notif-item.unread .notif-msg {
    font-weight: 600;
  }

  .notif-time {
    font-size: 11px;
    color: var(--text-muted, #666);
  }

  .notif-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent, #e8b931);
    flex-shrink: 0;
    margin-top: 4px;
  }

  @media (max-width: 480px) {
    .notif-dropdown {
      width: calc(100vw - 24px);
      right: -8px;
    }
  }
</style>
