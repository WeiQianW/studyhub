// Shared helpers for the Learning Hub's sign-in and account storage (Vercel Functions, no dependencies).
import { createHmac, createHash, randomBytes, timingSafeEqual } from 'node:crypto';

export const PROVIDERS = {
  github: { id: process.env.GITHUB_ID, secret: process.env.GITHUB_SECRET },
  google: { id: process.env.GOOGLE_ID, secret: process.env.GOOGLE_SECRET },
};
export const configured = () => Object.keys(PROVIDERS).filter((p) => PROVIDERS[p].id && PROVIDERS[p].secret && kv());

// Redis from Vercel's Storage tab (Upstash). Both naming schemes the integration uses are accepted.
export function kv() {
  const url = process.env.KV_REST_API_URL || process.env.UPSTASH_REDIS_REST_URL;
  const token = process.env.KV_REST_API_TOKEN || process.env.UPSTASH_REDIS_REST_TOKEN;
  return url && token ? { url, token } : null;
}
export async function redis(...cmd) {
  const c = kv();
  if (!c) throw new Error('storage not configured');
  const r = await fetch(c.url, { method: 'POST', headers: { Authorization: `Bearer ${c.token}`, 'Content-Type': 'application/json' }, body: JSON.stringify(cmd) });
  const j = await r.json();
  if (!r.ok || j.error) throw new Error(j.error || `redis ${r.status}`);
  return j.result;
}

// Session cookies are signed with AUTH_SECRET, or a key derived from the other secrets when it is not set.
function key() {
  if (process.env.AUTH_SECRET) return process.env.AUTH_SECRET;
  const c = kv();
  const parts = [PROVIDERS.github.secret, PROVIDERS.google.secret, c && c.token].filter(Boolean);
  return parts.length ? createHash('sha256').update('learning-hub-session:' + parts.join('|')).digest('hex') : null;
}
const b64 = (s) => Buffer.from(s).toString('base64url');
const sign = (data) => createHmac('sha256', key()).update(data).digest('base64url');

export function cookies(req) {
  const out = {};
  for (const part of (req.headers.cookie || '').split(';')) {
    const i = part.indexOf('=');
    if (i > 0) out[part.slice(0, i).trim()] = decodeURIComponent(part.slice(i + 1).trim());
  }
  return out;
}
export function setCookie(res, name, value, maxAge) {
  const prev = res.getHeader('Set-Cookie') || [];
  const c = `${name}=${encodeURIComponent(value)}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=${maxAge}`;
  res.setHeader('Set-Cookie', [...(Array.isArray(prev) ? prev : [prev]), c]);
}

const SESSION = 'lh_session';
const DAY = 86400;
export function startSession(res, user) {
  const body = b64(JSON.stringify({ ...user, exp: Math.floor(Date.now() / 1000) + 30 * DAY }));
  setCookie(res, SESSION, `${body}.${sign(body)}`, 30 * DAY);
}
export function endSession(res) { setCookie(res, SESSION, '', 0); }
export function session(req) {
  if (!key()) return null;
  const raw = cookies(req)[SESSION];
  if (!raw || !raw.includes('.')) return null;
  const [body, sig] = raw.split('.');
  const want = Buffer.from(sign(body));
  const got = Buffer.from(sig);
  if (want.length !== got.length || !timingSafeEqual(want, got)) return null;
  try {
    const u = JSON.parse(Buffer.from(body, 'base64url').toString());
    return u.exp > Date.now() / 1000 ? u : null;
  } catch { return null; }
}

export const origin = (req) => `https://${req.headers['x-forwarded-host'] || req.headers.host}`;
// Sign-in always runs on the main address, so the return address GitHub and Google see never changes.
export const canonical = () => (process.env.SITE_URL || (process.env.VERCEL_PROJECT_PRODUCTION_URL ? `https://${process.env.VERCEL_PROJECT_PRODUCTION_URL}` : '')).replace(/\/$/, '');
export const random = (n = 24) => randomBytes(n).toString('base64url');
export const sha256url = (s) => createHash('sha256').update(s).digest('base64url');
// Only same-site page paths are allowed as the place to return to after signing in.
export const safeNext = (n) => (typeof n === 'string' && /^\/(#[A-Za-z0-9-]*)?$/.test(n) ? n : '/');

// Requests that change data must come from this site's own pages.
export function sameOrigin(req) {
  const o = req.headers.origin;
  return !o || o === origin(req);
}
