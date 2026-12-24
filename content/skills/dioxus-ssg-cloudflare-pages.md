---
name: dioxus-ssg-cloudflare-pages
description: "Build a static site in Rust with Dioxus SSR (dioxus-ssr) that renders every page to HTML at build time and deploys to Cloudflare Pages with wrangler. Use this skill whenever the user mentions Dioxus static site generation, dioxus-ssr, SSG in Rust, or deploying a Rust-generated site to Cloudflare Pages, with no WASM, hydration, dx CLI or Node."
---

# Static sites with Dioxus SSR on Cloudflare Pages

## The model

The crate is a plain binary, not a web app. `cargo run` renders every page to an
HTML string, writes files into `dist/`, and exits. Cloudflare Pages serves those
files.

- Dioxus is used only as a typed templating language (`rsx!` and components).
- "SSR" here means rendering **at build time**. No server, Pages Function or
  Worker runs per request.
- No WASM, no hydration, no router, no `dx` CLI, no Node/npm to build.

```
data ──► Page variant ──► Root ──► dioxus_ssr::render ──► dist/
                                                            ▼
                                          wrangler pages deploy ./dist
```

## How the SSR step works

Dependencies. Default features are off so no renderer or router is pulled in:

```toml
dioxus = { version = "0.7", default-features = false, features = ["macro", "html", "signals", "hooks"] }
dioxus-ssr = "0.7"
```

Per page:

```rust
let mut vdom = VirtualDom::new_with_props(Root, RootProps { page });
vdom.rebuild_in_place();                 // run components once
let body = dioxus_ssr::render(&vdom);    // virtual DOM -> HTML string
```

`body` is then placed inside a `format!` template that holds `<!doctype html>`
and `<head>`. Dioxus renders only the contents of `<body>`.

Rules that follow from a single, one-shot render:

- **No event handlers.** `onclick` and friends do nothing. Emit an `id` or
  `data-*` attribute in `rsx!` and bind it in a hand-written script.
- **No client state.** Signals and effects never run in the browser. Do not rely
  on `use_effect`, `use_resource` or other async work.
- **Load data before rendering.** All I/O happens in `main`; components receive
  owned values as props. Prop types need `Clone + PartialEq`.
- **Routing is the filesystem.** Links are plain `<a href>`. Pass the current
  path as a prop to mark the active link.
- **Escaping.** `rsx!` text and attributes are escaped. `dangerous_inner_html`
  is not: use it only for trusted input. The `format!` shell is not escaped
  either, so escape the title and description yourself.
- **Build-time values freeze.** A rendered year or date is that of the last
  build. Anything live belongs in client JavaScript.

## Minimal generator

`Cargo.toml`:

```toml
[package]
name = "site"
version = "0.1.0"
edition = "2024"

[dependencies]
anyhow = "1"
dioxus = { version = "0.7", default-features = false, features = ["macro", "html", "signals", "hooks"] }
dioxus-ssr = "0.7"
```

`src/main.rs`:

```rust
use std::{fs, path::Path};

use anyhow::Result;
use dioxus::prelude::*;

#[derive(Clone, PartialEq)]
enum Page {
    Home,
    NotFound,
}

#[component]
fn Root(page: Page) -> Element {
    rsx! {
        main {
            match page {
                Page::Home => rsx! { h1 { "Hello" } },
                Page::NotFound => rsx! { h1 { "Not found" } },
            }
        }
    }
}

fn document(title: &str, page: Page) -> String {
    let mut vdom = VirtualDom::new_with_props(Root, RootProps { page });
    vdom.rebuild_in_place();
    let body = dioxus_ssr::render(&vdom);

    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>{title}</title></head><body>{body}</body></html>\n"
    )
}

fn main() -> Result<()> {
    let out = Path::new("dist");
    fs::create_dir_all(out)?;
    fs::write(out.join("index.html"), document("Home", Page::Home))?;
    fs::write(out.join("404.html"), document("Not found", Page::NotFound))?;
    Ok(())
}
```

## Output and Cloudflare Pages conventions

| Output | Behaviour on Pages |
|---|---|
| `index.html`, `<route>/index.html` | Served as `/`, `/<route>/` |
| `404.html` | Served with status 404 for unmatched paths |
| `_headers` | Per-path response headers |

Cache hashed assets for a long time:

```
/assets/*
  Cache-Control: public, max-age=31536000, immutable
```

Use `immutable` only for files whose name changes when their content changes.

## Deployment

Cloudflare builds nothing. The site is built locally (or on any machine with
Rust), and Wrangler uploads the finished directory (Pages "Direct Upload").

### Build

```bash
cargo run --release --locked
```

The whole deployable artifact is `dist/`. Rust sources, the compiled binary and
`target/` are never sent.

### Setup, once

```bash
export CLOUDFLARE_API_TOKEN=...    # permission "Cloudflare Pages: Edit"
export CLOUDFLARE_ACCOUNT_ID=...
npx wrangler pages project create <name> --production-branch=main
```

Never commit the token. Attach a custom domain in the Cloudflare dashboard.

### Deploy

```bash
npx wrangler pages deploy ./dist --project-name=<name> --branch=main
```

With `--branch` equal to the production branch, this publishes to the live
site. Run it only when asked. Another branch name creates a preview deployment.

### What is sent, and how

Observed in the source of Wrangler 4.162.0. These are internal endpoints that
can change, so use Wrangler instead of calling them yourself.

1. **Token.** `GET /accounts/{account}/pages/projects/{name}/upload-token`
   returns a short-lived JWT for the asset endpoints.
2. **Scan.** Wrangler walks `dist/`. For each file it records the content type
   (from the extension) and a hash: the first 32 hex characters of
   `blake3(base64(content) + extension)`. Symlinks, `.DS_Store`,
   `node_modules`, `.git`, `.wrangler`, `functions`, `_worker.js`,
   `_routes.json`, `_headers` and `_redirects` are not treated as assets.
3. **Diff.** `POST /pages/assets/check-missing` with `{ "hashes": [...] }`
   returns the hashes Cloudflare does not have.
4. **Upload.** Only missing files go to `POST /pages/assets/upload`, as JSON
   batches of `{ key: hash, value: <base64>, metadata: { contentType }, base64: true }`.
5. **Register.** `POST /pages/assets/upsert-hashes` with all hashes.
6. **Create deployment.** `POST /accounts/{account}/pages/projects/{name}/deployments`
   as `multipart/form-data`:
   - `manifest`: JSON map of file path to hash
   - `branch`, `commit_hash`, `commit_message`, `commit_dirty`: when known
   - `_headers`: sent as its own file part (same for `_redirects`)

Consequences: an unchanged file is not uploaded again, and the manifest alone
defines the deployment, so a file absent from `dist/` is absent from the new
version. A static site like this sends no Worker or Functions bundle.

Limits enforced by Wrangler: 25 MiB per file, and 20,000 files by default (the
plan can change the count).

### Local preview

```bash
npx wrangler pages dev ./dist       # emulates _headers and 404 handling
```
