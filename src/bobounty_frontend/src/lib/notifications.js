import { toastSuccess } from './toast.svelte.js';

const RELAY_URL = 'https://bobounty-relay.talfusion.workers.dev';

/**
 * Send a notification to user's Telegram (if subscribed).
 * Fire-and-forget — errors are silently ignored.
 */
export async function sendTelegramNotification(principal, message, bountyId = null) {
  if (!principal) return;
  try {
    await fetch(`${RELAY_URL}/notify`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ principal, message, bounty_id: bountyId }),
    });
  } catch { /* silent */ }
}

/**
 * Check if a principal is subscribed to Telegram notifications.
 */
export async function isTelegramSubscribed(principal) {
  if (!principal) return false;
  try {
    const res = await fetch(`${RELAY_URL}/subscription?principal=${principal}`);
    const data = await res.json();
    return data.subscribed;
  } catch { return false; }
}

/**
 * Get the Telegram bot deep link for subscribing.
 */
export function getTelegramSubscribeLink(principal, botUsername = 'BoBountyBot') {
  return `https://t.me/${botUsername}?start=${principal}`;
}

let audioCtx = null;

function getAudioCtx() {
  if (!audioCtx) {
    try { audioCtx = new AudioContext(); } catch { return null; }
  }
  return audioCtx;
}

export function playChime() {
  const ctx = getAudioCtx();
  if (!ctx) return;

  const now = ctx.currentTime;
  const gain = ctx.createGain();
  gain.connect(ctx.destination);
  gain.gain.setValueAtTime(0.15, now);
  gain.gain.exponentialRampToValueAtTime(0.001, now + 0.6);

  // Two ascending notes
  for (const [freq, offset] of [[660, 0], [880, 0.15]]) {
    const osc = ctx.createOscillator();
    osc.type = 'sine';
    osc.frequency.value = freq;
    osc.connect(gain);
    osc.start(now + offset);
    osc.stop(now + offset + 0.3);
  }
}

/**
 * Notify user of a payment received.
 * Plays chime + vibration when tab is in background.
 * Always shows toast.
 */
export function notifyPayment(amount, tokenSymbol = 'ICP') {
  toastSuccess(`Received ${amount} ${tokenSymbol}!`);

  if (document.hidden) {
    playChime();
    navigator.vibrate?.(200);
  }
}
