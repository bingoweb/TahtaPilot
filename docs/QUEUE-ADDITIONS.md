# Kuyruk eklemeleri (Claude → ajan)

> Ajan `docs/STATUS.md` üzerinde çalışıyor olabilirken Claude yeni kartları buraya ekler. Ajan sıradaki öğeyi seçmeden önce bunları AGENTS.md → QUEUE ADDITIONS'a göre uygular: her kuyruk satırını belirtilen yere birebir ekler, girdiyi tarihiyle "Uygulanan"a taşır ve iki dosyayı sonraki kartın commit'ine katar. Satırların metni değiştirilmez. Adı verilen satır o kuyrukta yoksa dosyadaki yerine (öteki kuyruk) konur; o da yoksa kuyruğun sonuna, ⛔ satırının üstüne eklenir.

## Bekleyen

## Uygulanan

- **2026-12-21 — D147 (review of 2026-12-21: a failed rollback is never tried again).** Insert this line into "Ajan kuyruğu" directly before the `5.64` line:
  - `- [ ] **D147** — Updater: a rollback that failed is tried again in the next rounds.`
- **2026-12-21 — D148 (review of 2026-12-21: fallback entries and rate limits; Claude measures).** Insert this line into "Kullanıcı kuyruğu" directly after the `5.62` line:
  - `- [ ] **D148 Fallback entries and rate limits** — (Claude) measure which client address the server sees through Fly.io and the Worker; a repair card follows only if they share one bucket (ROADMAP D148).`

- **2026-12-20 — 5.61 (several boards, user: "kurulu tüm tahtaları aynı tahta ekran uygulamasından yöneteceğim").** Insert this line into "Kullanıcı kuyruğu" directly after the `5.45` line:
  - `- [x] **5.61 Several boards** — (Claude, 2026-12-20) ADR 0023 point 15. "Tahtalar" dialog in the computer program (`BoardsDialog.tsx`, `boards.css`, `src/boards.rs`, `src/prepare.sh`): switch, rename, add a newly installed board; the window starts anew for another board. Tried on the classroom board by its id. **[~] Installing the packages on a board that has none of them: first new boards, 2026-12-21.**`
- **2026-12-20 — 5.62 (switching a board on from afar, user: "uzaktan wakeonlan ile tahtayı açma özelliği de ekleyelim").** Insert this line into "Kullanıcı kuyruğu" directly after the `5.61` line:
  - `- [x] **5.62 Switching a board on from afar** — (Claude, 2026-12-20) ADR 0040. `wake.ready` and `wake.send` on the board (`board/tahtapilot-yonetim/src/wake.rs`), a udev rule and `ethtool` in the package, "Tahtayı aç" in the "Tahtalar" dialog (`BoardsDialog.tsx`, `src/wake.rs`). Cards, rule and packet tried on the classroom board while it was on. **[~] Waking a board that is really off: needs two boards on one network and the owner's word to switch one off.**`
- **2026-12-20 — D146, D144, D145, 5.63, 5.64 (audit 2026-12-20-01; new boards are installed from 2026-12-21).** Insert these lines into "Ajan kuyruğu" directly after the `5.50` line, in this order:
  - `- [ ] **D146** — Package: after a broken-off upgrade the live screen, the phone and the lab come back by themselves.`
  - `- [ ] **D144** — Server: pairings, codes and leases that are over leave the database.`
  - `- [ ] **D145** — Server: the update mirror keeps its last pair when GitHub does not answer.`
  - `- [ ] **5.63** — Boards: new boards can be told apart (model, serial number, address, code on the screen).`
  - `- [ ] **5.64** — Boards: a board can leave the list, and the list has an order.`
- **2026-12-20 — 5.65–5.69 (managing all boards from one program).** Insert these lines into "Ajan kuyruğu" directly after the `5.60` line, in this order:
  - `- [ ] **5.65** — Boards: one page that shows all of them.`
  - `- [ ] **5.66** — Boards: a message, a page, a scene, locking and switching off on several boards.`
  - `- [ ] **5.67** — Boards: files sent to several boards at once.`
  - `- [ ] **5.68** — Boards: scenes, automatic tasks and browser rules copied to others.`
  - `- [ ] **5.69** — Boards: programs and updates on several boards.`

- **2026-11-03 — D100 (field self-test, user: blob URL, ChatGPT implements).** Insert this line into "Ajan kuyruğu" directly before the `D98` line:
  - `- [ ] **D100** — Video and audio play on the board from a blob URL (WebKitGTK cannot play the asset: scheme; reproduced in the ETAP image); the package depends on gstreamer1.0-tools for the media self-test (classroom board 0.190: media and stage failed).`
  And this line into "Kullanıcı kuyruğu" at the top:
  - `- [~] **D100 physical ETAP** — After the release, Claude reads the classroom board's next self-test (expected media=passed, stage=passed [pdf 2 pages, video ok, audio ok]) and checks that a video sent from the phone plays. Board reports 0.180/0.190 already show vault and system passing (D94).`

- **2026-11-01 — D84 (brief order, audit 2026-11-01-06).** Insert this line into "Ajan kuyruğu" directly after the `D83` line and before the `1.31` line:
  - `- [ ] **D84** — Context script prints the card first and omits finished queue lines, so the 60 000-character brief never cuts the card.`

- **2026-11-01 — Remote board lab (ADR 0014, user: "hemen başlayalım").** Insert these lines into "Ajan kuyruğu" directly after the `D76` line and before the `D77` line (apply the P-25 and cosmetic-audit entries below first), in this order:
  - `- [ ] **1.31** — Lab server: admin API, lab commands on the poll, results, shots, origin "lab" (ADR 0014).`
  - `- [ ] **1.32** — Lab on the board daemon: info, logs, live schedule, shot upload.`
  - `- [ ] **1.33** — Lab in the shell: full-screen capture, press, reload, console forwarding.`
  - `- [ ] **1.34** — tp-lab command-line lab and ready scenarios with a Turkish report.`
  - `- [ ] **1.35** — Lab page at /lab (plain markup).`
  - `- [C] **1.35v** — (Claude) Look of the lab page.`
  And this line into "Kullanıcı kuyruğu" at the top:
  - `- [ ] **1.31 lab token** — After the first release containing 1.31: Claude creates the lab token (stored only in %USERPROFILE%\.tahtapilot\lab-token.txt) and, with the user's go-ahead for that action, writes TP_LAB_TOKEN into the VPS server environment and restarts the server. After 1.33 ships, Claude runs tp-lab smoke/handle/content on the classroom board and writes the result here.`
- **2026-11-01 — Cosmetic audit 2026-11-01-04 (user choices: recent strip + torn-off page, simpler Tools, QR line, name suggestions).** Insert these lines into "Ajan kuyruğu" directly after the `D76` line (D76 comes from the P-25 entry above; apply that entry first), in this order:
  - `- [ ] **D77** — Web-address sheet: a real focused field, one primary action, send buttons hidden while open.`
  - `- [ ] **D78** — Live tab: the sent file as a notebook sheet and the last three files as one-touch sheets; names without extension.`
  - `- [ ] **D79** — Tools tab: attention switch with visible state, one timer row, accessible tab bar.`
  - `- [ ] **D80** — Board QR: a shrinking line replaces the "Yeni kod" countdown.`
  - `- [ ] **D81** — Pairing name screen: two one-touch name suggestions and an example in the field.`
  - `- [C] **D82v** — (Claude) Cosmetic audit look pass.`
- **2026-11-01 — P-25 answered.** Insert this line into "Ajan kuyruğu" directly before the `1.14` line:
  - `- [ ] **D76** — Back-to-back board requests no longer wait for the next second: sign-time serialization keyed by the exact signed content (P-25).`
  And append to the existing `1.14` line, after "End-to-end and load test.": ` Amended 2026-11-01 (P-25): after D76, two runs, healthy p95 < 300 ms, faulty p95 < 2000 ms.`
- **2026-11-01 — Effortless phone sending (user decision: no setup asked of the teacher, stay in the browser).** Insert these lines into "Ajan kuyruğu" in this order, directly after the `1.14` line and before the `Kapı 1` line:
  - `- [ ] **2.8** — Sending never asks the teacher to try again: automatic retries, screen kept awake, data question above 50 MiB.`
  - `- [ ] **2.9** — Several files in one go: picker and Android Paylaş take up to 10 files, sent in order, board ends on the first, phone moves between them.`
  - `- [ ] **2.10** — "Kopyaladığını gönder": a copied photo or link is sent with one touch (iPhone path).`
  - `- [C] **2.9v** — (Claude) Look of batch, retry and paste.`
  And this line into "Kullanıcı kuyruğu" at the top:
  - `- [~] **2.8–2.10 field** — On a physical Android phone and an iPhone: send a PDF while switching to WhatsApp and back (it must finish by itself), select 5 photos at once, copy a photo in WhatsApp (iPhone) and a link (both) and use "Kopyaladığını gönder"; confirm everything opens on the physical ETAP 23 board without any setting or question.`
