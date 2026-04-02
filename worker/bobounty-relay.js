// Cloudflare Worker — BoBounty Chat Relay
// Deploy: wrangler deploy
// Set secrets: wrangler secret put TG_BOT_TOKEN
//              wrangler secret put TG_CHAT_ID

export default {
  async fetch(request, env) {
    // CORS
    if (request.method === 'OPTIONS') {
      return new Response(null, {
        headers: {
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Allow-Methods': 'POST',
          'Access-Control-Allow-Headers': 'Content-Type',
        },
      });
    }

    if (request.method !== 'POST') {
      return new Response('Method not allowed', { status: 405 });
    }

    const url = new URL(request.url);

    if (url.pathname === '/send') {
      try {
        const body = await request.json();
        const { text } = body;

        if (!text || typeof text !== 'string') {
          return new Response(JSON.stringify({ error: 'Missing text' }), { status: 400 });
        }

        // Forward to Telegram
        const tgRes = await fetch(
          `https://api.telegram.org/bot${env.TG_BOT_TOKEN}/sendMessage`,
          {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({
              chat_id: env.TG_CHAT_ID,
              text: text,
              parse_mode: 'MarkdownV2',
            }),
          }
        );

        const tgData = await tgRes.json();

        return new Response(JSON.stringify({ ok: tgData.ok }), {
          headers: {
            'Content-Type': 'application/json',
            'Access-Control-Allow-Origin': '*',
          },
        });
      } catch (e) {
        return new Response(JSON.stringify({ error: e.message }), {
          status: 500,
          headers: { 'Access-Control-Allow-Origin': '*' },
        });
      }
    }

    return new Response('Not found', { status: 404 });
  },
};
