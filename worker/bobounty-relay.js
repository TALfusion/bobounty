// Cloudflare Worker — BoBounty Chat Relay (Bidirectional)
// Deploy: wrangler deploy
// Set secrets: wrangler secret put TG_BOT_TOKEN
//              wrangler secret put TG_CHAT_ID
//              wrangler secret put WEBHOOK_SECRET
//
// Register webhook:
//   curl "https://api.telegram.org/bot<TOKEN>/setWebhook?url=https://bobounty-relay.talfusion.workers.dev/tg-webhook&secret_token=<WEBHOOK_SECRET>"

const CORS = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, POST, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { 'Content-Type': 'application/json', ...CORS },
  });
}

function tgApi(env, method, body) {
  return fetch(`https://api.telegram.org/bot${env.TG_BOT_TOKEN}/${method}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
}

export default {
  async fetch(request, env) {
    if (request.method === 'OPTIONS') {
      return new Response(null, { headers: CORS });
    }

    const url = new URL(request.url);

    // ── POST /send — Frontend → Telegram ──
    if (url.pathname === '/send' && request.method === 'POST') {
      try {
        const { text, session, sender, principal } = await request.json();
        if (!text || typeof text !== 'string') {
          return json({ error: 'Missing text' }, 400);
        }

        const sid = session || 'unknown';
        const name = sender || 'Anonymous';
        const pid = principal || 'not logged in';

        // Store user message in KV
        const key = `session:${sid}`;
        const existing = await env.CHAT_KV.get(key, 'json') || [];
        existing.push({ role: 'user', text, sender: name, time: Date.now() });
        await env.CHAT_KV.put(key, JSON.stringify(existing), { expirationTtl: 86400 * 7 });

        // Store session metadata for reply mapping
        await env.CHAT_KV.put(`meta:${sid}`, JSON.stringify({ name, principal: pid }), { expirationTtl: 86400 * 7 });

        // Build profile link
        const baseUrl = (env.FRONTEND_URL || 'https://bobounty.com').replace(/\/+$/, '');
        const profileUrl = pid !== 'not logged in'
          ? `${baseUrl}/#/profile/${pid}`
          : null;

        const tgText = [
          `<b>Name:</b> ${escHtml(name)}`,
          `<b>Profile:</b> ${profileUrl ? `<a href="${profileUrl}">${profileUrl}</a>` : 'not logged in'}`,
          ``,
          `<b>Message:</b>`,
          escHtml(text),
        ].join('\n');

        const keyboard = {
          inline_keyboard: [[
            { text: 'Reply', callback_data: `reply:${sid}` },
          ]],
        };

        const tgRes = await tgApi(env, 'sendMessage', {
          chat_id: env.TG_CHAT_ID,
          text: tgText,
          parse_mode: 'HTML',
          reply_markup: keyboard,
        });
        const tgData = await tgRes.json();

        if (!tgData.ok) {
          // Fallback: plain text without formatting
          const plain = `Name: ${name}\nProfile: ${pid}\n\nMessage:\n${text}`;
          const retry = await tgApi(env, 'sendMessage', {
            chat_id: env.TG_CHAT_ID,
            text: plain,
            reply_markup: keyboard,
          });
          const retryData = await retry.json();
          return json({ ok: retryData.ok });
        }

        return json({ ok: true });
      } catch (e) {
        return json({ error: e.message }, 500);
      }
    }

    // ── POST /tg-webhook — Telegram → KV (admin replies + callback queries) ──
    if (url.pathname === '/tg-webhook' && request.method === 'POST') {
      const secret = request.headers.get('X-Telegram-Bot-Api-Secret-Token');
      if (env.WEBHOOK_SECRET && secret !== env.WEBHOOK_SECRET) {
        return new Response('Unauthorized', { status: 403 });
      }

      try {
        const update = await request.json();

        // ── Handle inline button "Reply" press ──
        if (update.callback_query) {
          const cb = update.callback_query;
          const data = cb.data || '';

          if (data.startsWith('reply:')) {
            const sid = data.slice(6);
            const meta = await env.CHAT_KV.get(`meta:${sid}`, 'json');
            const userName = meta?.name || 'user';

            // Answer callback to remove loading spinner
            await tgApi(env, 'answerCallbackQuery', {
              callback_query_id: cb.id,
              text: `Reply to ${userName} — send your message as a reply to this message`,
            });

            await tgApi(env, 'sendMessage', {
              chat_id: cb.message.chat.id,
              text: `Reply to <b>${escHtml(userName)}</b> (session: <code>${sid}</code>)\n\nReply to THIS message with your answer:`,
              parse_mode: 'HTML',
              reply_to_message_id: cb.message.message_id,
              reply_markup: { force_reply: true, selective: true },
            });
          }

          return json({ ok: true });
        }

        // ── Handle text messages ──
        const msg = update.message;
        if (!msg || !msg.text) return json({ ok: true });

        // ── Handle /start command (deep link subscription) ──
        const startMatch = msg.text.match(/^\/start\s+(\S+)/);
        if (startMatch) {
          const principal = startMatch[1];
          const chatId = String(msg.chat.id);
          await env.CHAT_KV.put(`tg:${principal}`, chatId, { expirationTtl: 86400 * 365 });
          // Also store reverse mapping for unsubscribe
          await env.CHAT_KV.put(`tg_reverse:${chatId}`, principal, { expirationTtl: 86400 * 365 });
          await tgApi(env, 'sendMessage', {
            chat_id: chatId,
            text: `✅ <b>Subscribed!</b>\n\nYou will receive BoBounty notifications here.\n\nPrincipal: <code>${escHtml(principal)}</code>\n\nTo unsubscribe, send /stop`,
            parse_mode: 'HTML',
          });
          return json({ ok: true });
        }

        // ── Handle /stop command (unsubscribe) ──
        if (msg.text.trim() === '/stop') {
          const chatId = String(msg.chat.id);
          const principal = await env.CHAT_KV.get(`tg_reverse:${chatId}`);
          if (principal) {
            await env.CHAT_KV.delete(`tg:${principal}`);
            await env.CHAT_KV.delete(`tg_reverse:${chatId}`);
          }
          await tgApi(env, 'sendMessage', {
            chat_id: chatId,
            text: '🔕 Unsubscribed from BoBounty notifications.',
          });
          return json({ ok: true });
        }

        // ── Admin replies (only from admin chat) ──
        if (String(msg.chat.id) !== String(env.TG_CHAT_ID)) return json({ ok: true });

        const text = msg.text.trim();
        let sessionId = null;
        let replyText = text;

        // Format 1: /reply session_id message
        const cmdMatch = text.match(/^\/reply\s+(\S+)\s+([\s\S]+)/);
        if (cmdMatch) {
          sessionId = cmdMatch[1];
          replyText = cmdMatch[2].trim();
        }

        // Format 2: reply to a bot message — extract session from quoted message
        if (!sessionId && msg.reply_to_message && msg.reply_to_message.text) {
          const sessionMatch = msg.reply_to_message.text.match(/session:\s*(\S+)/i);
          if (sessionMatch) {
            sessionId = sessionMatch[1].replace(/[()]/g, '');
            replyText = text;
          }
        }

        if (!sessionId) return json({ ok: true });

        // Store admin reply in KV
        const key = `session:${sessionId}`;
        const existing = await env.CHAT_KV.get(key, 'json') || [];
        const senderName = msg.from.first_name || 'Admin';
        existing.push({ role: 'admin', text: replyText, sender: senderName, time: Date.now() });
        await env.CHAT_KV.put(key, JSON.stringify(existing), { expirationTtl: 86400 * 7 });

        await tgApi(env, 'sendMessage', {
          chat_id: env.TG_CHAT_ID,
          text: `Сообщение отправлено`,
          reply_to_message_id: msg.message_id,
        });

        return json({ ok: true });
      } catch (e) {
        return json({ error: e.message }, 500);
      }
    }

    // ── POST /subscribe — Link principal to Telegram chat_id ──
    if (url.pathname === '/subscribe' && request.method === 'POST') {
      try {
        const { principal, chat_id } = await request.json();
        if (!principal || !chat_id) return json({ error: 'Missing principal or chat_id' }, 400);
        await env.CHAT_KV.put(`tg:${principal}`, String(chat_id), { expirationTtl: 86400 * 365 });
        return json({ ok: true });
      } catch (e) {
        return json({ error: e.message }, 500);
      }
    }

    // ── GET /subscription?principal=xxx — Check if subscribed ──
    if (url.pathname === '/subscription' && request.method === 'GET') {
      const principal = url.searchParams.get('principal');
      if (!principal) return json({ error: 'Missing principal' }, 400);
      const chatId = await env.CHAT_KV.get(`tg:${principal}`);
      return json({ subscribed: !!chatId });
    }

    // ── POST /unsubscribe — Unlink Telegram ──
    if (url.pathname === '/unsubscribe' && request.method === 'POST') {
      try {
        const { principal } = await request.json();
        if (!principal) return json({ error: 'Missing principal' }, 400);
        await env.CHAT_KV.delete(`tg:${principal}`);
        return json({ ok: true });
      } catch (e) {
        return json({ error: e.message }, 500);
      }
    }

    // ── POST /notify — Send notification to user's Telegram ──
    if (url.pathname === '/notify' && request.method === 'POST') {
      try {
        const { principal, message, bounty_id } = await request.json();
        if (!principal || !message) return json({ error: 'Missing principal or message' }, 400);

        const chatId = await env.CHAT_KV.get(`tg:${principal}`);
        if (!chatId) return json({ ok: false, reason: 'not_subscribed' });

        const text = bounty_id != null
          ? `🔔 <b>BoBounty</b>\n\n${escHtml(message)}\n\n<i>Bounty #${bounty_id}</i>`
          : `🔔 <b>BoBounty</b>\n\n${escHtml(message)}`;

        await tgApi(env, 'sendMessage', {
          chat_id: chatId,
          text,
          parse_mode: 'HTML',
        });
        return json({ ok: true });
      } catch (e) {
        return json({ error: e.message }, 500);
      }
    }

    // ── GET /poll?session=xxx&after=timestamp ──
    if (url.pathname === '/poll' && request.method === 'GET') {
      const sid = url.searchParams.get('session');
      if (!sid) return json({ error: 'Missing session' }, 400);

      const after = parseInt(url.searchParams.get('after') || '0', 10);
      const key = `session:${sid}`;
      const messages = await env.CHAT_KV.get(key, 'json') || [];
      const newMessages = messages.filter(m => m.role === 'admin' && m.time > after);

      return json({ messages: newMessages });
    }

    return new Response('Not found', { status: 404, headers: CORS });
  },

  // ── Cron: poll canister for new notifications → send to Telegram ──
  async scheduled(event, env, ctx) {
    const CANISTER_ID = env.CANISTER_ID;
    if (!CANISTER_ID) return;

    const IC_HOST = env.IC_HOST || 'https://icp0.io';
    const lastId = parseInt(await env.CHAT_KV.get('tg_last_notif_id') || '0', 10);

    try {
      // Query canister via http_request (raw HTTP gateway)
      const url = `https://${CANISTER_ID}.raw.${IC_HOST.replace('https://', '')}/notifications?since=${lastId}`;
      const res = await fetch(url);
      if (!res.ok) return;

      const notifications = await res.json();
      if (!notifications || notifications.length === 0) return;

      let maxId = lastId;
      for (const n of notifications) {
        const chatId = await env.CHAT_KV.get(`tg:${n.principal}`);
        if (!chatId) {
          if (n.id > maxId) maxId = n.id;
          continue;
        }

        const text = n.bounty_id != null
          ? `🔔 <b>BoBounty</b>\n\n${escHtml(n.message)}\n\n<i>Bounty #${n.bounty_id}</i>`
          : `🔔 <b>BoBounty</b>\n\n${escHtml(n.message)}`;

        try {
          await tgApi(env, 'sendMessage', {
            chat_id: chatId,
            text,
            parse_mode: 'HTML',
          });
        } catch {}

        if (n.id > maxId) maxId = n.id;
      }

      if (maxId > lastId) {
        await env.CHAT_KV.put('tg_last_notif_id', String(maxId));
      }
    } catch (e) {
      console.error('Cron poll failed:', e);
    }
  },
};

function escHtml(s) {
  return (s || '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}
