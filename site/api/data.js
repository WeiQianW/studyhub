// The signed-in learner's saved documents (progress, preferences, notes), one Redis hash per person.
import { session, redis, sameOrigin } from './_lib.js';

const ID = /^[A-Za-z0-9_-]{1,96}$/;
const MAX_DOC = 200_000;
const MAX_DOCS = 3000;

async function body(req) {
  if (req.body !== undefined) return typeof req.body === 'string' ? req.body : JSON.stringify(req.body);
  let s = '';
  for await (const c of req) { s += c; if (s.length > MAX_DOC) break; }
  return s;
}

export default async function handler(req, res) {
  res.setHeader('Cache-Control', 'no-store');
  const u = session(req);
  if (!u) { res.statusCode = 401; return res.json({ error: 'not signed in' }); }
  const key = `lh:user:${u.uid}`;
  try {
    if (req.method === 'GET') {
      const flat = (await redis('HGETALL', key)) || [];
      const docs = {};
      for (let i = 0; i + 1 < flat.length; i += 2) docs[flat[i]] = flat[i + 1];
      return res.json({ docs });
    }
    if (!sameOrigin(req)) { res.statusCode = 403; return res.json({ error: 'bad origin' }); }
    const id = String(req.query.id || '');
    if (!ID.test(id)) { res.statusCode = 400; return res.json({ error: 'bad id' }); }
    if (req.method === 'PUT') {
      const text = await body(req);
      if (text.length > MAX_DOC) { res.statusCode = 413; return res.json({ error: 'too large' }); }
      JSON.parse(text);
      if (!(await redis('HEXISTS', key, id)) && (await redis('HLEN', key)) >= MAX_DOCS) { res.statusCode = 507; return res.json({ error: 'too many documents' }); }
      await redis('HSET', key, id, text);
      return res.json({ ok: true });
    }
    if (req.method === 'DELETE') { await redis('HDEL', key, id); return res.json({ ok: true }); }
    res.statusCode = 405; return res.json({ error: 'method' });
  } catch (e) {
    console.error('data', e.message);
    res.statusCode = 500; return res.json({ error: 'storage error' });
  }
}
