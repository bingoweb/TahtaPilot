# Context7 map — TahtaPilot

Maintained by Claude (CONTEXT7 PROTOCOL in AGENTS.md). Every id below was checked against Context7 on 2026-11-01. Use the id exactly as written; do not call `resolve-library-id` for these. **Gap** = the pinned version is newer than the newest version Context7 has indexed: use the id for long-stable APIs and confirm changes in the Official link.

The boards run **Pardus ETAP 23 = Debian 12 (bookworm)**: systemd 252, apt 2.6, polkit 122, X11 with Cinnamon. Check board-side behaviour against these versions, not the newest upstream.

| Area | Pinned | Context7 id | Official (vendorSources) |
|---|---|---|---|
| SQL itself | SQLite 3 | `/websites/sqlite_docs` | https://sqlite.org/lang.html |
| Rust standard library | stable | `/websites/doc_rust-lang_stable_std` | https://doc.rust-lang.org/std/ |
| X11 client (desktop agent) | `x11rb` (`board/Cargo.lock`) | `/psychon/x11rb` | https://docs.rs/x11rb |
| JPEG encoder (desktop agent) | `jpeg-encoder` (`board/Cargo.lock`) | **not in Context7** — record only vendorSources | https://docs.rs/jpeg-encoder |
| Preact (phone, lab page) | 11.3 | not looked up in Context7 yet — record only vendorSources | https://preactjs.com/guide/v11/getting-started |
| React (only `computer/tahta-ekran/ui`, until ADR 0026 point 3) | 19.3 | `/react/react/v19.2.8` — **gap**; guides: `/reactjs/react.dev` | https://react.dev/reference/react |
| Vite | 8.3 | `/vitejs/vite/v8.0.0` | https://vite.dev/guide/ · https://vite.dev/config/ |
| Vitest | 5.0 | `/vitest-dev/vitest/v4.1.6` — **gap** (major 5 not indexed) | https://vitest.dev/guide/ · migration: https://vitest.dev/guide/migration |
| TypeScript | 7.0 | `/microsoft/typescript/v6.0.2` — **gap** | https://www.typescriptlang.org/docs/ |
| Node.js (only `packages/assets/scripts` and `packaging/debian/server-key.mjs`, until 5.28) | node 26 | `/nodejs/node/v26.0.0` (added 2026-11-04 from D102) | https://nodejs.org/api/ |
| Web platform (DOM, Fetch, Service Worker, Clipboard, Wake Lock, IndexedDB) | browsers | `/mdn/content` | https://developer.mozilla.org/en-US/docs/Web/API |
| Service units | systemd 252 (Debian 12) | `/systemd/systemd/v252` | https://www.freedesktop.org/software/systemd/man/252/ |
| Packages and updates | apt 2.6 / dpkg (Debian 12) | `/debian/apt` | https://manpages.debian.org/bookworm/apt/apt-get.8.en.html |
| Debian packaging | Debian policy | `/websites/debian_doc` | https://www.debian.org/doc/debian-policy/ |
| CI and releases | GitHub Actions (`.github/workflows/ci.yml`), `gh` CLI | `/websites/github_en_actions` | https://docs.github.com/en/actions · https://cli.github.com/manual/ |
