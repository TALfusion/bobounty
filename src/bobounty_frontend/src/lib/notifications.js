import { toastSuccess } from './toast.svelte.js';

let audioCtx = null;

function getAudioCtx() {
  if (!audioCtx) {
    try { audioCtx = new AudioContext(); } catch { return null; }
  }
  return audioCtx;
}

function playChime() {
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
