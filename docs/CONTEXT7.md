# Context7 map — TahtaPilot

Maintained by Claude (CONTEXT7 PROTOCOL in AGENTS.md). Every id below was checked against Context7 on 2026-11-01. Use the id exactly as written; do not call `resolve-library-id` for these. **Gap** = the pinned version is newer than the newest version Context7 has indexed: use the id for long-stable APIs and confirm changes in the Official link.

The boards run **Pardus ETAP 23 = Debian 12 (bookworm)**: systemd 252, apt 2.6, WebKitGTK 2.4x (webkit2gtk-4.1). Check board-side behaviour against these versions, not the newest upstream.

| Area | Pinned | Context7 id | Official (vendorSources) |
|---|---|---|---|
| Go standard library | go 1.27.4 (`go.mod`) | `/golang/go/go1_25_2` — **gap** (newest indexed 1.25); package reference: `/websites/pkg_go_dev_go1_25_3` | https://pkg.go.dev/std · changes in 1.26: https://go.dev/doc/go1.26 |
| WebSocket (Go) | `github.com/coder/websocket` v1.8.15 | `/coder/websocket/v1.8.12` — **gap** (patch releases only) | https://pkg.go.dev/github.com/coder/websocket |
| SQLite driver (Go) | `modernc.org/sqlite` v1.60.1 | `/websites/pkg_go_dev_modernc_org_sqlite` | https://pkg.go.dev/modernc.org/sqlite |
| SQL itself | SQLite 3 | `/websites/sqlite_docs` | https://sqlite.org/lang.html |
| Tauri guides | tauri 2.12.4 | `/tauri-apps/tauri-docs` | https://v2.tauri.app |
| Tauri Rust API | tauri 2.12.4 | `/websites/rs_tauri` — **gap** (indexed up to 2.9) | https://docs.rs/tauri/2.12.4 |
| Rust standard library | stable | `/websites/doc_rust-lang_stable_std` | https://doc.rust-lang.org/std/ |
| X11 client (lab capture, 1.33) | `x11rb` (pinned in 1.33) | `/psychon/x11rb` | https://docs.rs/x11rb |
| JPEG encoder (lab capture, 1.33) | `jpeg-encoder` (pinned in 1.33) | **not in Context7** — record only vendorSources | https://docs.rs/jpeg-encoder |
| React | 19.3 | `/react/react/v19.2.8` — **gap**; guides: `/reactjs/react.dev` | https://react.dev/reference/react |
| Vite | 8.3 | `/vitejs/vite/v8.0.0` | https://vite.dev/guide/ · https://vite.dev/config/ |
| Vitest | 5.0 | `/vitest-dev/vitest/v4.1.6` — **gap** (major 5 not indexed) | https://vitest.dev/guide/ · migration: https://vitest.dev/guide/migration |
| TypeScript | 7.0 | `/microsoft/typescript/v6.0.2` — **gap** | https://www.typescriptlang.org/docs/ |
| PDF rendering | `pdfjs-dist` 6.4.299 | `/mozilla/pdf.js/v6.4.299` | https://mozilla.github.io/pdf.js/ |
| QR codes | `uqr` 0.1.2 | `/unjs/uqr` | https://github.com/unjs/uqr |
| Node.js (repository scripts: gate, guards, strip-c2pa) | node 26 | `/nodejs/node/v26.0.0` (added 2026-11-04 from D102) | https://nodejs.org/api/ |
| Web platform (DOM, Fetch, Service Worker, Clipboard, Wake Lock, IndexedDB) | browsers | `/mdn/content` | https://developer.mozilla.org/en-US/docs/Web/API |
| Board webview engine | WebKitGTK 2.4x (Debian 12) | `/websites/webkitgtk_reference_webkitgtk_stable` | https://webkitgtk.org/reference/webkit2gtk/stable/ |
| Service units | systemd 252 (Debian 12) | `/systemd/systemd/v252` | https://www.freedesktop.org/software/systemd/man/252/ |
| Packages and updates | apt 2.6 / dpkg (Debian 12) | `/debian/apt` | https://manpages.debian.org/bookworm/apt/apt-get.8.en.html |
| Debian packaging | Debian policy | `/websites/debian_doc` | https://www.debian.org/doc/debian-policy/ |
| CI and releases | GitHub Actions (`.github/workflows/ci.yml`), `gh` CLI | `/websites/github_en_actions` | https://docs.github.com/en/actions · https://cli.github.com/manual/ |
