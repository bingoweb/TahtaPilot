# Durum

> CONTINUE PROTOCOL / DEVAM PROTOKOLÜ (AGENTS.md) bu dosyayı okur ve günceller. En yeni bilgi en üstte. Uygulayıcı ajan: ChatGPT (Talvora) veya Codex; kararlar Claude'un (`docs/PROPOSALS.md`).

## Şu an

- **Yön değişikliği (kullanıcı, 2026-12-14, ADR 0019):** dosyalar Pardus'un kendi programlarında açılır, telefon programları, masaüstünü ve sistemi yönetir; TahtaPilot tahtada ekran çizmez; tahta tarafı tamamen Rust'a geçer (ROADMAP Faz 5). Kuyrukta `[–]` olan kartlar düştü ya da bekletildi, yapılmaz.
- **Aktif faz:** Faz 1 — Bağlantı ve içerik gönderimi, ilk okul teslimi (Kapı 0 geçti, 2026-10-27, `faz-0-tamam`; eski Faz 2 içerik kartları bu faza alındı, 2026-10-29)
- **Uygulayıcı değişti (kullanıcı, 2026-12-15):** ChatGPT aboneliği bitti; kuyruktaki kartları sırayla Claude uygular, kartın kendi adımları ve kabul ölçütleriyle, doğrudan `main`'e commit ve iki uzağa push.
- **Devam eden:** (yok)
- **Saha teslim standardı:** Tek uygulama, gömülü test dosyaları/hedefler, test düğmeleri, otomatik ortam bilgisi ve tek rapor. Kullanıcıya terminal komutu, ayar alanı veya doldurulacak şablon verilmez; yeni saha testleri de aynı uygulamaya eklenir.

## Ajan kuyruğu (sırayla, ilk `[ ]` alınır)

- ✅ **Kapı 0** — 2026-10-27 kullanıcı onayladı; Faz 1 açık.
- [x] **1.15** — Okul logosu ve geliştirici imzası: tema derleme anında, `SchoolMark`, `Credit` (kullanıcı isteği 2026-10-29). **[~] görsel kontrol bekliyor (Claude)**.
- [x] **D14** — Corrected exactly three Turkish field-app strings; all checks passed. **[~] Visual check pending (Claude).**
- [x] **D21** — Stage engine now retains and patches every `approval` change, including clearing the card; three acceptance tests and the full gate passed. **[~] Visual verification pending (Claude).**
- [x] **1.10a** — Server phone WebSocket, P-256 challenge, device lease, ack/state routing and SPA; Go race, Linux vet, full gate passed. **[~] Visual check pending (Claude).**
- [x] **1.17** — Signed board updater, instant verified installation, cached-package rollback, daily dependencies, daemon status, systemd timer/path and guarded shell restart implemented. Go race, Linux vet, TypeScript/Cargo and full gate passed; field [~].
- [x] **1.17b** — Authenticated release webhook, atomic update signal, notify-all long-poll wake-up and durable board trigger file implemented. Race, Linux vet and full gate passed; live field [~].
- [x] **1.18** — Signed release publisher, `A.BBB` versions, one-channel GitHub Actions release job, and cached HTTP Range mirror. Acceptance tests, Go race, Linux vet and full gate passed; secrets/live boards [~].
- [x] **1.18b** — Public release page renderer and automated README/LICENSE/assets sync added; three acceptance tests, Go race, Bash syntax and full gate passed. **[~] First real GitHub page sync pending Claude.**
- [x] **D32** — Mirror package downloads no longer block manifest requests, survive board disconnects and support 600 requests/min per school IP. Red/green acceptance, five repeated race checks, Linux vet and full gate passed. **[~] VPS deployment pending.**
- [x] **D33** — GitHub Actions queues pending runs (`queue: max`) without cancelling earlier pushes; all four packaged systemd units use mode 0644. Red/green checks, YAML validation, Debian package build, Pardus container `SMOKE OK`, zero executable warnings and full gate passed. **[~] Real ETAP 23 field verification pending.**
- [x] **1.7c** — (Claude) Stage QR view in the "Sınıf Defteri" design: invite every 55 s with a countdown, 10 s error, manual 3-minute mode with close button, `uqr` 0.1.2 matrix. Tests, tsc and full gate passed; screenshots at 1600×900 and 1920×1080 checked. **[~] Real ETAP flow with 1.8e (User queue 1.7b).**
- [x] **1.8e** — (Claude) Stage approval card "Yoklama": full-screen white board, magnet index card, phone name with ellipsis, 132u "Onayla"/"Reddet" dispatching `approval.decide`; shown before the QR view and every scene. tsc and full gate passed; screenshots checked. **[~] Real ETAP approval (User queue 1.7b).**
- [x] **1.8f** — (Claude) Phone pairing screens A–E on the notebook page: highlighted headings, scan picture with ruler, three steps, live name label, waiting circle, tick + stamp + star, red error banner with crossed label and margin note; `pairingView.ts` maps the five errors. Tests, tsc and full gate passed; 320/390 px and reduced motion checked. **[~] Real phone (User queue 1.10b phone field).**
- [x] **1.19** — Board self-test runs five checks once per installed version; reports are signed, validated, retained (last 50), and published as optional GitHub commit statuses. Red/green acceptance, Go race, Linux vet and full gate passed. **[~] Real ETAP 23 field verification pending.**
- [x] **1.20** — Signed server and phone-web assets, VPS updater with atomic switch, health check, rollback, timer and hook signal; all tests and full gate passed. **[~] One-time VPS installation pending user/Claude.**
- [x] **1.10b** — Phone P-256 device key in IndexedDB, signed WebSocket authentication, reconnect after sleep/background, intent resend, snapshot sync, persistent last state and standby handling. 12 red/green acceptance tests, TypeScript, phone build and full gate passed. **[~] Visual/real phone verification pending (Claude).**
- [x] **1.8d** — Phone pairing screens A–D, QR invite routing, board approval polling, secure device-key redemption, session persistence and forgotten-phone reset. Red/green acceptance tests, TypeScript, production phone build and full gate passed. **[~] Visual review at 320/390 px pending (Claude).**
- [x] **1.7b** — Daemon-to-stage QR invitation request and owner persistence: signed bounded invite response, one-shot IPC delivery, atomic 0600 owner file, paired welcome and typed Sahne frames. Red/green acceptance, Go race, Linux vet, TypeScript, Vitest and full gate passed. **[~] Actual ETAP 23 flow pending after QR and approval cards.**
- [x] **1.11** — Phone Live and Tools logic, safe ACK feedback, timed offline states and board-name header with plain existing styles; four red/green feedback tests, 34 phone tests, production build and full gate passed. **[~] Visual check pending (Claude, 320/390 px).**
- [x] **1.12** — Stage handle, ordered tool menu, QR access, disconnect/forget confirmations and timer-ring scene logic; four red/green tests, stage production build and full gate passed. **[~] Visual review and real ETAP 23 readability pending (Claude/user).**
- [x] **1.12v** — (Claude) Stage look: aluminium handle with grooves, white sticker rows in the menu, sticker stage buttons; scenes on the white board: attention with highlighter and red underline, timer with marker digits, ruler and bell (red in the last 10 s), corner timer note over other scenes; same look in the phone preview. Tests, tsc and full gate passed; screenshots checked. **[~] 4 m readability on a real board (User queue).**
- [x] **D51** — Automatic board self-test reports seven checks (including clock offset and vault session readability); server accepts the two check names; red/green acceptance, Go race, Linux vet and full gate passed. **[~] Linux permission and real ETAP 23 field verification pending.**
- [x] **D52** — Server field journal measures one ACK per intent with type and milliseconds, board gaps above the configured hold margin, and phone ready/reconnect times; fake-clock tests, Go race, Linux vet and full gate passed. **[~] Monday classroom field metrics pending (existing user queue).**
- [x] **D53** — Board status writes in-use changes immediately; release installation defers while phone control is active, with a 12-hour cap and stale-status fallback. Red/green, board/update Go race, Linux vet and full gate passed. **[~] Real ETAP 23 classroom update verification pending (Monday field test).**
- [x] **D54** — Board self-test delivery retries until success or cancellation; signed polls carry remote repeat requests with durable handled tokens; the server records readable field logs. Red/green, 10 repeated concurrency race checks, board/server Go race, Linux vet and full gate passed. **[~] Real ETAP 23 remote repeat and journal verification pending (Monday field test).**
- [x] **D56** — Dependency upgrades skip deferred-in-use rounds; daemon initializes in-use from a persisted controller object on restart. Red/green, board/update Go race, Linux vet and full gate passed. **[~] Real ETAP 23 lesson and restart verification pending (existing Monday field test).**
- [x] **D39** — Stage clears the QR invitation URL, error and request timestamp when the QR view closes; red/green check, Sahne 34 tests, TypeScript and full gate passed. **[~] Visual verification pending (Claude); real ETAP 23 QR reopen pending (Monday field test).**
- [x] **D41** — Successful board pairing decisions end manual QR mode after sending the decision frame; focused red/green check, Sahne 34 tests, TypeScript and full gate passed. **[~] Visual verification pending (Claude); real ETAP 23 pairing check pending (Monday field test).**
- [x] **D43** — Both successful phone approval paths write `tp.paired` before the ready screen; focused red/green assertion, Kumanda 35 tests, TypeScript and full gate passed. **[~] Real phone reload and visual review pending (Claude / Monday field test).**
- [x] **D47** — Stage rejects an unanswered pairing approval after five minutes using a per-pairing timeout, with cleanup on replacement or dismissal; red/green QR model test, Sahne 35 tests, TypeScript and full gate passed. **[~] Visual review (Claude) and real ETAP 23 timeout test pending (Monday field test).**
- [x] **D42** — Board signs the same method and path only in distinct Unix seconds; all eight signing sites use a context-cancellable wait. P-19 fixture clocks advance with server time; red/green tests, board Go race, Linux vet and full gate passed. **[~] Real ETAP 23 retry/pairing verification pending (Monday field test).**
- [x] **D44** — Timed-out Linux LibreOffice receives process-group SIGKILL and a 5-second WaitDelay; other platforms retain their prior setup. Red/green helper check, board Go race, Linux vet and full gate passed. **[~] Linux-only shell child exit test skipped on Windows; Linux runtime verification pending (Claude).**
- [x] **D62** — Release: test-only commits no longer trigger a release; notes use unique `Sürüm notu:` lines and public history comes from published releases. Red/green page tests, release Go race, shell syntax and full gate passed. **[~] First published release/page verification pending (Claude).**
- [x] **D64** — Release: only product paths publish, history excludes note-less releases, and LATEST uses TRT. Red/green page test, Go race, eight-path Bash scope check, shell syntax and full gate passed. **[~] Live release/page check pending (Claude).**
- [x] **D67** — Board: cleanup errors do not strand prepared files. Red/green regression, board Go race, Linux vet and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D68** — Server: a phone paired with two boards connects to the last scanned board. Red/green end-to-end regression, server race and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D69** — Protocol/server/board/stage: iPhone `.mov` videos are accepted as video. Red/green Go and Rust regressions, contracts, protocol tests, server/board race, cargo check and full gate passed. **[~] Real ETAP field playback pending after 2.5.**
- [x] **D48** — Phone: an intent reported as failed is never sent again. Red/green timeout and reconnect regression, kumanda tests and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D58** — Updater: TahtaPilot releases install at once again, even during a lesson (user confirmed ADR 0012). Red/green regression, update race, Linux vet and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D57** — Updater: silent, fully automatic Pardus system updates whenever the board is not under phone control; never reboots (ADR 0013). Red/green command/order/schedule/disk/error tests, board system self-test and nine-check report validation; Go race, Linux vet, full gate passed. **[~] Self-test system check passed on 0.221 (2026-12-14); a real package round is read with D109's `journal`.**
- [x] **D70** — Pardus updates run independently, package by package, pausing between packages during phone control (ADR 0013 amended 2026-11-01). Red/green system/CLI tests, update/board Go race, Linux vet, shell syntax and full gate passed. **[~] Ninth self-test check (system) passed on 0.221 (2026-12-14); the service's package round is read with D109's `journal`.**
- [x] **2.5** — Phone Send: file/photo pickers, signed metadata upload ticket and progress, lesson content controls, and session-only last-10 Bag. The web-address button awaits the separate 2.7 LinkSheet card. Red/green tests, phone build and full gate passed. **[~] Visual check pending (Claude).**
- [x] **2.4v** — (Claude) Content scene look with painted art, Kalem method (DESIGN §7.8 as built, 2026-11-06). Shipped on the user's decision after 7 Kalem audit rounds (2,30 → 3,18 of 5; pass line 4,3 not reached). **[~] Physical board check and further polish in [C] 2.4w.**
- [x] **D74** — Phone send preparing, dedup 100%, offline board wait, accessible page/zoom labels and Bag sentAt delivered. Two red/green regressions, 56 phone tests, typecheck and full gate passed. **[~] Visual check pending (Claude).**
- [x] **2.7** — Confirmed phone web addresses open in the board's system browser through a strictly validated Tauri command. Four red/green URL tests, two Rust tests, 60 phone tests, both Rust configurations and full gate passed. **[~] Visual (Claude) and physical ETAP browser checks pending.**
- [x] **2.6** — Android share target: an optional installed Chrome app receives files and URLs from the Android Share menu, confirms them, and uses the existing 2.5/2.7 sending flow; a no-cache service worker and fallback POST route are in place. Four red/green inbox tests, two server acceptance tests, phone production build and full gate passed. **[~] 390 px visual review (Claude) and actual Android/ETAP 23 field verification pending.**
- [x] **D83** — Share target: a shared file that cannot be read or saved still redirects into the app. **[~] Visual check pending (Claude); existing 2.6 Android field check remains pending.**
- [x] **D85** — Each share attempt carries a time stamp; the app accepts only a record with the matching stamp (P-28 decided). **[~] Visual check pending (Claude); existing 2.6 Android field check remains pending.**
- [x] **D90** — The board release carries only the deb and its two signature files. VPS updater reinstalled from D89 on 2026-11-02 (User queue "D89 VPS" done). **[~] CI, three live board release assets and VPS /healthz pending (Claude).**
- [x] **D82w** — (Claude) Cosmetic audit look pass on the board and pairing screens; looks of D80 and D81. **[~] 2026-12-14: the handle menu could not be opened from the lab (press → D110) and the collapsed handle is too large (→ [C] H1.1); 4 m legibility of the scenes is fine apart from the timer colon (→ T1).**
- [x] **1.35** — Lab page at /lab (plain markup). **[~] Visual check pending (Claude).**
- [x] **1.35v** — (Claude) Lab page look: painted service bench (DESIGN §7.11, 2026-11-06). Shipped with 2.4v after 7 Kalem rounds (2,25 → 2,4–2,7 of 5). **[~] Polish continues in [C] 1.35w.**
- [x] **2.8** — Sending never asks the teacher to try again: automatic retries, screen kept awake, data question above 50 MiB. **[~] Visual review pending (Claude).**
- [x] **2.9** — Several files in one go: picker and Android Paylaş take up to 10 files, sent in order, board ends on the first, phone moves between them. **[~] Visual and physical field review pending (Claude).**
- [x] **2.10** — "Kopyaladığını gönder": a copied photo or link is sent with one touch (iPhone path). **[~] Visual and physical field review pending (Claude).**
- [x] **D100** — Video and audio play on the board from a blob URL (WebKitGTK cannot play the asset: scheme; reproduced in the ETAP image); the package depends on gstreamer1.0-tools for the media self-test (classroom board 0.190: media and stage failed). Board 0.216 self-test passed media and stage (2026-11-04). **[~] A video sent from a phone playing on the physical board remains (2.8–2.10 field).**
- [x] **D99** — More than ten files start sending at once; the limit line shows for 4 s on top (today the phone waits 4 s first). **[~] Visual check pending (Claude).**
- [x] **2.9v** — (Claude) Look of batch, retry and paste (2026-11-03, DESIGN §7.3 "as built"). **[~] Retry and real batch states on a physical phone pending (Claude).**
- [x] **T1** — (Claude) Timer colon no longer runs into the zero: digit cell 0.72em (widest figure "0" is 0.682em of ink at weight 800), colon without negative margin (field 2026-12-14); CI pins modern-tara v0.10.0 in the same commit. **[~] Board check after the next release (Claude, lab).**
- [x] **D109** — Safe failure reasons, bounded fixed Linux journal command, per-board open poll counts and CLI deadline message; all targeted tests, Linux vet, modern scan, full gate and GitHub CI 49286697851 passed. **[~] Classroom board diagnostics (Claude).**
- [x] **D110** — Lab press and reload listeners ignore events for the other window; content scenario waits for video media and starts playback before its shot. Seven new tests passed, TypeScript, full gate and GitHub CI 49289637826 passed. **[~] Classroom board scenarios (Claude).**
- [x] **D112** — Seven-day SQLite field measurements and token-protected 1–168-hour summaries; nearest-rank statistics, CLI Turkish block and raw JSON. Targeted tests, migrations, Linux vet, full gate and GitHub CI 49302371070 passed. **[~] Classroom field summary (Claude).**
- [x] **D113** — Repeat blocks judge minPass, until checks maxMs and the last material ID; unique generated or padded fixtures and Turkish p50/p95 summary. All lab tests, full gate and GitHub CI 49306820407 passed. **[~] Classroom Kapı 2 item 1 measurement (Claude).**
- [x] **D114** — Linux-only info health reports daemon and shell RSS, oldest shell uptime, vault size/count and open FDs; missing values omitted. Windows info test, Linux vet, full gate and GitHub CI 49309950450 passed (including Linux fixture test). **[~] Classroom health readings (Claude).**
- [x] **D115** — Screen blank/freeze/show, optional overlay schema and strict snapshot parsing, frozen scene and live phone preview, automatic clearing on control end, handle and lab targets. Targeted tests, full gate and GitHub CI 49316950588 passed. **[~] Classroom and visual verification (Claude).**
- [x] **D116** — Recent file metadata persists locally for up to seven days and ten entries, scoped by board name; restored files reopen without uploading, expired entries are removed with feedback. All 134 controller tests and full gate passed. **[~] Phone demo reload and reopen (Claude).**
- [x] **D137** — DONE by Claude (audit 2026-12-14-03): field events recorded while the server drains on shutdown, or flushed by an abandoned lab request, are no longer lost.
- [x] **D138** — DONE by Claude (audit 2026-12-14-04): a phone that ends control while the board is offline now queues `system.controller {name:null}`, so the returning board drops the old badge, its in-use flag and a dark or frozen screen. Red/green `TestControllerIntentWhileBoardOffline`, server race passed.
- [x] **D139** — DONE by Claude (audit 2026-12-14-04): lab token failures are read and counted in one critical section (parallel wrong tokens can no longer slip past the 10-per-minute limit), expired windows are dropped and at most 4096 failing clients are kept (fail closed). Red/green `TestLabFailuresCountedAndPruned`, server race passed.
- [x] **D124** — Go 1.27.5, Node 26.15.0, pnpm 12.29.0, Rust 1.100.1 security pins; Go archive SHA-256 check and pinned release image; only P-40-approved pnpm lock changes. Frozen install, unchanged Go dependency resolution, version checks, modern scan and full gate passed.
- [x] **5.1** — Read-only desktop probe via lab and tp-lab; server validation, daemon IPC, CLI output and Rust helpers tested red-to-green. P-41/P-42 decisions followed; full gate passed. Classroom measurement done by Claude 2026-12-15 (ROADMAP Faz 5 "Measured on the classroom board").
- [x] **D136** — (Claude) Lab fixes: `handle.screen-show` in the shell's `LAB_TARGETS` with a test that keeps the three target lists equal, the lab state document's `rev` follows its envelopes, the shell `hello` frame reports the screen as `WxH@dpr`. Red/green tests and full gate passed. **[~] `press handle.screen-show` and `info` → `screen` on the classroom board after the release (Claude, lab).**
- [x] **D115v** — (Claude) Phone look of D115 and D116: Karart/Dondur as a notebook row (the active one inked, reading "Ekranı aç"), the screen state as a yellow note on the preview (blank also darkens it), "Son gönderilenler" with "Bugün / Dün / 8 Ara" before the time, paper-coloured manifest and `theme-color`. Red/green tests, phone demo at 320/390 px and full gate passed. **[~] Real phone (Claude).**
- [–] **D126** — Blank screen covers the taskbar and opens on a tap; frozen board shows only "Ekranı aç" (user decision 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D117** — Class list kept only on the board and a fair picker from the phone. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D118** — Teams with scores from the phone; members split on the board. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D119** — Break screen at the break bell (off until the school's bell times are in the theme). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D120** — Classroom sounds from the phone (logic and placeholder; sounds in [C] F3v). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **F3v** — (Claude) Look, motion and sounds of D115/D126, D117–D120 (Kalem): blank/freeze (the tap-to-open black layer and the frozen board's single "Ekranı aç"), picker, class list editor, teams, break screen, the four classroom sounds. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D121** — Document camera: live frames from the phone's camera to the board (ADR 0017). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D122** — Drawing over the open page from the phone (ADR 0018). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D121v** — (Claude) Look of the camera view and the drawing pad on the phone and of both on the board. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **D123** — Lab phone list and individual revocation implemented; server and UI tests, race, Linux vet, modern scan and full gate passed. **[~] Live lab browser verification pending Claude.**
- [x] **D127** — Common HTTP security headers and fixed HTML-only CSP implemented; eight route cases and panic recovery test, modern scan and full gate passed. **[~] Live browser CSP verification pending Claude.**
- [x] **D128** — Specified web dependencies updated; frozen install, lockfile version checks, phone build and full gate passed. **[~] Phone demo and board shot pending Claude.**
- [–] **D129** — Go modules (websocket, sqlite, x/sys) and Tauri 2.13 updates. **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [x] **D130** — Pinned `govulncheck` v1.11.0 joins the full gate after `go vet`; scan and full gate passed.
- [–] **D131** — pdf.js 6.5 (board check of the new renderer worker in the user queue). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D133** — Page jump from the phone (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D134** — Pan the open page from the phone (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D135** — The board's own recently opened list (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **N1v** — (Claude) Look of the page sheet, the pan pad and the board's recent view. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **4.4** — (Claude) One-page teacher guide with screenshots (`docs/OGRETMEN-REHBERI.md`), after D123 and N1v. **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [–] **M4** — Modern constructs in `apps/kumanda/src` (P-36: vendor prefixes and falsy `||` fallbacks stay; modern-tara 0.7.1 rates them `low`, no waivers). **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [–] **M5** — Modern constructs in `apps/sahne/src`. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **D132** — Phone-only Turkish Playpen Sans subset and WebP logo; build sizes and local browser requests verified, all theme tests and full gate passed. PNG retained unused per P-45 for D132c. Visual check passed (Claude, 2026-12-15): phone demo at 320/390 px without horizontal overflow, only the WebP logo and `playpen-sans-tr.woff2` requested, ç ğ ı İ ö ş ü Ç Ğ Ö Ş Ü ₺ drawn in Playpen Sans at 400 and 700.
- [x] **M6** — Shared packages and scripts modernised: all 25 initial high-confidence findings resolved, 27 low-confidence findings retained; workspace tests, typecheck, phone build and full gate passed. Scenes approved by Claude (2026-12-15): the only scene changes are `rgba(r,g,b,a)` → `rgb(r g b / a)` and a template string for the credit font size, the same computed values.
- [x] **D132c** — (Claude) Unused `packages/theme/themes/sahin-sevin-logo.png` deleted after its SHA-256 matched P-44/P-45 (811a237b…6692); recoverable from git history.
- [–] **M7** — Modern Go constructs in `internal/board` (P-37 decided: `go fix` one analyzer per call). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **M8** — Server modernisation: 18 high-confidence Go findings resolved, three audit changes applied; all-lines scan, server tests, Linux vet and full gate passed.
- [x] **M9** — Go's own `go fix` modernised 14 high-confidence findings in `cmd/` and the other `internal/` packages (9 files); all-lines scan 14 high → 0, whole-repository JSON: 34 high all in `internal/board/`, 2 low in `internal/e2e`; Linux vet and full gate passed.
- [x] **5.2** — (Claude) Rust board workspace `board/`: `tp-protocol` (envelopes, enrolment, response canonical) and `tp-signing` (request signing, response check, identity file) proven against `contracts/fixtures` and the new Go-generated `contracts/fixtures/signing` vectors; stub binaries `tahtapilotd`, `tahtapilot-masaustu`; cargo fmt/clippy/test in the gate and CI. Next: 5.3 (protocol, ADR 0020).
- [x] **5.3** — (Claude) Pardus management protocol (ADR 0020, state model 2): `contracts/schema/v2` and `contracts/fixtures/v2` (21 valid, 23 invalid) held by ajv, Rust `tp-protocol::v2` (the board's enforcement point) and TS `packages/protocol/src/v2.ts`; server: `model=2` poll flag (`boards.state_model`), 4-digit pairing code in `system.approval` with `POST /v1/pair/confirm` (three wrong tries reject), `POST /v1/board/frame` relayed as a binary WebSocket message to the lease holder only; PROTOCOL.md §12. Next: 5.4 (Rust `tahtapilotd`).
- [x] **5.4** — (Claude) Rust `tahtapilotd` at parity with the Go service, state model 2. **5.4a (2026-12-16):** configuration, endpoints, enrolment with the Go receipt, signed long-poll and events transport, main loop. **5.4b + 5.4c (2026-12-16):** state owner, desktop agent socket (PROTOCOL §13), vault and material download, acks and state events, lab (§11, `shot`/`probe`/live frames through the agent), self-test (`version`, `server`, `clock`, `shell`, `vault`, `system`), `status.json`, update signal, log ring. Not packaged before 5.7. Next: 5.5 (`tahtapilot-masaustu`).
- [~] **5.5** — (Claude) Rust `tahtapilot-masaustu`. **5.5a (2026-12-16):** shared agent line types (`tp_protocol::agent`), reconnecting socket link, X11 windows and focus through EWMH, XTEST key maps per program kind, frames (after actions, live for 60 s) and lab shots, `gio open` with the default program's kind, `app.launch`, `pactl` audio, screen lock. Next: 5.5b (D-Bus: pairing and power notifications, MPRIS, logind, menu shortcuts, QR, `probe`).
- [–] **2.4w** — (Claude) Polish of the content scene until the Kalem audit passes (open: originality / signature motion, painted page mat). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [C] **1.35w** — (Claude) Polish of the lab page until the Kalem audit passes.
- [–] **H1.1** — (Claude) On the physical board the collapsed handle is a pale square of about 200 × 195 px at the right edge (y ≈ 594), not 28 × 120, and takes the clicks under it (field 2026-12-14); reproduce the window's minimum size in the ETAP 23 image and fix it. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **1.12w** — (Claude) Attention and timer scenes get the painted frame and tray of 2.4v (today a flat tray and grey smudges); also: the "Tahtaya geldi" sticker covers landscape slides for a few seconds, "Sayfa n / m" sits on the slide's corner, and the timer ruler shows 1–4 for a 60-second timer (field 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **H1** — (Claude, user request 2026-11-12) Slim board handle (28 × 120, 60 % opacity at rest), hidden while another app is full screen (Rust X11 read-only watcher, ADR 0016) and for 15 min via "Tutamacı 15 dakika gizle". **[~] Field 2026-12-14 (lab shots): the collapsed handle is about 200 × 195 px on the board → [C] H1.1; full-screen hiding not yet checked.**
- ⛔ **Kapı 1** — first school delivery (connection + content sending); the next phase does not start without the user's approval.

## Kullanıcı kuyruğu (ajan yapamaz; ajan hazırlar ve hatırlatır)

- [ ] **Cloudflare Web Analytics kapatılsın** (Claude, 2026-12-15) — Cloudflare, `tahtapilot.taylansoylu.tech` sayfalarına kendiliğinden bir ölçüm betiği (`beacon.min.js`) ekliyor; güvenlik başlığı bunu engelliyor, ama telefonda boşuna bir istek ve konsol hatası doğuyor ve öğretmen ziyaretlerini üçüncü tarafa saymak ürünün ilkesine aykırı. Cloudflare panelinde: alan adı → Analytics & Logs → Web Analytics → bu site için "Automatic setup"/RUM kapalı. Altyapı değişikliği olduğu için yalnız kullanıcı yapar.

- [x] **D128 visual verification** — Done 2026-12-15: live phone page (release 0.245) at 320/390 px renders the pairing screen with Playpen Sans and the logo, no horizontal overflow, no console error besides the blocked Cloudflare beacon below; the board screen leaves the product (ADR 0019), so no board shot (Claude). Original: Claude checks the phone demo at 320/390 px and a lab shot of the board after the release; no live device verification performed by the agent.

- [x] **D127 live browser CSP verification** — Done 2026-12-15: live `/` and `/lab` send the fixed CSP, Permissions-Policy, COOP, nosniff and no-referrer; Chromium shows one violation only, Cloudflare's injected `static.cloudflareinsights.com/beacon.min.js`, which the CSP rightly blocks (see the Web Analytics line) (Claude). Original: Claude checks the console on the live phone and lab pages during pairing, sending, live preview and a lab shot; no live browser or server verification performed by the agent.

- [x] **D123 live lab device management** — Done 2026-12-15 (API): `GET …/devices` on the classroom board lists the two paired phones (no lease, not revoked), `DELETE` of an unknown device answers 404; Claude did not revoke a real phone (the user's own); the confirmation dialog is covered by the panel tests (Claude). Original: Claude verifies the selected board's paired phones and the removal confirmation in the live lab browser; verifies revocation and reconnection behavior on the live server. No live server or real browser verification performed by the agent.

- [~] **5.1 classroom desktop measurements** — After the release reaches ETAP 23, Claude runs `tp-lab probe`, verifies every key and a response within 20 s, and writes the measured facts into cards 5.2–5.5. No physical board measurement performed by the agent.

- [x] **D116 phone demo reload and reopen** — Done 2026-12-14: in the phone demo at 320/390 px a sent file survives a reload and reopens with "Tekrar aç"; no horizontal overflow (Claude). Look in [C] D115v. Original: Claude verifies at 320/390 px that a sent file remains after a reload, reopens with one tap, and an expired entry disappears with feedback. No real phone or visual browser verification was performed by the agent.

- [–] **D115 classroom and visual verification** — 2026-12-14 (board 0.230, lab): freeze shows the frozen scene while the live one changes, and `intent screen.show` restores the screen; but the blanked board leaves the taskbar visible, the handle hides so nothing reopens it, and `press handle.screen-show` answers `bad_target` → D126 and [C] D136. After D126: Claude blanks the board from the lab, checks the black covers the taskbar, taps it (`press stage.blank`) and sees the screen return; freezes it and sees only "Ekranı aç". **Dropped: ADR 0019 removes blank/freeze.**

- [x] **D114 classroom health readings** — Done 2026-12-14: `tp-lab info` on 0.230 reports daemonRss 12, shellRss 612, openFds 10, vaultFiles 5 (Claude). Original: Claude verifies `tp-lab info` on the classroom board after the release and starts recording `health` in the morning check. No physical board or morning-check execution performed by the agent.

- [x] **D113 classroom Kapı 2 item 1** — Done 2026-12-14: `kapi2.json` on board 0.230 passed all five (PDF 10/10 p50 2.4 s p95 3.1 s, photo 0.6/1.2 s, Word 1.2/1.2 s, PowerPoint 1.2/1.3 s, video 8.6/8.7 s); recorded in ROADMAP Kapı 2 item 1, whose phone mobile-data leg stays open (Claude, lab). Original: Claude runs `tools/lab/scenarios/kapi2.json` against the classroom board and records the results in Kapı 2 item 1. The agent tested the runner and fixture formats locally, not the actual board; the phone's mobile-data leg remains a separate field observation.

- [x] **D112 classroom field summary** — Done 2026-12-14: `tp-lab field --hours 168` answers with the Turkish block (0 acks so far, 4 self-tests, the last passed) (Claude). Original: Claude verifies `tp-lab field` against the classroom board after the server update; no production server or physical board was accessed by the agent. The new table collects events from deployment onward.

- [x] **D110 classroom scenarios** — Done 2026-12-14: `handle.json` (9 steps) and `content.json` (13 steps) passed on board 0.230 (Claude, lab). Original: Claude runs `handle.json` and the corrected `content.json` on the classroom ETAP 23 board after release; actual window dispatch and the playing video shot with its progress line remain field checks.

- [x] **D109 classroom diagnostics** — Done 2026-12-14: `boards` shows polls=1, `journal` reads the board journal, the only `reason` is `http_502` around server restarts at release time (benign) (Claude). Original: After the release reaches the physical ETAP 23 board, Claude verifies `tp-lab journal`, safe `reason` values and the `polls` field; no physical board verification was performed by the agent.

- [–] **Zil saatleri** — Kullanıcı okulun ders başlangıç ve bitiş saatlerini Claude'a yazar; Claude bunları tema dosyasına işler ve D119'un teneffüs ekranı açılır (kullanıcı, 2026-12-14: "Sonra yazacağım"). **Dropped: the break screen left the product (ADR 0019).**

- [–] **H1 handle on the board** — After the update reaches the board: the handle is a thin tab; open a video or the browser full screen (F11) and the handle disappears, leaving full screen brings it back; "Tutamacı 15 dakika gizle" hides it. Tell Claude if any of the three does not happen. **Dropped: ADR 0019 removes the handle.**

- [x] **D105 media progress visual** — Done 2026-12-14: on board 0.221 the H.264 and VP9 videos played to 0:03 / 0:03 with the progress line, the MP3 showed "Oynatılıyor" (Claude, lab shots). Original: Claude styles and visually checks the audio/video progress line and elapsed/total text in 2.4w, then verifies on the physical ETAP board; only automated stage tests and typecheck ran here.

- [~] **D104 lab visual** — Claude verifies in the lab preview that changing the selected board clears the previous receipt and feedback, and failed self-test check names appear in Turkish. Automated tests passed; no DOM or physical board visual check was performed by the agent.

- [x] **D100 physical ETAP** — Self-test done 2026-11-04: classroom board 0.216 reported every check passed (media and stage included); the phone-video playback moves to the 2.8–2.10 field item. Original: After the release, Claude reads the classroom board's next self-test (expected media=passed, stage=passed [pdf 2 pages, video ok, audio ok]) and checks that a video sent from the phone plays. Board reports 0.180/0.190 already show vault and system passing (D94).

- [~] **2.10 copied content visual and field** — Look approved with 2.9v at 320/390 px (Claude, 2026-11-03); physical devices remain. Original: Claude checks the new quiet button, empty status and focused PasteSheet at 320 and 390 px; on real iPhone and Android devices, copy photos and links from another app and confirm delivery to a physical ETAP 23 board. No physical phone or board was tested by the agent.

- [~] **2.9 batch visual and field** — Look built in 2.9v (stack sheet, navigator checked at 320 px); real batch on a phone remains. D99: Claude verifies the four-second file-limit notice stays visible over active preparation at 320/390 px and on a physical phone. D101: verified by Claude in the phone demo at 320/390 px (2026-11-03); physical phone remains. Original: Claude checks the picker, ordered progress, one aggregate data confirmation, partial failure list and previous/next file controls at 320 and 390 px; verify Android multi-file Share and physical ETAP 23 separately.

- [~] **2.8 retry visual** — Claude checks the "Bağlantı koptu, yeniden deneniyor…" status and the "Tekrar dene" button at phone widths 320 and 390 px. Physical Android/iPhone/ETAP 23 verification remains in the existing 2.8–2.10 field item.

- [x] **1.32 physical ETAP lab** — Done 2026-12-14 (board 063a03a2, 0.221): info, logs, selftest, shot, live (2 frames in 12 s) and reload work and the JPEGs arrive; `press` of handle targets → D110; unanswered spells → D109. Original: After the board installs the lab-capable release, Claude runs `tp-lab info`, `logs`, `selftest`, `shot`, `live`, `press`, and `reload` against the classroom ETAP 23 board through the signed poll, checks that uploaded full/live JPEGs and results arrive, and records failures. Only a fake shell and server were used by the agent.

- [x] **D90 live release verification** — Done 2026-11-03: CI green; v0.210 holds only `tahtapilot_0.210_amd64.deb`, `manifest.json`, `manifest.json.sig`; bingoweb/tahtapilot-sunucu has the server files of the newest five versions; VPS `/healthz` 0.210. Original: After this product release, Claude checks that its CI is green; `gh release view -R bingoweb/tahtapilot-releases --json assets` lists only the one Debian package, `manifest.json` and `manifest.json.sig`; the VPS `/healthz` reaches the same version. Not checked live by the agent.

- [x] **D96 physical ETAP self-test** — Done 2026-11-04: media passed on 0.216, so there is no error cause to read; accepted. Original: After the release, Claude reads the classroom board's next remote media self-test through the lab and confirms the detailed GStreamer cause. The agent did not run the physical ETAP 23 board.

- [x] **D89 live release verification** — Done 2026-11-02 (CI run 41455964114 green; sunucu v0.175 has both files). Claude checks that this commit's CI is green and its new server release contains `tahtapilot-server_<version>_linux_amd64` and `tahtapilot-web_<version>.tar.gz`. VPS updater reinstall remains in the separate D89 VPS user queue after release verification.

- [x] **D94 physical ETAP self-test** — Done 2026-11-04: board 0.216 self-test, vault/stage/system/media all passed. Original: After the release, Claude reads the classroom board's next self-test through the lab and verifies vault/stage/system results and the actual media error detail. No physical ETAP 23 board was operated by the agent.

- [x] **D95 live release cache** — Done 2026-11-02 (0.174: 8 min 24 s, saved; 0.175: restored, 2 min 34 s). On the first product release after D95, Claude checks that the cache post-step says `Cache saved`. On the second, Claude checks `Cache restored` and the package build duration is below 2.5 minutes, then records both timings. This CI-only commit does not publish a release.

- [~] **1.35 lab page visual** — Claude checks the lab page at 1440 × 900 and 390 px after 1.35v styling. No physical phone or browser visual check was performed by the agent.

- [~] **1.33 physical ETAP 23 capture** — After the lab-enabled daemon and shell release, Claude runs `tp-lab shot` against the actual classroom ETAP 23 X11 session and verifies the full desktop JPEG, size limits, and no visible UI change. No physical board was operated by the agent.

- [x] **D91 live release cleanup** — Done 2026-11-02 (exactly v0.171–v0.175). After the next product release, Claude checks that bingoweb/tahtapilot-releases contains exactly the newest five releases; this CI-only commit does not publish a product release.
- [~] **D81 phone visual** — Claude checks the pairing name placeholder, the two suggestion buttons and focus on the connect button on a physical phone. No physical phone was opened by the agent.

- [x] **D89 setup** — Done 2026-11-02 with the user's go-ahead: Claude created the public repository bingoweb/tahtapilot-sunucu with a one-line Turkish README (commit 1546c36). TP_RELEASES_TOKEN is still the user's classic token with `repo` scope (secret unchanged since 2026-10-30), which already writes to every bingoweb repository; if it is ever replaced by a fine-grained token, that token must include tahtapilot-sunucu (Contents: write). D89 is now `[ ]`. Original: After the 2 Nov field test, with the user's go-ahead for that action: Claude creates the public repository bingoweb/tahtapilot-sunucu (one-line Turkish README), and the user (or Claude in the browser with the go-ahead) gives the TP_RELEASES_TOKEN token write access to it. Then D89 becomes `[ ]`.
- [x] **D89 VPS** — Done 2026-11-02 with the user's go-ahead: updater built from 5f7422e (sha256 76cb4497…), installed (old binary kept as .bak-d89), one round complete, `/healthz` 0.175; the failed `.path` unit was reset and started (cause → D97). Original: After D89's release: with the user's go-ahead, Claude rebuilds tahtapilot-server-update from that commit, reinstalls it on the VPS as in infra/vps/README.md, runs one round and checks /healthz. Then D90 becomes `[ ]`.
- [x] **D97 VPS** — Done 2026-11-03 with the user's go-ahead: unit copied (backup `.bak-d97`), `daemon-reload`, `StartLimitIntervalUSec=0`, `.path` and server active. Original: After D97's commit: with the user's go-ahead, Claude copies `infra/vps/tahtapilot-server-update.service` to the VPS, runs `systemctl daemon-reload` and checks that the `.path` unit is active.

- [~] **2.8–2.10 field** — On a physical Android phone and an iPhone: send a PDF while switching to WhatsApp and back (it must finish by itself), select 5 photos at once, copy a photo in WhatsApp (iPhone) and a link (both) and use "Kopyaladığını gönder"; confirm everything opens on the physical ETAP 23 board without any setting or question. D100: one of the sent files is a video, and it plays with sound.
- [~] **1.31 lab token** — Done 2026-11-02 with the user's go-ahead: token created (44 characters, only in %USERPROFILE%\.tahtapilot\lab-token.txt), TP_LAB_TOKEN appended to the VPS server.env (backup server.env.bak-lab), server restarted, `/v1/lab/boards` answers 200 with the token and 401 without. Remaining: after 1.32 ships, Claude runs tp-lab smoke/handle/content on the classroom board. Original: after the first release containing 1.31: Claude creates the lab token (stored only in %USERPROFILE%\.tahtapilot\lab-token.txt) and, with the user's go-ahead for that action, writes TP_LAB_TOKEN into the VPS server environment and restarts the server. After 1.33 ships, Claude runs tp-lab smoke/handle/content on the classroom board and writes the result here.

- [~] **2.6 field** — Claude reviews the shared-file confirmation sheet and optional install card at 390 px. On a physical Android Chrome phone add TahtaPilot to the home screen, open a PDF in WhatsApp or Drive, choose Share → TahtaPilot → Gönder and confirm that the PDF opens on the physical Pardus ETAP 23 board. Neither Android sharing nor actual board opening was field-tested by the agent.

- [~] **2.7 field browser check** — Claude visually checks the phone LinkSheet at 390 px and the board's three-second opening/five-second failure notice. On a physical Pardus ETAP 23 paired with a mobile-data phone, send and confirm an HTTPS web address; verify the board's default browser opens it, or shows its own school-network block page. Not tested on a physical board.

- [~] **2.5 phone Send field and visual checks** — Claude checks the Send, progress, converting, opened, content controls and Bag views at 320/390 px. On physical Android Chrome and iPhone Safari, confirm "Dosya gönder" can select a gallery photo and a PDF from downloads; on the real ETAP 23 verify sent PDF, Office, photo, video/audio and the Bag reopen flow. Browser compilation/tests are not physical field acceptance. The web-address entry form and board browser belong to 2.7.

- [~] **D70 first real ETAP 23 package-by-package system update** — On the first board installation after D70, Claude/user verifies the separate systemd service and timer, the ninth `system` self-test result and `remaining` count, pausing between packages when phone control starts, and independent TahtaPilot release updates. No real board commands were executed by the agent.

- [~] **D57 first physical ETAP 23 system upgrade** — On the first board round after the D57 release, Claude reads the ninth `system` self-test check, confirms idle-only package upgrades, and verifies no automatic reboot. No physical board command was executed by the agent.

- [~] **D58 real ETAP release update** — Claude/user: on a physical ETAP 23, verify a signed TahtaPilot release installs during active phone control while separate dependency upgrades wait; no field installation was performed by the agent.

- [~] **D69 MOV video field after 2.5** — Claude/user: send a real iPhone `.mov` video and confirm it plays as video on the physical Pardus ETAP 23 board after the 2.5 phone send flow; automated vault and media tests are not field acceptance.

- [x] **D62 live release and public history** — Checked by Claude (audit 2026-10-31-22): release notes come from `Sürüm notu:` lines and the page table fills itself (0.091–0.100). Found: 0.100 was published from a tooling-only commit and note-less rows repeat → D64.
- [~] **D64 live release** — Claude checks the next release after D64: no release for CI/tooling-only commits, the page table shows only releases with a note, LATEST date in TRT.

- [x] **D44 Linux process-group runtime** — Verified by Claude (audit 2026-10-31-20): CI run 41168021561 on ubuntu-24.04 ran `go test -race ./...`, `internal/board` passed, so the Linux-only child-process test ran green. Original note: Claude verifies on Linux/Pardus that the fake soffice shell's background `sleep 300` child no longer exists after the one-second conversion timeout; the regression test is skipped on the Windows development host.

- [~] **D55 stage media probe field** — On the actual ETAP 23 board, Claude checks the remote self-test report's eighth `stage` result (PDF page count, video and audio readiness), verifies the scene remains unchanged and confirms the temporary vault files were removed.

- [ ] **Monday field test (2 Nov 2026)** — Goal (user, 2026-10-31): install once, leave the board on, then update and test it from home. Also check on the board: no automatic shutdown or sleep, and the teacher session logs in by itself after a restart (the stage runs only in a logged-in session). Before it, the agent finishes the queue head D46, D51, D52, D53, D54, D56, D39, D41, D43, D47, D42 (all needed for a clean pairing test); during the test nobody commits code (every code commit is a release); Claude checks that the latest release contains them and that the server has updated itself. On the board: install the latest package (no other step). The self-test reports by itself (version, server, clock, shell, Office, media, vault). Then the user: scan the QR, approve on the board, control attention and timer from the phone for a lesson, lock and unlock the phone once, restart the board once (the phone must reconnect without a QR), look at the timer and attention screen from the back of the room (4 m). Afterwards Claude reads the report and the server journal `field` lines (ack p95, breaks, time to control) and writes the result here. Covers 1.7b, 1.10b, 1.12 (4 m), 1.19 and the measurable parts of Kapı 1 (1, 2, 5); content sending (Kapı 2) waits for 2.5.

- [~] **D47 approval timeout visual and field** — Claude verifies that an unanswered pairing card closes after five minutes and restores the board scene, including after a restart; confirm on the real ETAP 23 board in the existing Monday pairing test.

- [~] **D43 approved phone reload visual and field** — Claude verifies that a phone reloaded on the ready screen remains paired without scanning another QR code; confirm with a real phone during Monday field testing.

- [~] **D41 pairing QR closure visual and field** — Claude checks that after a successful board pairing decision, the manual QR view does not return; verify on the real ETAP 23 board in the existing Monday pairing test.

- [~] **D39 QR reopen visual and field** — Claude checks that closing and reopening the QR view displays no previous invite before a new invite arrives; confirm on the actual ETAP 23 board in the existing Monday pairing test.

- [~] **2.4 content stage visual and field** — Claude reviews PDF/image/video/audio screenshots in the Pardus ETAP 23 Docker environment and the 2.4v design pass; a real classroom ETAP 23 board still needs physical field verification.

- [~] **2.3 Docker Office conversion** — Claude runs the board material and conversion tests with the real LibreOffice `soffice` in the ETAP 23 Docker environment; this is not acceptance on a physical classroom board.

- [~] **1.12 stage visual and ETAP field** — Claude reviews the 48×160 handle and 320×500 tool menu, connected badge, both confirmation rows, errors and scene animations; on the actual Pardus ETAP 23 classroom board, verify legibility from 4 m with the 1.13 package. Container tests are not field acceptance.

- [~] **1.11 phone visual** — Claude reviews Live (idle/attention/timer running, paused and done), Tools, offline and board-waiting at 320 and 390 px; confirm no horizontal overflow (document.documentElement.scrollWidth === innerWidth). Final 1.11v appearance is Claude-owned.

- [~] **1.19 ETAP field** — After a release is installed on the actual classroom Pardus ETAP 23 board, Claude checks that its commit has a `tahta/<name>` GitHub status. The server-only `TP_GITHUB_STATUS_TOKEN` must be configured before GitHub status publishing can work; the agent does not change server settings or handle the credential.

- [~] **1.7b ETAP field** — Once the board QR (1.7c) and approval card (1.8e) are ready, verify on a real Pardus ETAP 23 board that an initial welcome has paired=false, an approved phone causes paired=true, and the owner survives a board restart.

- [x] **1.8d visual** — 2026-10-30, Claude: screens A–D and the error state checked in Chrome at 320 and 390 px with a mocked pairing API: logo, illustrations, Turkish copy, buttons, spinner and credit as specified. Minor: at 320×760 the error screen scrolls to reach the credit (no card). Real-phone behaviour stays under `1.10b phone field`. Earlier note: Review pairing screens A–D and the error state at 320 px and 390 px on a real phone; confirm logo, illustration, approval spinner, buttons and developer credit. Claude or the user performs this review.

- [~] **1.10b phone field** — After pairing screens (1.8d), verify on a real phone that an approved device reconnects automatically after sleep, app backgrounding and browser restart; Claude or the user performs this test.

- [x] **D32 VPS** — 2026-10-30, Claude: the server updated itself to releases containing D32 (now `0.006`); mirror answers manifest 200. Earlier note: After the D32 server change is deployed by the user or Claude, verify that manifests stay available during package downloads and that a disconnected board's package remains cached; the agent cannot deploy to VPS.

- [x] **1.18b page** — 2026-10-30, Claude: first sync `c47940b` "Sayfa güncellendi / Kaynak: aea5955", README shows `Son sürüm: 0.001 (Arya) · 30 Ekim 2026`; later releases sync by themselves. Earlier note: After TP_RELEASES_TOKEN is configured, Claude verifies the first public README/LICENSE/assets publication on bingoweb/tahtapilot-releases and that a changed page creates exactly one source-referenced commit.

- [x] **1.16 sunucu dağıtımı** — 2026-10-30, Claude: 1.20 düzeniyle güncel sunucu (`0.000`) kuruldu, ölçüm ucu canlıda. Önceki not: `GET /v1/probe/blob/{name}` güncellemesini Claude ya da kullanıcı mevcut TahtaPilot sunucusuna dağıtır; ajan VPS/Cloudflare ayarlarına dokunmaz.
- [~] **1.16 saha** — Claude `v0.0.3-saha` paketini yayımladıktan sonra yeniden üretilen saha uygulaması gerçek Pardus ETAP tahtada çalıştırılır; tek rapor Claude'a verilir.

- [x] **0.2 altyapı** — 2026-10-26, kullanıcının tek seferlik §6.18 istisnasıyla ajan tarafından yayımlandı: `https://tahtapilot.taylansoylu.tech` (ayrı `tahtapilot` Named Tunnel) → VPS `127.0.0.1:8080`. Açık anahtar pakete kondu; saha `.deb`'i yeniden üretildi. Ayrıntı Günlük'te.
- [x] **0.3 altyapı** — 2026-10-26, kullanıcının açık talimatıyla ("bunu sen yap") ajan yayımladı: `https://tahtapilot-edge.taylansoylu.workers.dev` → `TP_ORIGIN=https://tahtapilot.taylansoylu.tech`. Ayrıntı Günlük'te.
- [x] **0.8b — 0.4b / 0.6 / 0.7b saha oturumu** — Gerçek ETAP raporları 2026-10-26 ve 2026-10-27 geldi ve `RESULTS.md`'ye işlendi.
- [x] **Kapı 0 onayı** — 2026-10-27 kullanıcı onayladı (`RESULTS.md` → "Karar").
- [x] **Gitea SSH** — 2026-10-27 kullanıcı `origin`'i `ssh://git@127.0.0.1:2222/taylan/TahtaPilot.git` yaptı (`core.sshCommand` Talvora-MCP ile aynı). Doğrulama: kullanıcı oturumunda fetch + `push --dry-run`, Talvora `talvora_git_run` ile `fetch origin` ve `fetch github` başarılı.

- [x] **1.18 GitHub** — 2026-10-30, Claude: both secrets set (`TP_RELEASES_TOKEN`: the user's classic token with `repo`; the user will replace it with a fine-grained one and Claude updates the secret). Earlier note: `TP_RELEASE_SIGNING_KEY` Actions sırrı tanımlandı (açık yarısı `release-key.pub` ile eşleşiyor). **Eksik yalnız `TP_RELEASES_TOKEN`** (yalnız `tahtapilot-releases`, *Contents: write*); kullanıcı oluşturup Claude'a verir. Önceki not: Herkese açık `bingoweb/tahtapilot-releases` **açıldı** (2026-10-29). Kalan, 1.18 kodlanınca Claude'un vereceği adımlarla: (1) `TP_RELEASES_TOKEN` — yalnız `tahtapilot-releases`'e *Contents: write* ince ayarlı jeton, TahtaPilot deposuna Actions sırrı; (2) `TP_RELEASE_SIGNING_KEY` — Claude'un üreteceği özel anahtar, Actions sırrı (yedeğini sakla); (3) `TP_GITHUB_STATUS_TOKEN` — yalnız TahtaPilot'a *Commit statuses: write* jetonu, sunucu ortamına (1.19). ADR 0009–0010.
- [~] **1.18 field** — 2026-10-30, Claude: pipeline verified end to end: `v0.001`…`v0.006` published as Latest with five files each, signature checked against `release-key.pub` for 0.001. Remaining: the classroom board installs them (1.13 field). Earlier note: After Claude or the user configures the GitHub Actions release secrets, verify a code push publishes a latest signed `v0.00x` release and every real classroom board installs it. The agent cannot configure secrets or access a physical ETAP board.
- [x] **1.17b webhook** — 2026-10-30 13:41 UTC: yeni sunucu kuruldu, GitHub ping teslimi `204` (imza doğrulandı; sabahki teslim `404` idi). Önceki not: 2026-10-30, with the user's permission: Claude created the GitHub webhook (Releases event → `/v1/update/hook`) and added `TP_UPDATE_HOOK_SECRET` to `/etc/tahtapilot/server.env` (root:tahtapilot 0640, backup `server.env.bak-hook`, value checked by hash, server not restarted). The value is kept in `C:\Users\tayla\.tahtapilot\update-hook-secret.txt`. It takes effect when the 1.17b server is deployed.
- [~] **1.17b field** — After deployment of the 1.17b server and installation of the 1.13 board package, publish a signed GitHub release and verify that the classroom board starts the update round within 10 seconds (journal). Requires a real ETAP board; Claude or user completes this check.
- [~] **1.17 field** — After the 1.13 package is installed on the classroom board, a newer signed release installs by itself without any question and the shell restarts once with the new version (journal + `/var/lib/tahtapilot-update/state.json`). Claude or user completes this check.
- [~] **1.13 field** — Install the one `.deb` on a real Pardus ETAP board; confirm unattended board enrollment and that the Sahne handle appears. Claude or user must perform this physical check.
- [x] **1.20 VPS** — the server updates itself: `0.000` → `0.001` (14:09 UTC) … `0.006`. Kurulum 2026-10-30, Claude (kullanıcı izniyle): güncel `main` (25b7b1a) `0.000` sürümü olarak derlendi ve `/opt/tahtapilot-server/releases/0.000` + `current` bağlantısıyla kuruldu; yeni `tahtapilot-server.service`, `/etc/tahtapilot-server/release-key.pub`, `TP_WEB_DIR=/opt/tahtapilot-server/current/web`, güncelleyici + timer + path etkin. Sağlık `0.000`, telefon sayfası 200, iki dış adres 200. Yedek: `/root/tp-backup-20261030134125` (eski program, birim, ayar, veritabanı). İlk gerçek sürüm (`0.001`) yayımlanınca sunucu kendini günceller; o zamana kadar güncelleyici her turda `HTTP 404` yazar (beklenen).
- [x] **D31 VPS** — 2026-10-30 16:28 UTC, Claude: `tahtapilot-server-update` rebuilt from `3ea0dcb` and installed (sha256 `e487a06c…`, previous binary kept as `/root/tahtapilot-server-update.pre-d31`); a round completed, server at `0.006`. Earlier note: `tahtapilot-server-update` kendini güncellemez: D31 birleşince Claude aracı yeniden derleyip `/usr/local/bin/`e kurar.
- [ ] **1.20 VPS (eski not)** — Sunucu güncelleme aracının bir kerelik kurulumu (`infra/vps/README.md`); kullanıcı ya da kullanıcı izniyle Claude.
- [ ] **Sınıf tahtası** — 1.13 paketi kurulduktan sonra sınıf tahtası açık ve öğretmen oturumu açık bırakılır; her yeni sürüm bütün tahtalarla aynı anda gelir (test kanalı yok, ADR 0012).

- [x] **D15 server** — 2026-10-30, Claude: `TP_ENROLLMENT_MODE=open`, `TP_MAX_BOARDS=200` yazıldı (yedek `server.env.bak-d15-*`), `0.000` sunucusu bu ayarlarla çalışıyor. Önceki not: After D15 is deployed: set `TP_ENROLLMENT_MODE=open` and `TP_MAX_BOARDS=200` in `/etc/tahtapilot/server.env` (user, or Claude with permission).
- [ ] **Release key** — The release signing key is in `C:\Users\tayla\.tahtapilot\` (`release-signing-key.seed.txt` goes into the GitHub secret `TP_RELEASE_SIGNING_KEY`; keep `release-signing-key.pem` as a backup outside the repository). Its public half is `packaging/debian/release-key.pub`.

## Claude için bulgular

> Ajan kart dışında fark ettiği şeyleri buraya tek satırla yazar (dosya:satır + ne gördü); düzeltmez (AGENTS.md EXECUTION MANDATE kural 2). Claude denetimde işler ve siler.


## Sabit bilgiler (kullanıcıdan)

- Okul: ilkokul; **her öğretmenin kendi tahtası var**, tahtalar paylaşılmaz (ADR 0005).
- Tahtalar: Pardus ETAP 23, **MEB sertifikalı internet**; birçok site engelli, **Cloudflare erişilebilir** (ADR 0006).
- MEB'den / okuldan izin istemek **mümkün değil**.
- Öğretmen telefonları **yalnız mobil veri** kullanır; MEB ağına bağlanmaz (AGENTS.md D9).
- Kullanıcının bir VPS'i var; erişim Cloudflare Named Tunnel ile.
- Ticari değil; yalnız bu okulda kullanılacak.
- **Ürün hedefi (kullanıcı, 2026-10-29):** öğretmen telefonundan tahtaya en kolay yoldan içerik gönderimi; giriş/şifre yok, uygulama kurulumu yok, öğretmenin mobil verisi, MEB ağına bağlanmak yok; çok gelişmiş değil, kusursuz. Okulun logosu ve "Geliştiren: Taylan Soylu" görünür. Ayrıntı: ROADMAP "Ürün hedefi ve yön".
- **GitHub reporting request (user, 2026-11-06):** Every observed GitHub error must be reported to Claude. Proposal P-33 asks how to make reporting durable; the existing accepted glib alert stays tracked in P-9.
- Geliştirme ajanı: ChatGPT (Talvora bağlayıcısı); zaman zaman Codex.
- **Sürekli açık tahta (kullanıcı, 2026-12-14):** sınıf tahtası artık hep açıktır; Claude saha denetimlerini laboratuvardan her an yapar ve hafta içi her sabah dersten önce otomatik bir laboratuvar denetimi çalışır. Aynı gün kapsam genişledi: Faz 3 yeniden açıldı, Faz 4 başladı, ölçüm/sağlık ve yeni özellik kartları gelecek (ROADMAP "Kapsam").
- Tunnel adayı (Talvora, 2026-10-17): `https://tahta.taylansoylu.tech`; canlı yanıt `service=sahin-sevin-tahta`, yeni Go servisinin `product=tahtapilot` kimliği değil. Yalnız aday teşhisi; ürün backend'i olarak atanmadı.
- workers.dev adresi: Talvora kayıtlarında çalışan bir TahtaPilot yedeği doğrulanmadı; 0.3 açık.

## Günlük

### 2026-12-16 — [C] 5.5a (Claude)
- `tp_protocol::agent`: the agent socket's line types and limits, now used by both `tahtapilotd` and the agent (lab kinds are an enum).
- `board/tahtapilot-masaustu`: `link` (hello, NDJSON both ways, unknown service lines skipped), `x11` (EWMH client list, active window, window type and state; activate, minimize, close, show desktop, fullscreen toggle; XTEST keys from the keyboard map; root `GetImage`; a second connection watches property changes), `desk` (listed windows only, at most 30, never titles), `kind` (program kind from `WM_CLASS`, extension and default `.desktop` id; key map per kind), `capture` (box scale, JPEG with falling quality, 48 KiB base64 chunks), `programs` (`gio`, `xdg-mime`, `pactl`, lock), `agent` (do → done, facts only when changed, `open: null` 15 s after its program is gone, frames 0.6 s after actions and once a second while live, lab shot/frame). Linux check of the agent passes locally (`--target x86_64-unknown-linux-gnu`).
- Independent review (fix first) handled: `gio open`/`gio launch`/lock wait for the exit code only, with no stdout pipe the started program could hold for 10 s; `open` is cleared when the agent goes; power intents answer `invalid_state`; no zoom keys in Writer and Calc (Ctrl with keypad signs edits there); a program action passes an unknown overlay (Pardus Kalem) to the newest known program and activates it first; one material table for extension, MIME and kind; shared socket path; `pactl subscribe` backs off to 5 min; `screen.view` sends one frame; tests for the loop (frame after an action, live, live-stop), one frame at a time, line limits, the started-program wait. Open on the board: ONLYOFFICE slideshow key and Kalem's window type, checked in the 5.5b board run.

### 2026-12-16 — [C] 5.4b + 5.4c (Claude)
- `board/tahtapilotd`: `state` (state model 2 owner, every change checked by `State::check`, whole snapshots, `rev` from the clock), `agent` (NDJSON socket of PROTOCOL §13, peer = active local X11 session user, checked per connection with a 2 s cached loginctl answer, one agent at a time, line limits, write timeout), `session` (loginctl port), `service` (intents → agent `do`, ack after its state, 256-id dedupe, `file.open` from the vault, download with `Range` resume and SHA-256, frames to `/v1/board/frame`, pairing reject, invite, forget, lease end), `vault` (7 days, 2 GiB, partial downloads counted and swept after a day), events sender that keeps taking events while the server is away (only the newest state, in the first state's place; at most 256 queued).
- 5.4c: `lab` (§11 commands; `shot`, `probe`, live frames through the agent's `lab`/`lab-shot`/`lab-result`; `press`/`reload` `unsupported`), `selftest` (six checks, one run per release plus requests, `POST /v1/board/report`), `status` (`status.json` every 30 s and on use changes, `update-now` signal), `logring` (last 1000 lines for `logs`). A socket that cannot be made stops the service.
- Opus hakem on 5.4b, FIX: the events channel could fill and stop the service while the server was away; compaction put an ack before its state; peer checks ran one by one in the accept loop; a socket failure was only logged; `.part` files were never swept; download errors were not logged; untested paths. All fixed with tests (events retry with 40 events arriving meanwhile, auto-open, one download per material, agent replacement, newest frame, lab routing, in-use watch, socket peer check on Unix). `assert_matches!` is not stable in Rust 1.100 (checked), `std::assert_matches!` is used. Also repaired: two lines of STATUS and one of ROADMAP that the 5.4a commit had broken.
- Second Opus hakem, FIX: a lab self-test stored a millisecond number as the server's request mark (seconds), so later server requests were ignored (Go has the same bug); a repeated poll number filled the self-test channel; after a restart `inUse` was false mid-lesson, so updates could run; a refused report retried for ever; results over 64 KiB were dropped unanswered; board calls had no limit; DEBUG logs reached the journal. All fixed with tests: server requests through a deduped watch, lab runs apart and never moving the mark, the controller saved to `controller.json` and restored at start, 4xx ends a report (ten tries otherwise), `too_large` answers and `logs` cut like `journal`, one call of each kind at a time, INFO filter, agent loss fails lab jobs at once with `shell_offline`, frame jobs keyed `<id>.<n>` so a late reply cannot fill the next frame, 128-slot lab reply channel for a whole 4 MiB shot. Left as known limits: `rev` starts from the board clock before the first poll, and the agent socket accepts only after enrolment (the agent retries).

### 2026-12-16 — [C] 5.4a (Claude)
- `board/tahtapilotd`: `config` (the Go service's variables and defaults; server URLs https or loopback http, path `/` only), `endpoints` (healthz probe in priority order, skip after three failures, ten-minute re-probe with missed ticks skipped), `enroll` (identity and `server_key.json` byte-compatible with Go, receipt opened once with `O_NOFOLLOW` and checked for 0600), `transport` (signed poll with `model=2` and a nonce, every acted-on answer's signature verified, signed `401 clock_skew` correction, `409 cursor_ahead` reset, Go's cursor file written off the runtime thread, events as a signed empty 204), `daemon` (enrol until ready, poll with backoff). TLS: rustls with aws-lc-rs and post-quantum key exchange on Linux; ring only in Windows dev builds (the MinGW `CC` breaks aws-lc-sys there).
- Envelopes are only logged until 5.4b; the binary is not packaged before 5.7.
- Opus hakem FIX: a clock correction retried at once for ever and was never reported; network errors lost their cause; untested guards (cursor_ahead body, body limits, failure reset, receipt refusals, Go's receipt bytes); a crate-wide dead-code expectation; duplicated backoff. All fixed: one retry at once then backoff, `ClockAdjusted` carries the moved offset, errors keep their source chain, per-item expectations, one `backoff`, a single `exchange` for every signed call, `abs_diff`, reused client, `getrandom::u32`.

### 2026-12-15 — [C] 5.3 (Claude)
- ADR 0020 written from the 5.1 measurements (notifications without images, so the QR opens in the default image viewer; pairing by a 4-digit code typed on the phone; frames as binary WebSocket messages).
- `contracts/fixtures/v2`: 21 valid, 23 invalid envelopes; `scripts/validate-contracts.mjs` checks them with ajv against the v1 envelope whose snapshot is the v2 state, and each intent's args against its v2 type (a model-1 type is unknown). Each invalid fixture was checked to fail for its own reason.
- Rust `tp-protocol::v2`: `parse_intent` (exact keys, null never stands for absent, integers without fraction), `State` with `deny_unknown_fields` and required nullable fields; fixture, round-trip and edge tests. TS `checkIntentV2`/`checkStateV2` hold to the same fixtures.
- Server: migration 0006 (`boards.state_model`, `pairings.code_hash`, `pairings.code_tries`); the poll records the model on every call (no flag = model 1, for a board that falls back to Go). Redeem on a model-2 board draws a uniform code (`crypto/rand.Int`), stores only its pairing-bound SHA-256 and adds `confirm: code` to the reply. `POST /v1/pair/confirm` compares in constant time, counts tries with `UPDATE … RETURNING`, rejects at three, withdraws the board notification on approve and reject; own per-address bucket `pair-confirm`. `POST /v1/board/frame` keeps no copy, hands each frame to a per-connection single writer that keeps only the newest frame, answers a signed 409 `no_viewer` without a lease holder and a signed 429 with Retry-After when the board's token bucket (60 frames, one back every 2 s, refused frames counted) is empty; the replay cache now sizes itself to `max(16384, MaxBoards × (60 + 180 + 64))` so frames cannot crowd out polls. Frame writes time out at 4 s and a state send waits up to 8 s for the writer. The board's `pairing/decide` may only reject a code pairing (its notification's Reddet button); the close intent names the pairing (`{pairingId, outcome}`) and is queued with `context.WithoutCancel`. Tests: `internal/server/model2_test.go` (model flag, approve after a wrong try, reject after three, expiry, bad input, model-1 has no code, rate limit, board may only reject, frame to the lease holder only, frame budget and refused input); `enums_match_the_schema` (Rust) and the TS twin compare the copied lists with the schema.
- Opus hakem round 1 FIX: a `$`-expanding replacement had pasted PROTOCOL.md into itself (rebuilt by hand), pairing visible on the board screen with no way to reject (Reddet button, ADR risk paragraph), frame writes sharing the request context and blocking state sends, frames filling the replay cache, an unnamed close intent, the close enqueue on a cancelled context, enum lists copied without a check, a hand-written action table; all fixed. Store tests now name their columns.
- Opus hakem round 2 FIX: a fixed 120-frame window still let ~116 boards fill the global replay cache and blanked the screen for up to six minutes, refused frames were not counted, the state send gave up before a frame write ended, the Rust enum test compared counts only, and a frame stayed in memory after the socket closed; replaced with a token bucket plus Retry-After, a replay capacity derived from TP_MAX_BOARDS, a 4 s frame write under an 8 s state wait, exhaustive variant lists and a cleared slot. Round 3: ship; minors taken (replay capacity capped at 2^20, the capacity test asserts the requirement); the 5.4 board events request needs a timeout above 32 × 4 s because Publish waits for slow phones.

### 2026-12-15 — [C] 5.2 (Claude)
- M9 CI 49637040400 green (gate, signed release, public page).
- New Cargo workspace `board/` (edition 2024, Rust 1.100, clippy pedantic, unsafe forbidden): `tp-protocol` mirrors `internal/protocol` (Decode, enrolment, ResponseCanonical; args/snapshot/patch values kept raw like `json.RawMessage`); `tp-signing` mirrors `internal/reqsign`, `LongPoll.verifySignature` and `internal/identity` (same file bytes, umask-proof modes, zeroized seeds, `verify_strict`).
- Cross-language proof: Go generated `contracts/fixtures/signing/vectors.json` (4 requests, 3 responses, fixture-only seeds) and `identity.json` with its own `Sign`/`Save`; Go tests (`internal/reqsign/vectors_test.go`, `TestIdentityFixture`) and Rust tests read the same files; a flipped signature fails both. Go's Decode edge cases (types, null, patch null/[null], raw numbers) were checked case by case against Go before being pinned in Rust.
- Gate: cargo fmt/clippy/test (board); CI: rustfmt, board fetch and caches; `contracts/fixtures/*` no longer triggers a release (fixtures never ship).
- Opus hakem: first round FIX (umask-dependent modes, free-text createdAt breaking a Go rollback, parsed instead of raw JSON values, four unpinned behaviours, five minors); all fixed. Second round FIX on one item: the temp identity file was created with the umask default before its chmod (Go creates 0600); now opened 0600 on Unix, and a clock out of range reports `IdentityError::Clock`. cargo fmt, clippy (Windows and Linux target) and test rerun green. Full gate `Hepsi geçti.` (var/5.2-gate.log).

### 2026-12-15 — M9 (Claude)
- Baseline: CI 49630168910 green; modern-tara 0.10.0 with P-42's Go 1.27.5 PATH prefix.
- Red: var/M9-before.json 14 high, 2 low in 39 files; green: var/M9-after.json 2 low, `gate passed`.
- Single-analyzer `go fix` on Windows and Linux, every call exit 0 (cumulative Go files): mapsloop 1, minmax 2, rangeint 3, slicessort 4, stringscut 5, stringscutprefix 6, stringsseq 9; gofmt clean; no file outside the card's folders.
- Whole repository (P-46): var/M9-all.json 34 high, all under `internal/board/`; 0 high elsewhere; 2 low in `internal/e2e` remain.
- Linux vet (CGO_ENABLED=0) passed; full gate `Hepsi geçti.` (var/M9-gate.log). Self-review: behaviour-preserving rewrites only (maps.Copy, min, range int, slices.Sort, strings.Cut/CutPrefix/SplitSeq); no assertion, name or text changed.

### 2026-12-15 — Audit 2026-12-15-02 (Claude)
- Range `audit/2026-12-15-01..bc51302`: D132, M6, M8 and P-46; CI green on every push (D132 49536028999, M6 49541227153, M8 49570865017, P-46 49620552508). Reviewed: D132 matches the card; M6 and M8 are behaviour-preserving rewrites (`errors.AsType`, `ecdsa.ParseUncompressedPublicKey` still rejects off-curve and compressed keys, `wg.Go`, `SplitSeq`, `min`, `rgb()` syntax). No findings.
- D132 visual check done (320/390 px, Turkish glyphs); M6 scenes approved by reading.
- `[C] D132c`: PNG SHA-256 811a237b…6692 matched P-44/P-45, `git rm`; full gate `artifacts/D132c-gate.log`.
- P-46 decided (option 1): M9 open again with an acceptance that reads `var/M9-all.json`.

### 2026-12-15 — P-46 / M9
- Baseline fast gate and M8 CI 49570865017 (10 min 51 sec) passed.
- Whole-repository Go scan: 177 files, 48 high and 2 low, EXIT:1. Of these, 34 high belong to the explicitly dropped M7 scope (`internal/board/`); 14 high and 2 low belong to M9. Evidence: var/M9-all.json.
- M9's whole-repository acceptance contradicts the dropped M7 scope. P-46 requests a decision before any source change. No product or test files modified; no waiver.

### 2026-12-15 — M8
- Baseline fast gate and M6 CI 49541227153 (10 min 4 sec) passed; modern-tara 0.10.0. Initial all-lines scan returned exit 2 (installed Go 1.27.4; pin 1.27.5); P-42's approved PATH prefix restored the scan without a waiver.
- Red: 18 high-confidence findings in 62 files; green: 0 findings, exit 0 (var/M8-before.json and var/M8-after.json). All ten single-analyzer Windows/Linux calls exited 0.
- Modernised (files per analyzer): errorsastype 3, minmax 1, rangeint 6, stringsseq 3, waitgroupgo 2; no out-of-scope Go changes. Also removed the unused handler, compiled the pairing regexp once, and used ecdsa.ParseUncompressedPublicKey (Context7 confirmed equivalent NIST key validation).
- Server and store tests passed, gofmt clean, Linux vet passed. Full gate: 9/9, `Hepsi geçti.` (EXIT:0); Go race, vulnerability scan, contracts, TypeScript, Vitest and Clippy passed. No waivers.
- Self-review: only 16 server Go files changed; no UI, Turkish copy, signature length, signature verification, limits or test assertions changed. No new dependencies or release note.

### 2026-12-15 — M6
- Baseline fast gate and D132 CI 49536028999 (10 min 54 sec) passed; modern-tara 0.10.0 meets the prerequisite.
- All-lines red: 25 modern high and 27 modern low findings; green: zero high, same 27 low, exit 0. Three intermediate literal-pattern suggestions also resolved; evidence in var/M6-before.json and var/M6-after.json.
- Changed nine source files only: template literals, Number.parseInt, import.meta.dirname, startsWith, replaceAll and nine equivalent CSS colour notations; no changes to vendor prefixes, falsy semantics, design tokens, dimensions, animations or the gallery template.
- Workspace 407/407 tests across 51 files, typecheck, phone production build and packaging server-key tests passed. The PDF fixture emitted a non-failing standardFontDataUrl warning.
- Full gate: 9/9, `Hepsi geçti.` (EXIT:0); no waivers. Low findings left per M4: 15 logical CSS properties, 7 array sort, 2 spread, 1 structured clone, 1 array find, 1 includes.
- Self-review: unchanged UI and validation semantics; no asset, dependency or release-note changes. Scene visual comparison remains pending Claude.

### 2026-12-15 — D132
- Baseline fast gate and CI 49515057760 (5 min 34 sec) passed; preceding P-45 CI 49502420798 (5 min 12 sec) passed.
- Red: 2 WebP tests failed, 16 passed; green: 18/18 passed, including the resolved WebP URL and rejection of paths. Reused the approved P-43 binaries; pinned-source and generation command documented.
- Phone build: one 60,164-byte Playpen Sans subset, no Latin/Latin-ext Playpen files, 36,352-byte WebP. Only the phone Playpen dependency removed from the lockfile; board fonts and Atkinson unchanged.
- Local production build, isolated headless Chrome at 390 px: WebP school-mark DOM and one WebP logo request, zero PNG logo requests. Original PNG SHA-256 unchanged; unused built PNG permitted until D132c.
- First full gate hit a transient Vitest ENOTEMPTY startup error removing node_modules/.vitest-cache; identical retry passed. Modern-tara zero findings, full gate 9/9, `Hepsi geçti.` (EXIT:0).
- Self-review: card's font family, CSS weight range and visual assets preserved; only selected logo URL changes, no UI copy added; build, test and local browser evidence green. Physical phone and 320/390 px glyph/visual review remain Claude's check.

### 2026-12-15 — P-45 decided (Claude)
- P-44 prescribed `talvora_git_run rm` without `explicitAdmin`; Talvora's source-edit policy refuses it and AGENTS.md reserves `explicitAdmin` for the sync pull. Claude's card error, not the agent's.
- D132 no longer deletes the PNG; Claude removes it in `[C] D132c`. D132 moved before M6 so the untracked outputs are committed before M6 needs a clean tree.
- New Claude pre-check before any card (AUDIT.md §1b): every step mapped to a permitted tool row, no binary deletion or `explicitAdmin` in agent cards.

### 2026-12-15 — P-45 / D132
- Baseline fast gate and CI 49500064618 (4 min 53 sec) passed; preceding P-44 CI 49497333746 (5 min 31 sec) passed.
- Red: two WebP tests failed (16 passed); green: all 18 theme tests passed after implementation. Existing approved outputs are 60,164 and 36,352 bytes; original PNG SHA-256 verified.
- Exact P-44 git rm rejected twice with SOURCE_EDIT_POLICY_VIOLATION. Source-edit guide confirmed the route is blocked; no admin bypass attempted.
- Reverted tracked application changes and new text files; pnpm lockfile-only regeneration restored the original lockfile after the reverse patch's YAML validation failure. Two generated binaries remain untracked, original PNG unchanged.
- P-45 asks for Claude-owned asset replacement or a verified permitted binary editor; no product commit or visual/build acceptance.
- Proposal-only verification: modern-tara zero findings, all nine full-gate steps passed; `Hepsi geçti.` (EXIT:0).

### 2026-12-15 — P-44 decided, M6/M8 dependencies (Claude)
- P-44: option 1. The tracked PNG is deleted with `talvora_git_run rm` after a SHA-256 check (exact call in D132); the agent's reproduction of P-43's sizes (60,164 and 36,352 bytes) confirms the revised commands. D132 open again.
- M6 depended on M5 and M8 on M7; ADR 0019 dropped both. Their only real prerequisites are the modern-tara version; the dropped cards' decisions stay the rules. M6 and M8 open; M9 still follows M8.

### 2026-12-15 — P-44 / D132
- Baseline fast gate and CI 49494676697 (5 min 14 sec) passed; P-43 explicitly permitted the two untracked outputs.
- Red: WebP parsing and theme lookup tests failed (2 failed, 16 passed).
- Revised commands exactly reproduced 60,164-byte WOFF2 and 36,352-byte WebP; both meet the prescribed limits.
- Required tracked PNG deletion rejected in both patch formats (SOURCE_EDIT_UNSUPPORTED_ENCODING and PATCH_PARSE_ERROR). P-44 records the exact errors and asks for a permitted binary removal mechanism.
- All tracked trial changes reverted, original PNG unchanged, temporary TTF deleted; two untracked generated outputs retained per P-43. No D132 implementation or release note committed.
- Proposal-only verification: modern-tara zero findings, all nine full-gate steps passed; `Hepsi geçti.` (EXIT:0).

### 2026-12-15 — Audit 2026-12-15-01 (Claude)
- Range audit/2026-12-14-04..8fb5b27: 5.1, D123, D127, D128, D130 and P-43 within their cards; one commit each, `Card:` trailers right. GitHub and Gitea both at 8fb5b27. CI green for every push (49477358350 D130, 49490337904 P-43); no open Dependabot alert; modern scan clean in CI.
- Claude field checks: `tp-lab probe` on the classroom board (0.245) answered in 7.7 s with every key; facts written into ROADMAP Faz 5. Live CSP/headers, D123 device API and the phone page at 320/390 px checked; only finding is Cloudflare's injected analytics beacon (user queue).
- P-43 decided: measured `--layout-features-=calt` subset 60,164 bytes and WebP q85 36,352 bytes; D132 rewritten and open. The two untracked D132 outputs stay on the host; the revised commands overwrite them.
- `node-domexception@1.0.0` deprecation finding closed: dev-only, pulled by `cloudflare@5.2.0` (wrangler, `infra/edge-forwarder`) through `formdata-node`; never on the board or phone; it leaves when wrangler drops it.
- Minor (no card, Faz 5 replaces it): probe's LibreOffice `version` is null on Debian (`versionrc` has no `ProductVersion`).

### 2026-12-15 — P-43 / D132
- Baseline fast gate and D130 CI 49477358350 (12 min 1 sec) passed.
- Red: WebP parsing and theme lookup tests failed (2 failed, 16 passed), as expected.
- Exact fontTools 4.69.1 subset: 202,700 bytes; exact sharp-cli 5.3.0 quality-90 WebP: 42,024 bytes; both exceed the specified limits.
- Reverted all tracked trial changes and removed the new README and temporary TTF; binary patch deletion was rejected twice (SOURCE_EDIT_UNSUPPORTED_ENCODING). Two generated files remain untracked, not staged. P-43 records the measurements and cleanup blocker.
- D132 acceptance not met; no product implementation or release note committed.
- Proposal-only verification: modern-tara zero findings, all nine full-gate steps passed; `Hepsi geçti.` (EXIT:0).

### 2026-12-15 — D130
- Baseline fast gate and D128 CI 49470769692 (11 min 40 sec) passed; working tree was clean.
- Red: `go tool govulncheck ./...` returned `go: no such tool "govulncheck"` (exit 2).
- Pinned the exact tool with `go get -tool`, ran `go mod tidy`, and verified the module graph: x/sys 0.51.0 and other changes are the tool's requirements; direct application dependencies unchanged.
- Added the literal full-gate step immediately after `go vet`; existing CI invokes the same gate. No exclusions or CI workflow changes.
- Modern scan: zero findings; Go 1.27.5 full gate: `✓ govulncheck` (27.1 s), Go race, TypeScript, Vitest, Clippy, all nine steps passed; `Hepsi geçti.` (EXIT:0).
- Self-review: no product UI, usability or Turkish strings changed; security gate passes without waivers. No Context7 lookup per card.

### 2026-12-15 — D128
- Baseline fast gate and D127 CI 49464808513 (11 min 27 sec) passed; cached Go 1.27.5 first in PATH per P-42.
- Updated only the nine specified dependency names across five manifests, with existing ranges/pins preserved; root pnpm 12.29.0 install resolved the requested versions.
- pnpm automatically added a minimumReleaseAgeExclude entry for vite@8.4.3; removed that unapproved workspace change, and frozen install passed supply-chain policies with no exception retained.
- Lockfile contains vite@8.4.3 and vitest@5.1.2, no vite@8.3.4; protected direct package versions unchanged. Phone build passed with 140 modules transformed.
- Modern scan zero findings; full gate including Go race, TypeScript, Vitest and Clippy passed: `Hepsi geçti.` (EXIT:0). Existing deprecation warning recorded for audit.
- [~] Phone demo and board shot remain with Claude; no Context7 lookup per card.

### 2026-12-15 — D127
- Baseline fast gate and D123 CI 49396531677 (11 min 33 sec) passed; cached Go 1.27.5 first in PATH per P-42.
- RED: eight route cases failed for missing headers, and the panic test failed to compile before the middleware existed. GREEN: all eight route cases and the panic recovery test passed.
- Exact fixed CSP and Permissions-Policy values; existing cache headers preserved; no HSTS or request-derived policy. Middleware preserves the original ResponseWriter.
- Modern-tara zero findings; full gate including Go race, contracts, TypeScript, Vitest and Clippy passed: `Hepsi geçti.` (EXIT:0).
- [~] Live phone/lab console verification remains with Claude; no Context7 lookup per card.

### 2026-12-15 — D123
- Baseline fast gate and CI 49390556962 (11 min 37 sec) passed; cached Go 1.27.5 first in PATH per P-42.
- RED: three server tests failed on missing endpoints; API test and panel suite failed before implementation. GREEN: three device tests and three existing forget tests passed; two Vitest files, 8/8 tests passed.
- Single-device revocation keeps the other phone's lease and badge, pending pairings and invites; active revoked phone socket closes with 4401 and authentication is rejected on reconnect.
- Server race and Linux vet passed. Four high-confidence prefer-template findings corrected; final modern scan zero findings, full gate `Hepsi geçti.` (EXIT:0).
- Self-review: specified Turkish strings exact, paired date uses tr-TR, revoked rows use existing lab muted color; existing lab row styling reused. Token authorization, no public keys, explicit confirmation and scoped revocation checked.
- [~] Live browser and server verification remains with Claude; no Context7 lookup per card.

### 2026-12-14 — 5.1 (P-41, P-42 decided)
- Baseline fast gate and CI 49386641192 (10 min 45 sec) passed. Cached Go 1.27.5 first in PATH per P-42.
- RED: server rejected probe, daemon sent no IPC frame, CLI rejected probe; Rust helper tests failed to compile before implementation. GREEN: all three focused Go tests and Windows cargo test (19/19) passed; explicit Clippy passed.
- Full gate: Go scan OK, Rust scan OK, gofmt, vet, race, contracts, TypeScript, Vitest and Clippy passed; `Hepsi geçti.` (EXIT:0). Modern-tara warning only: probe.rs:208, low-confidence rust-strip-unwrap-or-trim; unchanged per MODERN CODE.
- Self-review: no visual or Turkish UI changes; probe uses fixed read-only arguments, bounded output and deadlines, no client titles or document contents; token-protected lab path unchanged.
- [~] Unix-only Rust runtime tests and live classroom measurement not executed locally. Classroom acceptance is assigned to Claude; no Context7 lookup per card.

### 2026-12-14 — Audit 2026-12-14-04 (Claude, "radikal denetim")
- Range audit/2026-12-14-03..1fe867d: D124 accepted (Go 1.27.5 linux-amd64 SHA-256 and the `node:26.15.0-bookworm-slim` digest match go.dev and Docker Hub; lock diff only the P-40 package; no old version left). P-42 was a correct stop. CI 49375460339 and 49382585261 green; release 0.235 note fine (§6.20).
- Whole-code pass: Go race tests all green; `pnpm audit --prod` and OSV (Go stdlib 1.27.5, coder/websocket 1.8.15, modernc sqlite 1.60.1) report no known vulnerability; Dependabot has no open alert.
- D138 (Claude): offline `lease.end` left the board with the old badge, in-use flag and a dark/frozen screen (contradicted D115 "never left dark without a phone"); now queues `system.controller {name:null}`. PROTOCOL.md §7 updated.
- D139 (Claude): lab token limiter lost counts under parallel failures and never dropped old client windows; fixed with one critical section, pruning and a 4096-client cap.
- P-42 decided (option 2, cached Go 1.27.5 first in PATH; checked on the host). 5.1 open again.

### 2026-12-14 — D124 (P-40 decided)
- Baseline fast gate passed; D125 CI 49361811511 passed in 9 min 57 sec, audit commit d99e282 CI 49371140772 passed in 10 min 33 sec.
- RED: repository Go 1.27.4 and pnpm 12.21.0; Node 26.15.0 and Rust 1.100.1 already installed. GREEN: all four prescribed versions confirmed in the repository.
- Exact security pins, Docker image digest and Go archive SHA-256 check applied. pnpm self-update, install and frozen install passed; diff contains only package manager version/integrity updates and the P-40-approved loong64 package, snapshot and optional dependency. Official npm metadata confirms 16 platforms.
- Initial go mod tidy timed out while downloading Go; the long-command retry exited 0. No go.sum or additional go.mod change. No old version references in repository source (ignored node_modules metadata excluded).
- Modern-tara 0.10.0: zero findings; full gate (Go race, contracts, TypeScript, Vitest, Clippy) ended `Hepsi geçti.` (EXIT:0).

### 2026-12-14 — Audit 2026-12-14-03 (Claude)
- Range audit/2026-12-14-02..9525eb7: D125 accepted (lock order, connection-holding test, synctest and wg.Go match the card); hakem found that the writer took the signal context, so its last flush ran before `Shutdown` drained the handlers (a gap in the card's own design): fixed by Claude in D137; CI green on every push; modern-tara 0 findings.
- P-40 decided: the new optional `@pnpm/exe.linux-loong64` package is allowed (npm registry: 12.21.0 has 15 platforms, 12.29.0 has 16). D124 is open again.
- P-41 decided: Claude narrowed `scripts/guards.mjs` so `probe.rs` may name `xdg-open` but never run it; AGENTS.md §6.5 records the exception and its Faz 5 end (full gate `Hepsi geçti.`). 5.1 is open again.
- Documents compacted (audit-detail §3b): 122 finished queue lines, 288 old Log entries, 98 finished ROADMAP cards and 11 decided proposals removed; `git show 9525eb7:docs/STATUS.md` (and the same for ROADMAP and PROPOSALS) shows the earlier text.
- D137 (Claude): the field writer stops only after `Shutdown`; `flushField` ignores the caller's cancellation (5 s timeout of its own), so an abandoned lab request no longer drops the taken buffer; the failure warning carries `n` and `err`; `scripts/audit.mjs` mirrors the P-41 exception. Red first: `TestFieldFlushSurvivesCancelledCaller`; the writer test now also checks that nothing is written before the first tick.

### 2026-12-14 — D125
- Baseline fast gate passed; P-41 CI run 49356757751 passed in 5 min 21 sec.
- RED: field tests failed to compile because flushField and RunFieldWriter were absent. GREEN: all targeted field tests passed, including closed database, 4100 records retaining the newest 4096, 1000 records within 100 ms with the only database connection held, lab read flush, and synctest tick and cancellation.
- Buffered writes use a single transaction and prepared statement outside the buffer lock; hourly pruning and rate-limited failures remain. The server waits for the writer before closing the database. No table, summary, measurement kind or caller changed.
- `go test -race ./internal/server/...` passed (server and store); modern-tara 0.10.0 found zero findings; full gate ended `Hepsi geçti.` (EXIT:0).

### 2026-12-14 — P-41 (5.1)
- Baseline fast gate passed; P-40 CI run 49350372046 passed in 5 min 3 sec.
- RED: server validation, board routing, CLI probe tests failed; Rust helper functions were absent. GREEN: the three Go tests and 19 Windows Rust tests passed; modern-tara passed with one low-confidence finding (`rust-strip-unwrap-or-trim`).
- Full gate EXIT:1: the required read-only xdg-open tool-name list violates scripts/guards.mjs:67-68 (§6.5); all other gate steps passed. See P-41 for the exact error and options.
- All source/test changes reverted; no guard bypass, Linux probe verification or classroom-board measurement. Only a proposal is delivered.

### 2026-12-14 — P-40 (D124)
- RED: Go 1.27.4 and pnpm 12.21.0; Node 26.15.0 and Rust 1.100.1 already installed. The baseline fast gate passed; baseline CI run 49343183045 initially timed out at 10 minutes with Public release page still running, then passed in 25 min 38 sec.
- The prescribed pnpm install succeeded, but added the new optional Linux LoongArch package and snapshot (75 insertions, 65 deletions); the published pnpm 12.29.0 metadata confirms it. D124 decision 6 requires a proposal for lock changes beyond those specified.
- All tracked D124 changes reverted; restored frozen install passed on 12.21.0. The multi-document lockfile editor validation issue and exact rollback verification are recorded in P-40. No product or release change is delivered.

### 2026-12-14 — Direction change: Pardus integration, Rust board (Claude)
- User decisions (recorded in ADR 0019 and the decisions file): files open in Pardus's default programs and the phone manages them, the desktop and the system ("Tam uzaktan yönetim", "Pardus'un varsayılanı"); every TahtaPilot board screen is removed; pairing moves to a Pardus notification with a 4-digit code; the classroom tools are dropped; the board side becomes entirely Rust; the phone shows the board's real screen.
- Queue: D126, D117–D122, F3v, D121v, D131, D133–D135, N1v, M5, M7, 2.4w, H1.1 and 1.12w dropped (`[–]`); D129, M4 and 4.4 held for rewriting. D124 stays first; new card 5.1 (desktop probe) follows it; `[C] 5.2` (Rust workspace) closes the cards that stay. Faz 5 plan in ROADMAP.

### 2026-12-14 — [C] D115v (Claude)
- RED: `bagWhen` did not exist; the tools test found no `k-screen-btn` row and no `aria-pressed`. GREEN: `bagWhen(sentAt, now)` in `send/bag.ts` gives "Bugün 08:30", "Dün 23:59" or "8 Ara 14:00" by the phone's calendar day; Karart/Dondur are one two-column row of sheet buttons with the `karart`/`dondur` icons, the pressed one inked; the live preview carries a yellow note with the state and a dark veil while blank; bag title and empty text follow D116's seven days; manifest and `theme-color` are paper `#FBF8EF`.
- Phone demo checked at 390 and 320 px: no horizontal overflow; at 320 px "Ekranı aç" first broke onto two lines and the long date onto three, fixed with one-line button labels (`clamp(16px, 4.6vw, 18px)`), the short month and a wrapping meta line. Tokens only, no new colour.
- First gate run stopped on modern-tara `prefer-template` in the new preview class name (my line); rewritten as a template literal, second run `Hepsi geçti.` (EXIT:0).
- Self-review (four lenses): strings flawless Turkish; buttons keep 64 px targets; reduced motion stops the note's entrance; no logic change beyond the day label.

### 2026-12-14 — [C] D136 (Claude)
- RED: the server test without a `/rev` patch read doc rev 90 against header 91 (the board engine raises rev after diffing, so its patches never carry `/rev`); the new sahne test found 12 shell targets against 13 on the server; `helloFrame` had no screen. GREEN: the server writes the envelope's rev into the document after each patch; `LAB_TARGETS` gained `handle.screen-show`; `helloFrame(screen)` sends device pixels and scale (`1920x1080@1`), nothing when the values are unusable; the daemon already stored `screen`.
- The new `lab.test.ts` case reads `labTargets` in `lab_api.go` and `targets` in `LabApp.tsx` and requires all three lists to be equal, so rule J can no longer miss a list. Full gate `Hepsi geçti.` (EXIT:0).
- Self-review (four lenses): no behaviour change for phones; the lab document is the only reader of the rev; the screen string is built from numbers only.

### 2026-12-14 — Audit 2026-12-14-02 (deep audit, Claude)
- Scope: every subsystem read line by line (server, board daemon, protocol, core, scenes, theme, Sahne, Kumanda and the lab page, tp-lab, packaging, CI); libraries measured against their registries; phone demo at 320/390 px; the classroom board through the lab. Health check 11 OK, 13 WARN, 0 FAIL; CI green.
- Findings answered: Dependabot #14 and #15 are closed (no open alerts). Manual CI 49280043524 was fixed by 49e85fb. D107's release on a lockfile change is accepted: a lock change can change the shipped bundles, so `pnpm-lock.yaml` stays in the release scope. The node-domexception warning comes from wrangler's dev chain and is accepted. pnpm 12.29.0 is D124. Baseline CI 49271860839 and 49273413261 were fixed by D106.
- Board 0.230: D109, D110, D112 and D114 verified; D115 partly (freeze works; blank keeps the taskbar, nothing reopens the screen, `handle.screen-show` answers `bad_target` because rule J missed the shell's `LAB_TARGETS`, and the lab document's `rev` stays stale) → D126, [C] D136, rule J amended.
- New cards: D124 security pins (Go 1.27.5 and Node 26.15.0 are security releases), D125 field writes off the lock, D126 blank/freeze, D127 security headers, D128–D131 library updates and govulncheck, D132 lighter phone page, D133–D135 page jump, pan and the board's recent list (user request), [C] D136, [C] D115v, [C] N1v. M8 gains three Go fixes (unused `notImplemented`, precompiled pairing regex, `ecdsa.ParseUncompressedPublicKey`). D117 also adds `handle.classlist` to the shell's lab list.

### 2026-12-14 — D116
- D115 GitHub CI 49316950588 concluded green (29 min 2 s); the Linux dependency preparation was slow but no job failed. D116 baseline fast gate and CI passed.
- RED: the new storage module was absent; expired restored file tests failed because the original reopen flow attempted an upload and did not remove the entry. GREEN: all 16 focused tests passed, including metadata round trip, cap, age pruning, board isolation, malformed/blocked storage, restored open and expiry feedback.
- Only the specified metadata is serialized to tp.recent.v1; newest ten entries are retained and seven-day pruning runs on read/write. The existing chronological bag order is preserved after loading. Real board names come from the link; the DEV-only demo uses the existing demo label because DemoLink has no boardName method.
- Both RecentStrip and BagPanel remove expired entries via App from the bag and storage, retaining the feedback even when the final item disappears. Reopen still tries content.open first; upload fallback requires a non-null blob. SendingSheet only uses the media type and needed no change.
- MDN localStorage and React useEffect documentation verified; no new dependencies. Controller typecheck and all 134 tests in 21 files passed. Modern-tara 0.10.0 scanned ten TS/TSX files with zero findings; all eight full-gate checks passed, `Hepsi geçti.` (EXIT:0).
- Self-review: no physical phone or live browser visual check; Claude's 320/390 px reload/reopen verification remains queued.

### 2026-12-14 — D115
- D114 GitHub CI 49309950450 concluded green (10 min 2 s), including Linux gate and signed release. D115 baseline fast gate and CI passed.
- RED: new screen, restore, parser, content model, overlay, handle and phone tests failed before implementation. The initial direct root Vitest command also discovered copies in the ignored var/d20-audit-fixture tree; the focused green run excludes only var/** and passed all 53 tests in eight intended files. The full gate uses the unmodified repository-wide package commands.
- Screen overlay is optional for backwards compatibility; initialState and restore fill null. The reducer copies the first frozen scene, sets content playing false, validates empty args and clears the overlay on lease.end or system.controller with name:null. Snapshot validators reuse their respective strict scene checks for both live and frozen scenes.
- Stage uses displayedScene for rendering and vault lookup, no-op frozen content dispatch, live timer and a plain fixed black layer; phone preview uses live state. Existing QR and approval view precedence is unchanged. Handle show item and both lab lists added; phone strings copied exactly. No new dependency.
- Necessary supporting change under EXECUTION MANDATE 1: packages/core/src/engine.test.ts timer-only diff fixture now spreads prev.overlays so it does not accidentally delete screen. First full gate failed on the unintended /overlays/screen patch; the original assertion remains unchanged. After correction, contracts, TypeScript, Go race, all package Vitest and Clippy passed; modern-tara 0.10.0 scanned 23 TS/TSX and one Go file with zero findings. Full gate `Hepsi geçti.` (EXIT:0).
- Self-review: no physical board, phone or Tauri visual check; F3v styles the plain markup and Claude verifies the real classroom behavior.

### 2026-12-14 — D114
- D113 GitHub CI 49306820407 concluded green (4 min 56 s); D114 baseline fast gate and CI passed.
- RED: Linux-target vet reported undefined boardHealth in the new fake proc test. GREEN: Linux-target vet and Windows TestLabInfoFields with race detection passed. The Linux-only fixture test checks all six values, same-user shell and WebKit aggregation, oldest shell start, vault exclusions and omission of missing RSS values; its runtime verification is the Ubuntu CI gate.
- The existing authenticated, greeted IPC peer UID selects shell processes, because the packaged daemon runs as the separate tahtapilot service user while the desktop shell runs as the active X11 session user. No peer admission policy change; unavailable peer UID leaves shell metrics absent. Vault path uses the existing IPC state directory. Linux AT_CLKTCK is read from /proc/self/auxv to convert start ticks without assuming a fixed clock frequency.
- Only the new health object is added on Linux, with integer measurements and no error on unavailable values; other platforms omit it. CLI already prints info data, so no CLI change. No new dependencies or reads outside proc and the vault for the metrics.
- Modern-tara 0.10.0 scanned five Go files with zero findings; all eight full gate checks passed, including Go race, `Hepsi geçti.` (EXIT:0).
- Self-review: local host is Windows; Linux runtime test is not claimed locally. Classroom board and morning-check recording remain Claude's field verification.

### 2026-12-14 — D113
- D112 GitHub CI 49302371070 concluded green (10 min 2 s), including signed release and public release page. D113 baseline fast gate and CI passed.
- RED: the new tests did not compile without the repeat, timing, run-state and fixture functions. GREEN: all tp-lab tests passed, including two unique parseable copies for PDF/JPEG/DOCX/PPTX/MP4, minimum sizes, generated single-page PDF, repeat pass/fail thresholds, continuation, slow until rejection, sent material matching and report rows.
- Scenario contains five 10-attempt blocks with minPass 9, the prescribed size and timeout values, content.close and 2000 ms wait; generated and modified files use the OS temporary directory and are removed after upload. No large fixture committed.
- Repeat summary uses nearest-rank p50/p95 over executed until durations; a failed repeat records the scenario failure but does not stop subsequent blocks. Plain steps retain stop-on-failure behavior. Existing upload already returns the material ID, so main.go needed no edit.
- Official Go archive/zip, crypto/rand, image/jpeg and encoding/binary references checked; no dependency changes. Modern-tara 0.10.0 scanned four Go files with zero findings. All eight full-gate checks passed including Go race, `Hepsi geçti.` (EXIT:0).
- Self-review: only local fixture and scenario tests; no real ETAP board or mobile data connection exercised. Classroom measurements pending Claude.

### 2026-12-14 — D112
- D111 GitHub CI 49292918955 concluded green (9 min 32 s), including signed release and public release page. D112 baseline fast gate and CI passed.
- RED: server tests could not compile without recordField; CLI test failed with "unknown command: field". GREEN: server field tests, store migration tests and CLI summary/raw JSON tests passed.
- New schema 0005 records the five specified kinds, without altering existing log lines or persisting intent args, device names or IPs. Lab token is required; invalid hours produce bad_hours. Twenty known samples verify nearest-rank p50/p95, type breakdowns, board/window isolation, newest 50 gaps and 20 self-tests. Eight-day-old data is pruned; failed inserts are warned at most once per minute.
- Necessary supporting changes under EXECUTION MANDATE 1: store/store_test.go now expects schema 5 and field_events columns; store/migrate_test.go includes the real 0005 migration and moves synthetic marker/broken migrations to 0006/0007. All original assertions retained.
- Empty self-test history prints only "Öz sınama: 0 kez", without inventing a latest result; failed names are split from the specified comma-separated storage into a JSON array.
- Official SQLite and Go database/sql references checked; no dependency change. Linux/amd64 CGO-disabled vet passed. Modern-tara 0.10.0 scanned 11 Go files with zero findings; all eight full-gate checks passed, including Go race, `Hepsi geçti.` (EXIT:0).
- Self-review: no product UI, infrastructure or existing log-line changes; live field verification remains Claude's.

### 2026-12-14 — D111
- D110 GitHub CI 49289637826 concluded green (10 min 3 s), including signed release and public release page. D111 baseline fast gate and CI passed.
- RED: two injected write failures left inUse=false beyond the 1 s test deadline. GREEN: the stopped retry timer is armed for 100 ms on failure, stops on success and logs only the first failure of a run.
- Windows `go test -race -count=20 -run TestStatus ./internal/board` passed (8.237 s package time). Existing status test retains its 2 s deadline and joins its worker before cleanup so the test seam is race-safe.
- Linux/amd64 CGO-disabled board vet and gofmt passed. Modern-tara 0.10.0 scanned two Go files, zero findings; full gate including Go race passed, `Hepsi geçti.` (EXIT:0).
- Self-review: status format, atomic writer, 30 s normal interval and other callers unchanged; no Windows-only branch or UI changes. Timer Reset/Stop semantics checked against the official Go reference.

### 2026-12-14 — D110
- D109 GitHub CI 49286697851 concluded green (9 min 31 s), including signed release and public release page; D110 baseline fast gate and CI passed.
- RED: seven added lab tests failed (missing owner function, stage handling handle press, handle invoking reload result); four existing tests passed. GREEN: all 11 lab tests passed, sahne TypeScript EXIT:0.
- Ownership follows the existing Rust destination rule; press target list, pressLabTarget, Rust IPC, event names and console forwarding unchanged.
- Video scenario waits for scene.media=video (60 s), retains the 2000 ms wait, sends content.play and waits 1500 ms before video shot; all other steps unchanged.
- Modern-tara 0.10.0 scanned three TypeScript files, zero findings; all eight full gate checks passed, including Go race, Vitest, TypeScript and Clippy, `Hepsi geçti.` (EXIT:0).
- Self-review: no product UI or Turkish string changes; no actual Tauri shell or physical board test performed. Classroom handle and video scenarios pending Claude.

### 2026-12-14 — D109
- D107 push CI 49279102798 green (15 min 40 s); manual run 49280043524 failed, reported above. Baseline fast gate green; 49e85fb baseline CI initially EXIT:2 at 10 min, repeated after local verification: both 49283074266 (4 min 46 s) and 49283088575 (18 min 28 s) green, EXIT:0.
- RED: board test build failed for missing classifier/journal/logger; server rejected valid journal (400) and omitted polls; CLI returned "lab request failed". GREEN: all three targeted packages passed; 13 reason rows test wrapped/unwrapped errors, journal truncation retained newest lines within 48 KiB, failed result logged once, poll count 2 then 0, deadline named the board.
- Failure categories preserve transport error strings and ErrPollStatus wrapping; journalctl fixed to the three units, 500 lines and 10 s; existing retry and poll response behaviour unchanged.
- Modernised: errors.AsType is the Go 1.26 generic equivalent of errors.As, verified on official Go release notes; systemd 252 command and SupplementaryGroups verified on official manuals. Modern-tara 0.10.0 scanned 16 Go files including Linux, zero findings.
- Linux/amd64 CGO-disabled vet of board, server and tp-lab passed; full gate including Go race, TypeScript, Vitest and Clippy passed, `Hepsi geçti.` (EXIT:0).
- Self-review: no product UI or Turkish UI changes; README sentence copied exactly, signed lab transport and allowed argument limits retained. Physical ETAP journal/reason/polls verification pending Claude.

### 2026-12-14 — D107
- D106 CI 49274359836 concluded EXIT:0 (16 min 59 s), including Ubuntu gate and signed release.
- Set the exact Wrangler range `^4.171.0`; pnpm install resolved 4.173.1 → Miniflare 5.20261208.1 → ws 8.23.1. Both actual ws lock entries are 8.23.1; 8.21.0 has zero hits. The two extra substring hits belong to the distinct @types/ws package.
- Install EXIT:0, only the already permitted workerd postinstall ran. No override, workspace config, or deployment change. Edge-forwarder typecheck EXIT:0.
- First full gate failed on Vitest cache unlink EPERM; the cache entry was absent and no matching test processes remained. Unchanged rerun passed all eight checks, `Hepsi geçti.` (EXIT:0); modern-tara zero findings.
- Concurrent CI cache edit was committed separately as ea65aaf (AUDIT) and excluded from D107. No product, UX or Turkish text changes.

### 2026-12-14 — D106
- The 26 Linux-only Clippy diagnostics were addressed by the specified let chains, poison recovery paths, borrowed JSON parameters, and the two Tauri command expectations; no old poison-recovery closures remain.
- Cargo update produced exactly the three P-39-approved lockfile changes (cookie version/checksum and cssparser-macros' syn reference).
- Windows Clippy exited 0 (36.18 s); modern-tara 0.10.0 scanned two Rust files, zero findings; all eight full-gate checks passed, `Hepsi geçti.` (EXIT:0). Baseline CI 49271860839 was red on the known findings; pushed CI is the Linux acceptance.
- Self-review: no visual, usability or Turkish string changes; conditions, lock order, limits, messages and Windows stubs unchanged. No extra product decisions.

### 2026-12-14 — CI caches survive red runs (Claude)
- The user reported that every CI run downloaded and installed the same files again. Measured cause: `actions/cache`, `setup-node` and `setup-go` at the pinned SHAs save only in a `post-if: success()` step, and the keys had no `restore-keys`; CI was red from 2026-11-24, lockfile changes moved the keys, nothing was saved and the old caches expired (`gh cache list` held only the three caches of the first green run, 2026-12-14 11:30).
- ea65aaf: Go modules, the pnpm store and the Cargo registry (host target only) are restored with fallback keys, fetched in their own step and saved right after it; the Go build cache and `target/` are saved after a green gate; the release job saves the Debian build cache right after the build and restores Go modules only when it publishes. Review (hakem, Opus): "fix first" on five points (all-target `cargo fetch`, `pnpm store path --silent`, cache growth, Go restore on docs-only pushes, image in build keys); all applied before the commit.
- Measured: gate 481 s cold (49274359836) → 254 s on adb092c (49279102798): `go vet` 41 → 7 s, `cargo clippy` 84 → 1.6 s, `go test -race` 108 → 75 s; D107's lockfile change restored the old pnpm store and downloaded only its 53 new packages. A manual run (49280043524) restored all five caches with nothing downloaded but failed in the scan, which covers the whole repository without a pushed range; the scan now runs on pushes only. Still installed each run: the Tauri Linux libraries (about 40 s, of which the download is 1–3 s; the rest is unpacking) and, inside the release container, the same libraries (about 56 s).

### 2026-12-14 — P-39 decided, CI scan pin fixed (Claude)
- P-39: Claude ran D106's `cargo update` in a clean copy of a3b14f7 and measured the same three changed lock lines; the `cssparser-macros` `syn 2.0.119` line is now an expected change in D106 decision 5, and D106 is open again.
- CI was red on every push today at "Modern constructs on changed lines": T1 had pinned `modern-tara` to the annotated tag object `c763db3` instead of its commit; a3b14f7 pins the commit `ce38f35` (v0.10.0) and run 49271860839 passed that step. The run still fails at `cargo clippy (apps/sahne)` with the 26 Linux findings that D106 fixes (23 in `ipc.rs`, 3 in `fullscreen.rs`).

### 2026-12-14 — P-39 / D106 blocked
- Baseline fast gate: `Hepsi geçti.` (EXIT:0). The previously documented 26 Linux Clippy findings are the red test for D106 (P-38).
- The prescribed Rust changes were applied, checked against the card and then fully reverted because the exact Cargo command also changed cssparser-macros' syn resolution from 3.0.9 to 2.0.119. Git status confirmed no source or lockfile changes remained. See P-39; post-change acceptance not run.
- Cargo update reference verified directly: package-specific updates are conservative. Context7 map candidate: Cargo CLI.

### 2026-12-14 — Planning: measurement, Faz 3 classroom tools, new features, Faz 4 (Claude)
- The user keeps the classroom board on all the time and asked for new cards ("Ve çok daha fazla özellik"): measurement and health (D112–D114), Faz 3 reopened with blank/freeze, the fair picker, teams and the break bell (D115, D117–D119), new features (recent files D116, classroom sounds D120, document camera D121 with ADR 0017, drawing over the page D122 with ADR 0018) and Faz 4.3 device management (D123). Look items `[C] F3v`, `[C] D121v` and the teacher guide `[C] 4.4` sit behind their cards. The bell times wait for the user (user queue); until then D119's feature stays off.
- A `prova` read of D115–D123 found that both `parseBoardState` copies accept only the `timer` overlay, that content scenes render through `ContentStage` rather than `ScenePresenter`, that the window hides when only an overlay is on, that invalid fixtures cannot fail on `args`, and that `ToolsTab` and the handle menu have no seam for new state. D115 now sets shared rules A–J (optional overlay types, both parsers, `hasBoardOverlay`, `displayedScene`, `BoardOverlays`, valid fixtures only, `ToolsTab` props, `extraHandleItems`, lab targets) and D116–D123 were corrected to follow them; D112–D114 were checked by Claude against `migrate.go`, the five field log sites, `run.go`, `lab.go` and the lab test helpers.

### 2026-12-14 — Audit 2026-12-14-01 and field tests on the classroom board (Claude)
- Range `audit/2026-11-06-01..8b77fa4` (35 commits): M1, M2, M10, M3 and P-35…P-38 were already decided on 2026-12-06/08; nothing new from the agent since. `check_project`: 0 FAIL (WARNs: document sizes, `[C]` lines without ROADMAP headings, the modern-tara pin, now moved). CI stays red on D106 (26 Linux Clippy findings), so no product release since 0.221 (2026-11-12); D106 is still first in the queue. Open Dependabot: #14 (D106), #15 (D107).
- Field run on board 063a03a2 (0.221, Pardus ETAP 23, LibreOffice 7.4.7.2) through the lab, `tools/lab/scenarios`: `content` passed (Word → PDF with Turkish letters, page change, PPTX → PDF 3 pages, H.264 and VP9 video play with the progress line, MP3 plays, close); `smoke` passed (attention, timer); `live` 2 frames in 12 s; `reload` reconnects; forced self-test passed every check. `handle` fails: `press handle.*` always answers `not_found` because both webviews answer lab presses and the stage answers first (D110). Between 11:03–11:17 and 11:19–11:24 TRT the board kept polling but answered no command (all `delivered`, then `expired`); the daemon restarted at 11:17:02 (`Restart=on-failure`) and its in-memory log ring lost the earlier run; later warnings carry no reason. D109 adds failure reasons, a `journal` lab kind, an open-poll count per board and a clear `tp-lab` timeout; the cause stays open until then. The server journal (read once with the user's permission, last 60 lines only: 11:32–11:40 TRT) shows the same server process throughout and a `field board gap` of 48 s for this board at 11:40:48 TRT, so the board's polls do stop for tens of seconds; the 11:03–11:24 window was outside what was read.
- [C] T1 shipped: the timer colon ran about 0.026em into the zero on the board (measured with fontTools: "0" is 0.682em of ink at weight 800, the old cell 0.66em, colon margin -0.05em); cell 0.72em, colon margin 0. Same commit moves CI's changed-line scan to modern-tara v0.10.0 (`c763db3…`; its release run 49113077311 succeeded; the action only adds the inputs `annotations`, `sarif`, `baseline`). Full gate `node scripts/check.mjs`: `Hepsi geçti.` (exit 0, `var/T1-gate.log`).
- New: [C] H1.1 (collapsed handle about 200 × 195 px on the board, likely a window minimum in GTK/WebKitGTK; never physically checked before) and [C] 1.12w (painted look for attention and timer; three small layout notes). D111 fixes the Windows flake of `TestStatusWritesImmediatelyOnUseChange` (rename fails while the test reads the file; the next write came 30 s later). M10's finding answered in the M10 card text (the release page step authenticates its own clone; nothing to change). Field items 1.13, 1.16, 1.31, 1.32, 1.33, 2.3, 2.4, D46, D55, D105 accepted; D57/D70 wait for D109's `journal`. ADR 0014 now lists the fixed `journal` kind. D109–D111 rehearsed with prova; its stop points (status error texts, the result's kind, the journal runner's seam, `journal` printing, `server.go`, the Node test setup of D110, D111's seam name) are written into the cards.
- Self-review (T1): correctness — only the digit cell width and the colon margin changed, the content timer already used 0.72em; tests — CSS has no unit test, the gate covers the build; cosmetics — measured, not guessed; Turkish — no text changed.

## Bilinen riskler (kabul edildi)

- **GHSA-wrw7-89jp-8q8g** (Dependabot #1, orta): `glib` 0.18.5, `apps/sahne/src-tauri/Cargo.lock`. Zincir: tauri 2.12.4 → wry 0.57 → gtk 0.18 → glib 0.18; düzeltme glib ≥ 0.20 ister, Tauri henüz desteklemiyor. Kodumuz `glib::VariantStrIter` kullanmıyor. **Yapma:** glib/gtk sürümünü elle yükseltme, `[patch]` ekleme. **Yap:** her faz kapısında `cargo update -p tauri` sonrası `cargo tree -i glib` ile kontrol et; Tauri gtk ≥ 0.20'ye geçince güncelle ve bu satırı sil. (Denetim 2026-10-17-02)

## Açık sorular

- MEB ağı 503 kaynağı kesinleşti: MEB filtresi ("MEB Erişim Engeli" sayfası). 2026-10-27 raporunda ağ ölçütü workers.dev ile karşılandı; ilk görülen URL engeli tahta hizmetinin yeniden deneme tasarımına girdi olarak RESULTS'ta.

- D2'de istenen açılış eşiği geçmiş damgaları reddeder; ±180 sn içinde ileri damgalanmış, önceki sunucu örneğinde kabul edilmiş bir istek veya saat geri alma için tek başına tam tekrar koruması değildir (SECURITY §3). Yeniden başlatmalar arasında tam koruma için kalıcı replay kaydı ya da imzaya sunucu örneği bağlama seçimi ayrıca çözülmelidir; bu adımda protokol/DB şeması değiştirilmedi.
- Tunnel ucu `https://tahtapilot.taylansoylu.tech` 2026-10-26'da yayımlandı ve dışarıdan doğrulandı; workers.dev yedeği (0.3) henüz yok. Kapı 0 ağ kabulü gerçek MEB ölçümünü (0.8b raporu) bekler.
