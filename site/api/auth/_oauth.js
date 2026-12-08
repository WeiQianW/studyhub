// One handler per provider: without ?code it starts sign-in, with ?code it finishes it.
import { PROVIDERS, configured, cookies, setCookie, startSession, origin, canonical, random, sha256url, safeNext } from '../_lib.js';

const CFG = {
  github: {
    authorize: 'https://github.com/login/oauth/authorize',
    token: 'https://github.com/login/oauth/access_token',
    scope: 'read:user',
    pkce: false,
    async profile(token) {
      const r = await fetch('https://api.github.com/user', { headers: { Authorization: `Bearer ${token}`, 'User-Agent': 'learning-hub', Accept: 'application/vnd.github+json' } });
      if (!r.ok) throw new Error('github profile');
      const u = await r.json();
      return { uid: `github:${u.id}`, name: u.name || u.login, avatar: u.avatar_url || '' };
    },
  },
  google: {
    authorize: 'https://accounts.google.com/o/oauth2/v2/auth',
    token: 'https://oauth2.googleapis.com/token',
    scope: 'openid profile',
    pkce: true,
    async profile(token) {
      const r = await fetch('https://openidconnect.googleapis.com/v1/userinfo', { headers: { Authorization: `Bearer ${token}` } });
      if (!r.ok) throw new Error('google profile');
      const u = await r.json();
      return { uid: `google:${u.sub}`, name: u.name || 'Google user', avatar: u.picture || '' };
    },
  },
};

export function oauth(name) {
  return async function handler(req, res) {
    const p = PROVIDERS[name];
    const cfg = CFG[name];
    if (!configured().includes(name)) { res.statusCode = 503; return res.end('Sign-in with this provider is not set up yet.'); }
    const main = canonical() || origin(req);
    // Opened on another of the project's addresses: restart sign-in on the main one.
    if (!req.query.code && main !== origin(req)) {
      res.statusCode = 302; res.setHeader('Location', `${main}/api/auth/${name}?next=${encodeURIComponent(safeNext(req.query.next))}`); return res.end();
    }
    const redirect = `${main}/api/auth/${name}`;
    const stateCookie = `lh_oauth_${name}`;
    const back = (path) => { res.statusCode = 302; res.setHeader('Location', path); res.end(); };

    if (!req.query.code) {
      const state = random();
      const verifier = cfg.pkce ? random(48) : '';
      setCookie(res, stateCookie, JSON.stringify({ state, verifier, next: safeNext(req.query.next) }), 600);
      const q = new URLSearchParams({ client_id: p.id, redirect_uri: redirect, scope: cfg.scope, state, response_type: 'code' });
      if (cfg.pkce) { q.set('code_challenge', sha256url(verifier)); q.set('code_challenge_method', 'S256'); q.set('prompt', 'select_account'); }
      return back(`${cfg.authorize}?${q}`);
    }

    let saved;
    try { saved = JSON.parse(cookies(req)[stateCookie] || ''); } catch { saved = null; }
    setCookie(res, stateCookie, '', 0);
    if (!saved || saved.state !== req.query.state) return back('/?signin=failed');
    try {
      const form = new URLSearchParams({ client_id: p.id, client_secret: p.secret, code: String(req.query.code), redirect_uri: redirect, grant_type: 'authorization_code' });
      if (cfg.pkce) form.set('code_verifier', saved.verifier);
      const t = await fetch(cfg.token, { method: 'POST', headers: { Accept: 'application/json', 'Content-Type': 'application/x-www-form-urlencoded' }, body: form });
      const tok = await t.json();
      if (!tok.access_token) throw new Error('no token');
      const user = await cfg.profile(tok.access_token);
      startSession(res, { ...user, provider: name });
      return back(saved.next);
    } catch (e) {
      console.error('sign-in failed', name, e.message);
      return back('/?signin=failed');
    }
  };
}
