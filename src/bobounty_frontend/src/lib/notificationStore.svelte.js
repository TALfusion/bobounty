import { playChime } from './notifications.js';

let notifications = $state([]);
let unreadCount = $state(0);
let pollInterval = null;
let lastSeenId = 0;

export function getNotifications() { return notifications; }
export function getUnreadCount() { return unreadCount; }

export async function fetchNotifications(backend) {
  if (!backend) return;
  try {
    const items = await backend.get_notifications(BigInt(0), BigInt(50));
    const prev = unreadCount;
    notifications = items.map(n => ({
      id: Number(n.id),
      kind: n.kind,
      bountyId: n.bounty_id.length > 0 ? Number(n.bounty_id[0]) : null,
      message: n.message,
      createdAt: Number(n.created_at),
      read: n.read,
    }));
    unreadCount = notifications.filter(n => !n.read).length;

    // Play chime if new unread notifications arrived
    if (notifications.length > 0 && notifications[0].id > lastSeenId && unreadCount > prev) {
      playChime();
      if (navigator.vibrate) navigator.vibrate(200);
    }
    if (notifications.length > 0) {
      lastSeenId = notifications[0].id;
    }
  } catch (e) {
    // Silently fail — backend might not have the method yet
  }
}

export function startNotificationPolling(backend) {
  stopNotificationPolling();
  fetchNotifications(backend);
  pollInterval = setInterval(() => {
    if (!document.hidden) fetchNotifications(backend);
  }, 15_000);
}

export function stopNotificationPolling() {
  if (pollInterval) {
    clearInterval(pollInterval);
    pollInterval = null;
  }
}

export async function markRead(backend, ids) {
  if (!backend || ids.length === 0) return;
  try {
    await backend.mark_notifications_read(ids.map(id => BigInt(id)));
    for (const n of notifications) {
      if (ids.includes(n.id)) n.read = true;
    }
    unreadCount = notifications.filter(n => !n.read).length;
  } catch {}
}

export async function markAllRead(backend) {
  if (!backend) return;
  try {
    await backend.mark_all_notifications_read();
    for (const n of notifications) n.read = true;
    unreadCount = 0;
  } catch {}
}
