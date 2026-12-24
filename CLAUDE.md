# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Leo Borai's personal website/blog: a static site written in Rust with Dioxus (`dioxus-ssr`) and generated at build time into `dist/`, then deployed to Cloudflare Pages. No Node.js, npm or `dx` CLI is needed anywhere. Needs the `wasm32-unknown-unknown` rustup target (`rustup target add wasm32-unknown-unknown`).

## Commands

```bash
cargo run --release            # generate the site into ./dist
cargo run --release -- --out X # generate into ./X
just serve                             # build + serve ./dist on :8080
cargo fmt --all
cargo deny check               # advisories, bans, licenses, sources
```

There is no test suite. `TAILWINDCSS_BIN=/path/to/tailwindcss` / `WASM_BINDGEN_BIN=/path/to/wasm-bindgen` make `build.rs` use local binaries instead of downloading them.

## Architecture

- Single crate `site` (no workspace); the generator binary.
  - `build.rs` (repo root) downloads the pinned, sha256-verified Tailwind standalone binary (bundles the forms + typography plugins), compiles `assets/app.css` (scans `src/` and `web/src/` for classes) to `$OUT_DIR/app.css`, which `main.rs` embeds. It also builds `web/` for wasm32 and runs the pinned, sha256-verified `wasm-bindgen` CLI (`--target web`) to emit `$OUT_DIR/web.js` + `web_bg.wasm`, embedded the same way.
  - `src/components/{atoms,molecules,organisms}` – atomic Dioxus components; `src/pages/` – one file per page, `Root` (in `pages/mod.rs`) renders chrome + one `Page` variant. Rendered with `dioxus_ssr::render` (pure SSG, no hydration).
  - `src/markdown.rs` – `pulldown-cmark` + `syntect`/`two-face` highlighting. Code blocks emit `<pre class="shiki">` with `--shiki-light/--shiki-dark` vars that `assets/app.css` switches on `.dark`.
  - `src/content.rs` – loads `content/notes/*.md` (drops `published: false`, newest first) and `content/skills/*.md`.
  - `src/data.rs` + `assets/{social,projects,uses}.json` – static site data.
  - `web/` – separate crate (own `[workspace]` and `Cargo.lock`, `web-sys`/`js-sys`) compiled to WASM: theme toggle, mobile menu, Berlin clock, copy-as-MD, canvas effects, Christmas snow/music/toggles. Its `wasm-bindgen` crate version must equal `WASM_BINDGEN_VERSION` in `build.rs`; bump both together (and the per-platform sha256s).
  - `assets/site.js` – only a tiny loader that lazy-imports the WASM module (URLs from `<meta name="wasm-js|wasm-bin">`) on idle after `load`. Inlined bootstraps in `main.rs` (`THEME_SCRIPT`, `XMAS_SCRIPT`) stay JS so they run before first paint.
- `src/notes.rs`, `src/skills.rs` – front matter types/parsers (`parse_with_body`). `NoteMetadata` fields: title, description, icon, date, preview_image_url, published, categories.
- `content/` – Markdown sources. Adding a note = adding a file; there is no index to regenerate.
- `static/` – copied verbatim into `dist/` (fonts, images, favicons, note images).

Output is `dist/<route>/index.html` (+ `404.html`, `_headers` for cache rules, `assets/*.{hash}.{css,js}`).

Theme is stored in `localStorage` (`theme`), falling back to `prefers-color-scheme`.

## Deployment

`.github/workflows/`: `deploy-staging.yml` (push to `main`) and `deploy.yml` (`v*` tags) run `cargo run --release -- --out dist` then `wrangler pages deploy ./dist` via `cloudflare/wrangler-action`. `deny.yml` runs `cargo deny check` (config in `deny.toml`) on PRs, pushes to `main` and weekly.

## Style

Rust 2024, `cargo fmt`. Tailwind utility classes live inline in the components.
