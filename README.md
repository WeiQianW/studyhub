# Learning Hub

A study site for maths, mechatronics and computer vision, written in Rust and compiled to WebAssembly (no framework).

- `src/` — the Rust app (views, routing, calculators, PLC lab, notebook, AI study guide)
- `site/` — the static site that is deployed: `index.html`, CSS, `pkg/` (compiled WebAssembly), `content/` (course data), `katex/`

## Build

```sh
cargo build --release --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir site/pkg target/wasm32-unknown-unknown/release/hub.wasm
wasm-opt -Oz site/pkg/hub_bg.wasm -o site/pkg/hub_bg.wasm
```

## Deploy

Vercel serves `site/` as a static site (Root Directory `site`, no build command).
Opened inside Claude, progress saves to the visitor's Claude account. On Vercel, visitors can sign in with GitHub or Google (functions in `site/api/`, data in Upstash Redis from the Vercel Storage tab); without signing in, progress saves in the browser.

Environment variables on Vercel: `GITHUB_ID`, `GITHUB_SECRET`, `GOOGLE_ID`, `GOOGLE_SECRET` (OAuth apps with callback URLs `https://<domain>/api/auth/github` and `/api/auth/google`), and the `KV_REST_API_URL` / `KV_REST_API_TOKEN` pair that connecting Redis adds. `AUTH_SECRET` is optional.
