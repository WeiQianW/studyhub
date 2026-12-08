// GET: who is signed in and which sign-in buttons to show. POST ?logout=1: sign out.
import { configured, session, endSession, sameOrigin } from './_lib.js';

export default function handler(req, res) {
  res.setHeader('Cache-Control', 'no-store');
  if (req.method === 'POST') {
    if (!sameOrigin(req)) { res.statusCode = 403; return res.end(); }
    endSession(res);
    return res.json({ ok: true });
  }
  const u = session(req);
  res.json({ providers: configured(), user: u ? { name: u.name, avatar: u.avatar, provider: u.provider } : null });
}
