# Durum

> CONTINUE PROTOCOL / DEVAM PROTOKOLÜ (AGENTS.md) bu dosyayı okur ve günceller. En yeni bilgi en üstte. Uygulayıcı ajan: ChatGPT (Talvora) veya Codex; kararlar Claude'un (`docs/PROPOSALS.md`).

## Şu an

- **Yön değişikliği (kullanıcı, 2026-12-14, ADR 0019):** dosyalar Pardus'un kendi programlarında açılır, telefon programları, masaüstünü ve sistemi yönetir; TahtaPilot tahtada ekran çizmez; tahta tarafı tamamen Rust'a geçer (ROADMAP Faz 5). Kuyrukta `[–]` olan kartlar düştü ya da bekletildi, yapılmaz.
- **Aktif faz:** Faz 1 — Bağlantı ve içerik gönderimi, ilk okul teslimi (Kapı 0 geçti, 2026-10-27, `faz-0-tamam`; eski Faz 2 içerik kartları bu faza alındı, 2026-10-29)
- **Devam eden:** (yok)
- **Saha teslim standardı:** Tek uygulama, gömülü test dosyaları/hedefler, test düğmeleri, otomatik ortam bilgisi ve tek rapor. Kullanıcıya terminal komutu, ayar alanı veya doldurulacak şablon verilmez; yeni saha testleri de aynı uygulamaya eklenir.

## Ajan kuyruğu (sırayla, ilk `[ ]` alınır)

- [x] **0.4a** — `tp-netprobe` Linux binary'si ve tahtada çalıştırma kartı: `tools/etap-spike/dist/tp-netprobe` (CGO_ENABLED=0, linux/amd64) üreten `tools/etap-spike/build-netprobe.mjs` + `tools/etap-spike/NETPROBE-KART.md` (öğretmenin USB'den kopyalayıp çalıştıracağı 5 adımlık Türkçe talimat). Binary repoya commit edilmez (.gitignore).
- [x] **0.5** — Tauri deneme paketi (ROADMAP Adım 0.5); Debian 12 amd64 `.deb` ve temiz container kurulum testi tamamlandı.
- [x] **0.7a** — pdf.js deneme sayfası, Sahne geliştirme menüsü, gömülü worker/kaynaklar, 19 geçiş ölçümü ve saha paketi hazır (ROADMAP Adım 0.7, yalnız ajan kısmı; 0.7b kullanıcı ölçümü bekliyor).
- [x] **0.8** — Tek ayarsız saha uygulaması ve tek rapor; gerçek Debian 12/X11/WebKit açılışı, 20 sayfa/19 geçiş ve boş profilde Masaüstü'ne otomatik kayıt doğrulandı. Kullanıcıya yalnız tek `.deb` verilir; gerçek ETAP oturumu 0.8b'de beklenir.
- [x] **1.1** — Sunucu veri katmanı: WAL, gömülü sıralı migration, altı tablo ve ilişki kuralları; Windows ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli ön çalışma).
- [x] **1.2** — Tahta kaydı ve imza doğrulama: kalıcı kayıt/anahtar, Ed25519 middleware, 6 dk atomik replay önbelleği ve Cloudflare IP hız sınırı; Windows ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli).
- [x] **1.3** — Tahta enroll istemcisi: kimlik önce diskte, kayıt yanıtı atomik/0600, yeniden açılışta POST yok, kesinti sonrası aynı anahtarla tekrar; daemon entegrasyonu ve yetkisiz Debian 12 testleri geçti (Kapı 0 beklerken izinli).
- [x] **D1** — Denetim B-1 düzeltildi: IPC ilk ağ isteğinden önce dinler; kayıtsız/kayıtlı durum bildirimi, aynı kimlikle 1–60 sn taban üstel/±%20 jitter yeniden denemesi, 401/403'te tek hata logu ve açık IPC. Windows yarış testi, yetkisiz Debian 12, Linux vet/derleme ve tam `pnpm check` geçti. systemd ayarları değişmedi.
- [x] **D2** — Denetim B-3 için min-heap ve istenen açılış eşiği uygulandı: tam tarama yok, 6 dk/16.384 sınırı ve fail-closed 503 aynı; açılıştan eski imza 401, yeni zamanla imza kabul edilir. Aynı saniyede yeniden başlatma, Windows yarış testi, yetkisiz Debian 12 ve tam `pnpm check` geçti. İleri damgalı istekler için eşiğin sınırı SECURITY §3 ve Açık sorular'dadır; bütün yeniden başlatma tekrarları kapanmış sayılmaz. **1.4 notu (B-4):** `SetMaxOpenConns(1)` nedeniyle long-poll beklerken DB bağlantısı veya işlemi tutulmaz; bu madde 1.4 açıldığında Yapma listesine eklenir.
- [x] **D3** — Denetim B-5 düzeltildi: izinli tek satırda `xit` ve `xdescribe` başına `\b` eklendi. Gerçek denetim betiğiyle altı geçici Git olgusu geçti; `process.exit(2)` temiz, gerçek test atlama hâlâ yakalanır. Geçici dosyalar silindi; `node --check` ve tam `pnpm check` geçti.
- [x] **D4** — ADR 0007: paketle gelen `TP_SERVER_PUBKEY` her açılışta zorunlu; kayıt yanıtı ve yerel kayıt anahtarı ham baytlarda sabit zamanlı karşılaştırılır. Yanlış anahtarda kayıt dosyası yazılmaz/değişmez ve otomatik anahtar benimseme yoktur. Anahtar `.deb` içine otomatik gömülür, eksik/geçersiz dosyada üretim başarısızdır. Go/yarış/Linux, 11 hazırlama testi, gerçek paket/kurulum/X11/WebKit ve tam `pnpm check` geçti. Gerçek 0.2 sunucusu doğrulanana kadar anahtar **GELİŞTİRME** uyarılıdır; gerçek değere geçiş 0.2 kuyruğundadır.
- ✅ **Kapı 0** — 2026-10-27 kullanıcı onayladı; Faz 1 açık.
- [x] **1.4** — Long-poll taşıyıcı (iki taraf). İmzalı poll/events, kalıcı imleç, kuyruk, 503'te yedek uç; 1000 niyet kesintili uçtan uca, yarış/Linux vet/tam kapı geçti.
- [x] **D5** — DONE by Claude (denetim 2026-10-28): `Send` bekleyen long-poll'u beklemiyor (`recv`/`mu` ayrımı); `TestLongPollSendDoesNotWaitForHeldPoll`.
- [x] **D6** — DONE by Claude (denetim 2026-10-28): sunucu yanıt imzası `X-TP-Board` ve isteğin `X-TP-Sig`'ine bağlı; `TestLongPollRejectsResponseForAnotherRequest`.
- [x] **1.5** — IPC oturum politikası ve çerçeveler tamamlandı; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **1.6a** — Rust IPC aktarıcısı eklendi; Rust testi ve tam kapı geçti.
- [x] **1.6b** — Sahne IPC istemcisi eklendi; testler ve tam kapı geçti.
- [x] **D7** — DONE by Claude (denetim 2026-10-29): reddedilen kabuk geri çekilerek yeniden bağlanır (Rust `attempt` ilk satırda sıfırlanır).
- [x] **D8** — DONE by Claude (denetim 2026-10-29): daemon niyeti yalnız kabuk `hello` gönderdikten sonra iletir; `TestIPCForwardIntentWaitsForHello`.
- [x] **1.7a** — Sunucu imzalı davet üretimi eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **1.8a** — Eşleştirme onayı sözleşmesi ve reducer eklendi; testler ve tam kapı geçti.
- [x] **1.8b** — Sunucu eşleştirme uçları eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **1.8c** — Tahtanın kararı için IPC çerçevesi ve imzalı sunucu çağrısı eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **1.9b** — Daemon taşıyıcı döngüsü eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **1.9** — Tek sahip cihaz lease'i, kalp atışı, devir ve imzalı tahtadan düşürme eklendi; testler, yarış testi, Linux vet ve tam kapı geçti.
- [x] **D9** — DONE by Claude (denetim 2026-10-29-07): tek başına olay gövdesine sığmayan kabuk çıktısı kuyruk başını tıkamaz, atılır; `TestLinkDropsOutputLargerThanEventsBody`.
- [x] **D10** — DONE by Claude (denetim 2026-10-29-08, P-6): `packages/scenes` → `@tahtapilot/assets` bağlantısı ve kilit dosyası; GIF importu çözülüyor.
- [x] **1.15** — Okul logosu ve geliştirici imzası: tema derleme anında, `SchoolMark`, `Credit` (kullanıcı isteği 2026-10-29). **[~] görsel kontrol bekliyor (Claude)**.
- [x] **D11** — DONE by Claude (denetim 2026-10-29-09, P-7): saha hedefleri eski haline döndü (yayımlanan 0.0.2'de ağ testi `targets_invalid` veriyordu); `TestShippedTargetsParse`.
- [x] **D12** — DONE by Claude (denetim 2026-10-29-10): içerik ölçüm ucunun IP sınırı 12 → 30/dk (iki uç × beş ölçüm × MEB 503 yeniden denemeleri); `TestProbeBlobRateLimited`.
- [x] **1.16** — Erken saha ölçümü: içerik MEB ağından iniyor mu (probe + tp-netprobe), tahtanın LibreOffice'i Word/PowerPoint'i PDF'e çeviriyor mu, video/ses çözülüyor mu. **Field 2026-12-14 (Claude, lab, board 0.221): Word and PowerPoint arrived and became PDF on the board's LibreOffice 7.4.7.2, H.264, VP9 and MP3 played; accepted.**
- [x] **D13** — Kayıt testlerinin sahte sunucusu daemon'un `poll`/`events` isteklerine sessiz 404 döndürüyor; Windows, Linux vet ve tam kapı geçti.
- [x] **D17** — `Get-CodexContext.ps1` now recognizes English Step cards without changing legacy Turkish cards; three card checks and full gate passed.
- [x] **D14** — Corrected exactly three Turkish field-app strings; all checks passed. **[~] Visual check pending (Claude).**
- [x] **D15** — Bounded open enrollment (ADR 0011): existing keys re-enroll, new boards respect the configured cap and IP limit; legacy code mode retained; Go race, Linux vet and full gate passed.
- [x] **D21** — Stage engine now retains and patches every `approval` change, including clearing the card; three acceptance tests and the full gate passed. **[~] Visual verification pending (Claude).**
- [x] **D16** — Board `last_seen_at` writes are throttled to at most once per 30 s; red/green fake-clock test, Go race and full gate passed.
- [x] **1.10a** — Server phone WebSocket, P-256 challenge, device lease, ack/state routing and SPA; Go race, Linux vet, full gate passed. **[~] Visual check pending (Claude).**
- [x] **D19** — Development-only dependency overrides applied in `pnpm-workspace.yaml`: `undici` 7.30.1 and `fast-uri` 3.1.9; lockfile, contracts and full gate passed. GitHub alert closure pending Claude verification.
- [x] **D22** — Offline phone commands receive `shell_offline` and are not queued; non-system intents and sync older than 60 s are skipped with cursor advancement. Go race, Linux vet and full gate passed.
- [x] **D23** — A timed-out phone re-acquires only when no other lease is open; board termination returns 4410, replacement 4409, phone termination 1000. Go race and full gate passed.
- [x] **D25** — An unreadable queue row is skipped without blocking valid commands; only its sequence is logged. Red/green test, Go race and full gate passed.
- [x] **D20** — The audit script checks Turkish commit style: subject length, English prefixes, AI/tool references in subject/body and emoji; email check retained. Three-commit fixture and full gate passed.
- [x] **D24** — Signature and release codename added to Go; source author metadata and startup logs updated without interface text. Acceptance tests, Cargo check, Linux vet and full gate passed.
- [x] **D18** — Phone SPA caching: immutable hashed assets, hourly icons, no-cache HTML/fallback/manifest/service worker; API/health untouched. Red/green, Go race and full gate passed.
- [x] **D26** — The commit audit now recognizes "yapay zekâ" using Unicode-aware boundaries; four-case acceptance and full gate passed.
- [x] **D27** — End-to-end intent test skips repeated `welcome` frames while preserving intent/origin/ID checks; 20 race repetitions and full gate passed.
- [x] **1.17** — Signed board updater, instant verified installation, cached-package rollback, daily dependencies, daemon status, systemd timer/path and guarded shell restart implemented. Go race, Linux vet, TypeScript/Cargo and full gate passed; field [~].
- [x] **1.17b** — Authenticated release webhook, atomic update signal, notify-all long-poll wake-up and durable board trigger file implemented. Race, Linux vet and full gate passed; live field [~].
- [x] **D28** — 1.17 follows its amended card: updater reads `/usr/lib/tahtapilot/board.env` first, `Dpkg::Options` confdef/confold on every `apt-get install`, stale `.deb.part` files pruned. Red/green tests, Go race, Linux vet and full gate passed.
- [x] **D29** — Before upgrading, the updater caches the signed package of the installed release so the first automatic upgrade can roll back too. Three red/green acceptance tests, Go race, Linux vet and full gate passed.
- [x] **D30** — Updater: `Acquire::Retries=3` on every apt call; a verified package survives an install failure and the next round reuses it. Four red/green acceptance cases, Go race, Linux vet and full gate passed.
- [x] **1.13** — Single Pardus `.deb` with updater, dependencies and theme; both `0.0.0-dev` and `0.023` builds and clean Pardus `SMOKE OK` installs passed. Full gate passed. **Field: the classroom board runs the package and its updates (0.221 on 2026-12-14, Claude, lab); accepted.**
- [x] **1.18** — Signed release publisher, `A.BBB` versions, one-channel GitHub Actions release job, and cached HTTP Range mirror. Acceptance tests, Go race, Linux vet and full gate passed; secrets/live boards [~].
- [x] **1.18b** — Public release page renderer and automated README/LICENSE/assets sync added; three acceptance tests, Go race, Bash syntax and full gate passed. **[~] First real GitHub page sync pending Claude.**
- [x] **D31** — Server updater persists a failed release in `state.json`, skips retries for the same version, and allows newer versions. Red/green, Go race, Linux vet and full gate passed. VPS tool redeployment pending.
- [x] **D32** — Mirror package downloads no longer block manifest requests, survive board disconnects and support 600 requests/min per school IP. Red/green acceptance, five repeated race checks, Linux vet and full gate passed. **[~] VPS deployment pending.**
- [x] **D33** — GitHub Actions queues pending runs (`queue: max`) without cancelling earlier pushes; all four packaged systemd units use mode 0644. Red/green checks, YAML validation, Debian package build, Pardus container `SMOKE OK`, zero executable warnings and full gate passed. **[~] Real ETAP 23 field verification pending.**
- [x] **D34** — Controller WebSocket: only a bad signature or an unknown device closes with 4401; database or queue problems close with 1011, so phones keep their pairing. Two red/green regression tests, Go race, Linux vet and full gate passed.
- [x] **D35** — Board-side "forget all phones": signed endpoint revokes devices, ends the lease, closes the phone with 4401; IPC `forget-devices`/`forget-error`; owner flag cleared. Red/green acceptance, server and board Go race, stage Vitest, Linux vet and full gate passed.
- [x] **D36** — CI release publish retries a GitHub API error (3 attempts, finishes a half-created release). Red/green, four mocked execution paths, YAML, Bash syntax and full gate passed.
- [x] **1.21** — (Claude) Design system "Sınıf Defteri": fixed tokens, three bundled OFL fonts, eleven motion classes with reduced-motion end states, eleven shared primitives in `packages/scenes/src/school`. Theme, assets and scenes tests, both production builds and the full gate passed.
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
- [x] **1.11v** — (Claude) Phone app look: notebook page, board-name chip with connection dot, notebook tab bar, sticker buttons and tool tiles, red tick feedback, credit row. tsc, 35 phone tests and full gate passed; 390/320 px checked. The preview scene itself is restyled in 1.12v.
- [x] **1.12v** — (Claude) Stage look: aluminium handle with grooves, white sticker rows in the menu, sticker stage buttons; scenes on the white board: attention with highlighter and red underline, timer with marker digits, ruler and bell (red in the last 10 s), corner timer note over other scenes; same look in the phone preview. Tests, tsc and full gate passed; screenshots checked. **[~] 4 m readability on a real board (User queue).**
- [x] **2.1** — Content scene, incoming progress/failure state, content intents and daemon-only notification contract; red/green tests, cross-language fixtures and full gate passed.
- [x] **2.2** — Server spool: 5-minute upload tickets, SHA-256/type checks, 8-hour retention, deduplication, signed ranged downloads, quota/error tests, Go race, Linux vet and full gate passed.
- [x] **D37** — `content.pages` names its file (`materialId`); a late count for another file is rejected as stale.
- [x] **2.3** — Signed board download, resumable Range, SHA-256 checks, local vault and Office → PDF; red/green tests, board race, Linux vet and full gate passed. **Field 2026-12-14: real soffice on the physical board converted Word (Turkish letters intact) and PowerPoint (3 pages); accepted.**
- [x] **2.4** — Stage content scene: PDF, image, video, audio (skip its Design line). Four content-model and three Rust vault tests, production build and full gate passed. **Field 2026-12-14 (Claude, lab): PDF pages, video and audio shown and played on the board, page change and close work; accepted (look in [C] 2.4w and 1.12w).**
- [x] **D46** — Signed server clock correction, opt-in poll server time, board in-memory offset and Stage shared clock; red/green tests, three Go race packages, Linux vet and full gate passed. **Field 2026-12-14: the board's self-test clock check passed; accepted.**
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
- [x] **D55** — Self-test probes PDF pages, silent video and audio readiness in the stage via an IPC round-trip; atomically writes temporary vault fixtures and removes them after success or timeout. Board/server Go race, Linux vet, Sahne 40 tests, TypeScript and full gate passed. **Field 2026-12-14: forced self-test on board 0.221 passed media and stage; accepted.**
- [x] **D44** — Timed-out Linux LibreOffice receives process-group SIGKILL and a 5-second WaitDelay; other platforms retain their prior setup. Red/green helper check, board Go race, Linux vet and full gate passed. **[~] Linux-only shell child exit test skipped on Windows; Linux runtime verification pending (Claude).**
- [x] **D38** — Stage: controller intents run strictly in arrival order (the `content.open` vault check no longer lets later intents overtake it). Red/green queue tests, Sahne 42 tests, TypeScript and full gate passed.
- [x] **D40** — Stage: an autoplay refusal pauses instead of showing "file cannot be opened". Red/green playback classification tests, Sahne 44 tests, TypeScript and full gate passed. Visual: approved by Claude (audit 2026-10-31-20; the existing pause state, no new screen).
- [x] **B1** — Baseline: self-test request marker polling deadline tolerates disk delays under a loaded full suite; ten race repetitions and full gate passed, runtime unchanged.
- [x] **D45** — Server: orphan upload parts are removed at start-up. Red/green acceptance, server Go race and full gate passed (P-20 decided).
- [x] **D62** — Release: test-only commits no longer trigger a release; notes use unique `Sürüm notu:` lines and public history comes from published releases. Red/green page tests, release Go race, shell syntax and full gate passed. **[~] First published release/page verification pending (Claude).**
- [x] **D63** — Board: self-test handled markers retry transient write failures without rerunning the self-test. Red/green regression, 20 repeated Windows race checks, board race, Linux vet and full gate passed.
- [x] **D59** — Board: corrected-time signature waits no longer spin the CPU on fast board clocks. Red/green regression, full board Go race, Linux vet and full gate passed (after D63).
- [x] **D64** — Release: only product paths publish, history excludes note-less releases, and LATEST uses TRT. Red/green page test, Go race, eight-path Bash scope check, shell syntax and full gate passed. **[~] Live release/page check pending (Claude).**
- [x] **D65** — Gate: full checks run Go race tests like CI; fast checks retain plain Go tests. Red/green assertion, fast and full gates passed.
- [x] **D60** — Stage: a stale play rejection no longer pauses or breaks the next file. Red/green delayed rejection checks, Sahne tests, typecheck and full gate passed.
- [x] **D61** — Board: stage self-test distinguishes unprepared files from failed stage connection. Red/green cases, board race, Linux vet and full gate passed.
- [x] **D66** — Server: Turkish `.txt` files survive a split UTF-8 character at byte 512. Red/green acceptance, server Go race and full gate passed.
- [x] **D67** — Board: cleanup errors do not strand prepared files. Red/green regression, board Go race, Linux vet and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D68** — Server: a phone paired with two boards connects to the last scanned board. Red/green end-to-end regression, server race and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D69** — Protocol/server/board/stage: iPhone `.mov` videos are accepted as video. Red/green Go and Rust regressions, contracts, protocol tests, server/board race, cargo check and full gate passed. **[~] Real ETAP field playback pending after 2.5.**
- [x] **D48** — Phone: an intent reported as failed is never sent again. Red/green timeout and reconnect regression, kumanda tests and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D49** — Updater: a failed install that touched the package marks the release failed and rolls back. Red/green fake-runner tests, update race, Linux vet and full gate passed.
- [x] **D58** — Updater: TahtaPilot releases install at once again, even during a lesson (user confirmed ADR 0012). Red/green regression, update race, Linux vet and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D57** — Updater: silent, fully automatic Pardus system updates whenever the board is not under phone control; never reboots (ADR 0013). Red/green command/order/schedule/disk/error tests, board system self-test and nine-check report validation; Go race, Linux vet, full gate passed. **[~] Self-test system check passed on 0.221 (2026-12-14); a real package round is read with D109's `journal`.**
- [x] **D70** — Pardus updates run independently, package by package, pausing between packages during phone control (ADR 0013 amended 2026-11-01). Red/green system/CLI tests, update/board Go race, Linux vet, shell syntax and full gate passed. **[~] Ninth self-test check (system) passed on 0.221 (2026-12-14); the service's package round is read with D109's `journal`.**
- [x] **D71** — A damaged updater JSON state is archived to `state.json.bad` and releases continue from an empty state. Red/green regression, replacement of an older archive and full gate passed.
- [x] **D72** — Spool offers never evict material less than 15 minutes old; insufficient capacity returns `spool_full`. Red/green fresh/old eviction tests, server race and full gate passed.
- [x] **D50** — Server online threshold follows `TP_POLL_HOLD + 40 s` (minimum 60 s), as decided in P-23. Four red/green boundary assertions, server Go race and full gate passed.
- [x] **D73v** — (Claude) ruler kept inside the viewfinder, one `m:ss` time format on the phone, timer tiles say "Tahtada geri sayım"; checked at 390 px.
- [x] **2.5** — Phone Send: file/photo pickers, signed metadata upload ticket and progress, lesson content controls, and session-only last-10 Bag. The web-address button awaits the separate 2.7 LinkSheet card. Red/green tests, phone build and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D101** — The ten-file notice stays its full 4 s even when the batch finishes sooner; a new batch never shows the old notice (audit 2026-11-03-15). Visual checked by Claude in the phone demo at 320/390 px (notice 4 s, then gone).
- [x] **D102** — Remove the embedded C2PA manifests from all 66 image assets with `scripts/strip-c2pa.mjs` and add the ADR 0015 guard (audit 2026-11-03-16; user allowed the protected files for this card). Visual approved by Claude (phone 390 px, release page), 2026-11-04.
- [x] **D103v** — (Claude) the ten-file notice keeps the default blue status ink and no check icon, even after a fast batch; checked at 320/390 px.
- [x] **2.4v** — (Claude) Content scene look with painted art, Kalem method (DESIGN §7.8 as built, 2026-11-06). Shipped on the user's decision after 7 Kalem audit rounds (2,30 → 3,18 of 5; pass line 4,3 not reached). **[~] Physical board check and further polish in [C] 2.4w.**
- [x] **2.5v** — (Claude) send tiles, handwritten status, the chosen file as a torn sheet with a type badge, Bag rows fixed (names no longer break letter by letter) and the disabled web-address button hidden; checked at 320/390 px.
- [x] **D76v** — (Claude) the phone paper has no red margin line any more (user 2026-11-01); content column 20 px on both sides, pairing steps and the scan picture re-laid; checked at 390 px.
- [x] **D77v** — (Claude) developer credit is a self-writing "Taylan Soylu" signature instead of the "Geliştiren" label and the big GIF (user 2026-11-01), on the phone and the board QR view; checked at 390 px.
- [x] **D74** — Phone send preparing, dedup 100%, offline board wait, accessible page/zoom labels and Bag sentAt delivered. Two red/green regressions, 56 phone tests, typecheck and full gate passed. **[~] Visual check pending (Claude).**
- [x] **D75** — Gate: one exact approved browser opener in `link.rs` is permitted; other files, duplicate openers and system viewers stay blocked. Three required scratch cases, four audit checks, JS syntax checks and full gate passed.
- [x] **2.7** — Confirmed phone web addresses open in the board's system browser through a strictly validated Tauri command. Four red/green URL tests, two Rust tests, 60 phone tests, both Rust configurations and full gate passed. **[~] Visual (Claude) and physical ETAP browser checks pending.**
- [x] **2.6** — Android share target: an optional installed Chrome app receives files and URLs from the Android Share menu, confirms them, and uses the existing 2.5/2.7 sending flow; a no-cache service worker and fallback POST route are in place. Four red/green inbox tests, two server acceptance tests, phone production build and full gate passed. **[~] 390 px visual review (Claude) and actual Android/ETAP 23 field verification pending.**
- [x] **D76** — Every signed board request carries a random nonce; the per-second signing wait is removed (P-25, P-26 decided 2026-11-01).
- [x] **D83** — Share target: a shared file that cannot be read or saved still redirects into the app. **[~] Visual check pending (Claude); existing 2.6 Android field check remains pending.**
- [x] **D84** — Context script prints the card first and omits finished queue lines, so the 60 000-character brief never cuts the card.
- [x] **D85** — Each share attempt carries a time stamp; the app accepts only a record with the matching stamp (P-28 decided). **[~] Visual check pending (Claude); existing 2.6 Android field check remains pending.**
- [x] **D86** — The daemon waits for its status writer before Run returns (flaky Windows test).
- [x] **D77** — Web-address sheet: a real focused field, one primary action, send buttons hidden while open.
- [x] **D78** — Live tab: the sent file as a notebook sheet and the last three files as one-touch sheets; names without extension.
- [x] **D79** — Tools tab: attention switch with visible state, one timer row, accessible tab bar.
- [x] **D82v** — (Claude) Phone looks of D77–D79: address field, sending sheet, recent sheets, attention switch, minute row (audit 2026-11-01-10).
- [x] **D80** — Board QR: a shrinking line replaces the "Yeni kod" countdown. Look approved with D82w (Claude, 2026-11-02).
- [x] **D88** — Release notes start with the one file to install on the board; the page links straight to that board package (user, 2026-11-01). Implemented by Claude at the user's request (P-30). Page link checked live (audit 2026-11-01-11).
- [x] **D93** — (Claude, user request) Board package points at the live server (placeholder URLs shipped before), working autostart/menu entry, one menu entry, default board name; the QR view always has a close button (user decision).
- [x] **D92** — (Claude, user request) The board package replaces the old field app (`Conflicts`/`Replaces: tahta-pilot-sahne`); before, the Pardus Package Installer stopped with "Bağlantı Hatası!" on the field-test board.
- [x] **D91** — Every release deletes the older ones itself: the release list always holds only the newest five (user rule, 2026-11-01). Live: releases hold exactly v0.171–v0.175 (Claude, 2026-11-02).
- [x] **D96** — The media self-test reports GStreamer's real cause (`Missing decoder: …`), not its last summary line (audit 2026-11-02-13). Classroom board 0.216 self-test passed media (2026-11-04), so no error detail to show; accepted.
- [x] **D97** — `StartLimitIntervalSec=0` in both updater services, so a burst of update signals never switches off instant updates (VPS path unit stood failed since 31 Oct). VPS unit reinstalled 2026-11-02; the classroom board updated itself from 0.190 to 0.216 (seen 2026-11-04); accepted.
- [x] **D90** — The board release carries only the deb and its two signature files. VPS updater reinstalled from D89 on 2026-11-02 (User queue "D89 VPS" done). **[~] CI, three live board release assets and VPS /healthz pending (Claude).**
- [x] **D81** — Pairing name screen: two one-touch name suggestions and an example in the field. Look approved with D82w (Claude, 2026-11-02); 2.x phone field checks remain.
- [x] **D82w** — (Claude) Cosmetic audit look pass on the board and pairing screens; looks of D80 and D81. **[~] 2026-12-14: the handle menu could not be opened from the lab (press → D110) and the collapsed handle is too large (→ [C] H1.1); 4 m legibility of the scenes is fine apart from the timer colon (→ T1).**
- [x] **1.31** — Lab server: token-protected developer API, lab commands on the signed poll, results, full and live shots (4 MiB route only), lab intent acks, 24 h / 30 day retention. Implemented by Claude at the user's request (P-29). Race, Linux vet and full gate passed. **Live since TP_LAB_TOKEN was set; field 2026-12-14 used every command; accepted (silent spells → D109).**
- [x] **D87** — Lab state route returns the whole board state (patches applied, sync on a gap); finished lab waiters are released.
- [x] **D95** — The board package build keeps its downloads and compile cache between releases (`actions/cache`), so a release no longer downloads everything again (user, 2026-11-02). Live: 0.174 build 8 min 24 s, cache saved; 0.175 cache restored, build 2 min 34 s (Claude, accepted).
- [x] **D94** — Board self-test: vault chmod under the daemon umask, a missing first system update is not a failure, the media check reports GStreamer's error (classroom board 0.172 reported media, vault, stage, system). Classroom board 0.216 self-test (2026-11-04 06:32 UTC): every check passed; accepted.
- [x] **1.32** — Lab on the board daemon: info, logs, live schedule, shot upload (P-31 decided: Linux disk helper file allowed). P-32 decided: `commit` from `build.json`. **Field 2026-12-14: info, logs, selftest, shot, live and reload work on board 0.221; two spells of unanswered commands before and after a daemon restart go to D109; accepted.**
- [x] **D89** — VPS updater takes the server and web files from the new public repository bingoweb/tahtapilot-sunucu; CI publishes them there first (transition). The repository exists since 2026-11-02 (User queue "D89 setup" done). Live: CI green, server release v0.175 holds both files, VPS updater reinstalled (Claude, 2026-11-02).
- [x] **1.33** — Lab in the shell: full-screen capture, press, reload, console forwarding. **Field 2026-12-14: full and live capture, reload and console forwarding work; `press` of handle targets answers `not_found` (→ D110); accepted apart from that.**
- [x] **1.34** — tp-lab command-line lab and ready scenarios with a Turkish report.
- [x] **1.35** — Lab page at /lab (plain markup). **[~] Visual check pending (Claude).**
- [x] **1.35v** — (Claude) Lab page look: painted service bench (DESIGN §7.11, 2026-11-06). Shipped with 2.4v after 7 Kalem rounds (2,25 → 2,4–2,7 of 5). **[~] Polish continues in [C] 1.35w.**
- [x] **1.14** — End-to-end and load test (P-25 decided). Amended 2026-11-01 (P-25): after D76, two runs, healthy p95 < 300 ms, faulty p95 < 2000 ms.
- [x] **2.8** — Sending never asks the teacher to try again: automatic retries, screen kept awake, data question above 50 MiB. **[~] Visual review pending (Claude).**
- [x] **2.9** — Several files in one go: picker and Android Paylaş take up to 10 files, sent in order, board ends on the first, phone moves between them. **[~] Visual and physical field review pending (Claude).**
- [x] **2.10** — "Kopyaladığını gönder": a copied photo or link is sent with one touch (iPhone path). **[~] Visual and physical field review pending (Claude).**
- [x] **D100** — Video and audio play on the board from a blob URL (WebKitGTK cannot play the asset: scheme; reproduced in the ETAP image); the package depends on gstreamer1.0-tools for the media self-test (classroom board 0.190: media and stage failed). Board 0.216 self-test passed media and stage (2026-11-04). **[~] A video sent from a phone playing on the physical board remains (2.8–2.10 field).**
- [x] **D98** — The load test's latency limits run without `-race` in their own CI step; the duplicate race step goes (CI run 41588331271 was red by chance: healthy p95 401 ms on the shared runner).
- [x] **D99** — More than ten files start sending at once; the limit line shows for 4 s on top (today the phone waits 4 s first). **[~] Visual check pending (Claude).**
- [x] **2.9v** — (Claude) Look of batch, retry and paste (2026-11-03, DESIGN §7.3 "as built"). **[~] Retry and real batch states on a physical phone pending (Claude).**
- [x] **D104** — Lab: switching boards clears the previous result; self-test names in Turkish; the C2PA guard also covers WebP and JPEG. Code matches the card; switching boards clears result and stamp (Claude, audit 21).
- [x] **D105** — Audio and video show elapsed and total time and a progress line on the board (user, 2026-11-06); plain markup. Look built in [C] D105v (audit 21). Released in 0.220 together with [C] 2.4w.1 (marker nib on the line), 2026-11-06.
- [x] **D105v** — (Claude) Progress line look: torn paper strip at the bottom centre, blue marker line (250 ms linear), 34u time; for video in the band under the picture, clear of the tray. Checked while playing (12 frames each).
- [x] **2.4w.1** — (Claude) First 2.4w polish: the progress line ends in a marker nib; carried D105v into release 0.220.
- [x] **M1** — Go 1.27.4, Node 26.13.1, pnpm 12.21.0 and ES2024 pins applied; Linux vet, typecheck, modern-tara and full gate passed. GitHub CI succeeded (run 45456602621).
- [x] **P-35** — Decided 2026-12-06 (option 1): AGENTS.md DELIVERY EVIDENCE shows bare HTTPS URLs in `vendorSources`.
- [x] **P-38** — Decided 2026-12-06 (option 1): D106 below repairs the red baseline (first red run 45460591980, M2, 2026-11-24; 45482627662 was the 2026-11-25 baseline run with the same 26 findings).
- [x] **M2** — Rust 1.100.0, edition 2024 and clippy pedantic in the board shell; Windows acceptance passed. Ubuntu CI failed on 26 Linux-only Clippy findings; reported to Claude under decision 3.
- [x] **M10** — All 12 CI action references pinned to the five prescribed release commits; both duplicate pnpm version inputs removed; YAML, modern-tara and full gate passed. All five pinned actions ran successfully; Ubuntu gate failed on the same 26 M2 Linux Clippy findings, reported to Claude.
- [x] **M3** — The full gate and CI stop on old constructs in changed lines (`modern-tara` 0.6.0 and its Action); fast and full gates passed with the new scan, JSON report verified, zero findings. GitHub modern-tara step succeeded; full Ubuntu gate failed on the same 26 M2 Linux Clippy findings.
- [x] **D106** — All 26 Linux Clippy findings addressed; `cookie` 0.18.3 and the exact P-39 three-line lockfile change applied. Windows Clippy, full gate, Ubuntu CI and signed release passed (49274359836, EXIT:0).
- [x] **D107** — Wrangler range `^4.171.0` resolves to 4.173.1 and Miniflare 5.20261208.1 with `ws` 8.23.1; no vulnerable 8.21.0 remains. Typecheck, full gate and GitHub push CI 49279102798 passed. The unrelated manual run failure was addressed separately by Claude (49e85fb; both replacement runs green).
- [x] **D108** — (Claude) CI's changed-line scan pins modern-tara v0.9.1 (`e61d111…`); shipped by Claude on 2026-12-09 instead of the agent, so the card is closed.
- [x] **T1** — (Claude) Timer colon no longer runs into the zero: digit cell 0.72em (widest figure "0" is 0.682em of ink at weight 800), colon without negative margin (field 2026-12-14); CI pins modern-tara v0.10.0 in the same commit. **[~] Board check after the next release (Claude, lab).**
- [x] **D109** — Safe failure reasons, bounded fixed Linux journal command, per-board open poll counts and CLI deadline message; all targeted tests, Linux vet, modern scan, full gate and GitHub CI 49286697851 passed. **[~] Classroom board diagnostics (Claude).**
- [x] **D110** — Lab press and reload listeners ignore events for the other window; content scenario waits for video media and starts playback before its shot. Seven new tests passed, TypeScript, full gate and GitHub CI 49289637826 passed. **[~] Classroom board scenarios (Claude).**
- [x] **D111** — Daemon status write failures retry after 100 ms with one warning per failure run. Red-to-green retry test, 20 Windows race-test repetitions, Linux vet, full gate and GitHub CI 49292918955 passed.
- [x] **D112** — Seven-day SQLite field measurements and token-protected 1–168-hour summaries; nearest-rank statistics, CLI Turkish block and raw JSON. Targeted tests, migrations, Linux vet, full gate and GitHub CI 49302371070 passed. **[~] Classroom field summary (Claude).**
- [x] **D113** — Repeat blocks judge minPass, until checks maxMs and the last material ID; unique generated or padded fixtures and Turkish p50/p95 summary. All lab tests, full gate and GitHub CI 49306820407 passed. **[~] Classroom Kapı 2 item 1 measurement (Claude).**
- [x] **D114** — Linux-only info health reports daemon and shell RSS, oldest shell uptime, vault size/count and open FDs; missing values omitted. Windows info test, Linux vet, full gate and GitHub CI 49309950450 passed (including Linux fixture test). **[~] Classroom health readings (Claude).**
- [x] **D115** — Screen blank/freeze/show, optional overlay schema and strict snapshot parsing, frozen scene and live phone preview, automatic clearing on control end, handle and lab targets. Targeted tests, full gate and GitHub CI 49316950588 passed. **[~] Classroom and visual verification (Claude).**
- [x] **D116** — Recent file metadata persists locally for up to seven days and ten entries, scoped by board name; restored files reopen without uploading, expired entries are removed with feedback. All 134 controller tests and full gate passed. **[~] Phone demo reload and reopen (Claude).**
- [?] **D124** — Claude bekleniyor: P-40. Security pins: Go 1.27.5, Node 26.15.0, pnpm 12.29.0, Rust 1.100.1 in go.mod, package.json, CI and the package build (user: head of the queue).
- [?] **5.1** — Claude bekleniyor: P-41. Measure the classroom board's desktop through the lab (`tp-lab probe`): default programs, notifications, D-Bus, power rights, audio, window manager, XTEST (ADR 0019, Faz 5; the user approved starting Faz 5 on 2026-12-14, so this card is not stopped by a phase gate).
- [x] **D136** — (Claude) Lab fixes: `handle.screen-show` in the shell's `LAB_TARGETS` with a test that keeps the three target lists equal, the lab state document's `rev` follows its envelopes, the shell `hello` frame reports the screen as `WxH@dpr`. Red/green tests and full gate passed. **[~] `press handle.screen-show` and `info` → `screen` on the classroom board after the release (Claude, lab).**
- [x] **D115v** — (Claude) Phone look of D115 and D116: Karart/Dondur as a notebook row (the active one inked, reading "Ekranı aç"), the screen state as a yellow note on the preview (blank also darkens it), "Son gönderilenler" with "Bugün / Dün / 8 Ara" before the time, paper-coloured manifest and `theme-color`. Red/green tests, phone demo at 320/390 px and full gate passed. **[~] Real phone (Claude).**
- [–] **D126** — Blank screen covers the taskbar and opens on a tap; frozen board shows only "Ekranı aç" (user decision 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **D125** — Field events are buffered (newest 4096) without database I/O, flushed transactionally every second, on lab reads and at writer shutdown; drop and failure warnings retained. Targeted field tests, server race tests and full gate passed.
- [–] **D117** — Class list kept only on the board and a fair picker from the phone. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D118** — Teams with scores from the phone; members split on the board. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D119** — Break screen at the break bell (off until the school's bell times are in the theme). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D120** — Classroom sounds from the phone (logic and placeholder; sounds in [C] F3v). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **F3v** — (Claude) Look, motion and sounds of D115/D126, D117–D120 (Kalem): blank/freeze (the tap-to-open black layer and the frozen board's single "Ekranı aç"), picker, class list editor, teams, break screen, the four classroom sounds. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D121** — Document camera: live frames from the phone's camera to the board (ADR 0017). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D122** — Drawing over the open page from the phone (ADR 0018). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D121v** — (Claude) Look of the camera view and the drawing pad on the phone and of both on the board. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [ ] **D123** — The lab page lists each board's phones and removes a single phone (Faz 4.3).
- [ ] **D127** — Security headers on every server response; a strict Content-Security-Policy on the HTML pages.
- [ ] **D128** — JavaScript tool updates: Vite 8.4, Vitest 5.1, plugin-react 6.3, type packages, fontsource and uqr.
- [–] **D129** — Go modules (websocket, sqlite, x/sys) and Tauri 2.13 updates. **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [ ] **D130** — `govulncheck` joins the gate after `go vet`.
- [–] **D131** — pdf.js 6.5 (board check of the new renderer worker in the user queue). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [ ] **D132** — Lighter phone page: a Turkish subset of Playpen Sans and a WebP logo.
- [–] **D133** — Page jump from the phone (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D134** — Pan the open page from the phone (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **D135** — The board's own recently opened list (user request 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **N1v** — (Claude) Look of the page sheet, the pan pad and the board's recent view. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **4.4** — (Claude) One-page teacher guide with screenshots (`docs/OGRETMEN-REHBERI.md`), after D123 and N1v. **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [–] **M4** — Modern constructs in `apps/kumanda/src` (P-36: vendor prefixes and falsy `||` fallbacks stay; modern-tara 0.7.1 rates them `low`, no waivers). **Held by ADR 0019 (2026-12-14): rewritten for Faz 5 before anyone works on it; do not implement.**
- [–] **M5** — Modern constructs in `apps/sahne/src`. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [ ] **M6** — Modern constructs in `packages/`, `scripts/` and `packaging/`.
- [–] **M7** — Modern Go constructs in `internal/board` (P-37 decided: `go fix` one analyzer per call). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [ ] **M8** — Modern Go constructs in `internal/server`.
- [ ] **M9** — Modern Go constructs in `cmd/` and the other `internal/` packages.
- [C] **5.2** — (Claude) Rust board workspace: Cargo workspace for the board binaries, shared protocol and signing crates proven against the Go test vectors and `contracts/fixtures`, gate and CI steps (ADR 0019, Faz 5). Faz 5 cards 5.3+ follow from 5.1's measurements.
- [–] **2.4w** — (Claude) Polish of the content scene until the Kalem audit passes (open: originality / signature motion, painted page mat). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [C] **1.35w** — (Claude) Polish of the lab page until the Kalem audit passes.
- [–] **H1.1** — (Claude) On the physical board the collapsed handle is a pale square of about 200 × 195 px at the right edge (y ≈ 594), not 28 × 120, and takes the clicks under it (field 2026-12-14); reproduce the window's minimum size in the ETAP 23 image and fix it. **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [–] **1.12w** — (Claude) Attention and timer scenes get the painted frame and tray of 2.4v (today a flat tray and grey smudges); also: the "Tahtaya geldi" sticker covers landscape slides for a few seconds, "Sayfa n / m" sits on the slide's corner, and the timer ruler shows 1–4 for a 60-second timer (field 2026-12-14). **Dropped by the user's decision of 2026-12-14 (ADR 0019: files open in Pardus programs, TahtaPilot draws no board screen, classroom tools leave the product); do not implement.**
- [x] **H1** — (Claude, user request 2026-11-12) Slim board handle (28 × 120, 60 % opacity at rest), hidden while another app is full screen (Rust X11 read-only watcher, ADR 0016) and for 15 min via "Tutamacı 15 dakika gizle". **[~] Field 2026-12-14 (lab shots): the collapsed handle is about 200 × 195 px on the board → [C] H1.1; full-screen hiding not yet checked.**
- ⛔ **Kapı 1** — first school delivery (connection + content sending); the next phase does not start without the user's approval.

## Kullanıcı kuyruğu (ajan yapamaz; ajan hazırlar ve hatırlatır)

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

### 2026-12-09 — modern-tara 0.9.1, D108 shipped by Claude
- CI's step "Modern constructs on changed lines" now pins `bingoweb/modern-tara@e61d11184f2fa0f916b7f56e1d8f087cad6a1f16 # v0.9.1` (the commit of tag v0.9.1). Only the newest five modern-tara releases stay published, so v0.7.0 would disappear with the next release and stop this step; D108 (0.8.0) is closed instead of taken by the agent. Before the change, a 0.9.1 scan of `HEAD~10..HEAD` passed and M4's step-1 scan still shows one `high` `||` finding (`send/Send.tsx:82`) and the vendor prefix `low`, so M4 stands as written. Full gate `node scripts/check.mjs`: `Hepsi geçti.` (exit 0, `var/D108-gate.log`). Review (hakem, Opus, xhigh): this entry was asked for. CI stays red on D106's clippy findings until that card is done; the scan step runs before the full gate.

### 2026-12-08 — Red CI and audit tags checked (Claude)
- The four CI runs of 2026-12-06 (47655784100, 47659105230, 47664842552, 47687482899) fail only in `cargo clippy (apps/sahne)`, on the same 26 `cfg(unix)` findings D106 lists; `apps/` is unchanged since a149816, so D106's line numbers still hold. No new card. Open Dependabot alerts: #14 `cookie` (D106) and #15 `ws` (D107).
- Tags: the newest, `audit/2026-11-06-01`, is on both remotes. The `Card: AUDIT` commits since then are card and decision commits, not audits, so no past tag is added: one would drop M1, M2, M10 and M3 from the next audit's range. Audit 22 closed without a tag; AUDIT.md §0 and §5 now say when and how the tag is made and checked, and §1 step 4 reads the gate logs and CI instead of rerunning the gate.

### 2026-12-06 — modern-tara 0.7.1 replaces the P-36 waivers, D108 (Claude)
- modern-tara 0.7.1 (tag commit 9abf169) rates `prefer-nullish-coalescing` `high` only where `??` keeps the behaviour; vendor prefixes were already `low` since 0.7.0 (0.6.0, which the agent ran, had no vendor check). Claude measured 0.7.1 on `apps/kumanda/src`, `apps/sahne/src` and M6's folders: no `high` finding needs a waiver. M4 decision 4 now keeps prefixes and falsy `||` without `modern-tara.toml`, M4 Needs asks for D108 and the local binary 0.7.1 (installed on this PC), M5 and M6 drop their waiver paths. New card D108 moves CI's SHA pin to v0.7.1. Rehearsed with prova.

### 2026-12-06 — Proposals P-35 to P-38, D106 and D107 (Claude)
- P-38: CI has been red since run 45460591980 (M2, 2026-11-24) on 26 Linux-only Clippy findings in the shell's `cfg(unix)` code; new card D106 fixes them by method (PoisonError::into_inner, let chains, references for the two internal helpers, the existing `#[expect]` on the two Tauri commands) and bumps `cookie` to 0.18.3 (Dependabot #14) in the same release; CI is its Linux check, since this PC has no Linux toolchain. P-37: the "applied 34 of 35 fixes" with nothing written is Go issue golang/go#77482 (all fixes of a package are discarded on a conflict); M7 now runs `go fix` one analyzer per call. P-36: no shipped iOS Safari has unprefixed `user-select`, so modern-tara misclassifies it; M4 adds `modern-tara.toml` waivers for vendor prefixes and for `||` with falsy primitive operands until a modern-tara release rates them low (fix tracked in modern-tara). P-35: AGENTS.md evidence example now uses bare HTTPS URLs. D107 moves wrangler to 4.171.0, whose miniflare pins `ws` 8.23.1 (Dependabot #15, dev tooling only). The processed CI lines in "Claude için bulgular" were removed (all are the same 26 findings, now D106). Rehearsed with prova.

### 2026-12-06 — modern-tara 0.7.0 (Claude)
- CI's step "Modern constructs on changed lines" now pins `bingoweb/modern-tara@d8410f8b928ab7384895a8eea2835f92d76ca5d9 # v0.7.0` (the commit of tag v0.7.0, like the other SHA-pinned actions of M10); since 0.7.0 the action also checks that the release was built from that commit. No `--stacks` anywhere, so 0.7.0's new exit 2 for a left-out stack cannot occur; M7's scan names only `.go` files. M7 Needs now asks for 0.7.0. Review (hakem): the tag pin became a SHA pin.

### 2026-11-24 — P-37 (M7 waiting)
- Proposal-only changed-line modern-tara gate passed with zero findings; full gate passed all nine stages including go test -race and Clippy, ending `Hepsi geçti.` (exit 0). This is baseline verification, not M7 acceptance.
- M7 prerequisites M1/M3 and modern-tara 0.6.0 confirmed. Initial scan: 35 high-confidence modern findings across 57 Go files (expected exit 1). The literal Windows go fix command exited 1: `fix.exe: applied 34 of 35 fixes; 19 files updated. (Re-run the command to apply more.)`. Git diff and status confirmed no persisted Go changes; no second go fix invocation, Linux pass or card acceptance attempted under the explicit stop rule. P-37 records the exact blocker and evidence.

### 2026-11-24 — M6 (waiting)
- M6 requires M5 done; M5 is waiting on M4/P-36. Marked M6 waiting (M5) exactly as directed; no source or test changes. M7 is the next open card.
- Baseline fast gate and all nine full gate stages passed, `Hepsi geçti.` (exit 0); modern-tara reported zero findings. M5 GitHub scan action passed; full Ubuntu gate failed on the same 26 Linux Clippy findings, verified and recorded above.

### 2026-11-24 — M5 (waiting)
- M5 explicitly requires M4 done. M4 is waiting for Claude's P-36 decision; marked M5 waiting (M4) as prescribed and stopped. No application source or test changes.
- Baseline fast gate and all nine full gate stages passed, `Hepsi geçti.` (exit 0); modern-tara reported zero findings. P-36 GitHub modern-tara succeeded but the full CI failed; log retrieval network errors recorded above.

### 2026-11-24 — P-36 (M4)
- Baseline fast gate passed. Required all-lines M4 scan exited 1: 117 modern high (72 JS, 45 CSS), 28 modern low, 4 baseline high; card's stated 347 differs from the current report. No application changes.
- MDN Context7 and official browser compatibility data confirm the iOS Safari user-select prefix requirement; modern-tara flags the exact declaration at app.css:141 as obsolete. Recorded P-36 to resolve the conflicting requirements and preserve existing text-selection and fallback behavior. M4 is blocked pending Claude; no waiver or bypass applied.
- M3 GitHub scan action passed, but the full Ubuntu gate failed on the same 26 Linux Clippy findings. Exact failure and run link recorded above.
- Proposal-only full gate: all nine stages passed, modern-tara reported zero findings, `Hepsi geçti.` (exit 0).

### 2026-11-24 — M3
- Added the prescribed modern-tara executable discovery, changed-line scan, stderr summary and JSON report to both local gate modes; missing tool or nonzero scan status fails the local gate. The CI action takes responsibility for scanning there, with full checkout history and the exact v0.6.0 step before the full gate.
- Before implementation the baseline fast gate passed without a modern-tara step; after implementation the fast gate and all nine full gate stages passed with `modern-tara: gate passed`, zero findings and `Hepsi geçti.` Verified valid var/modern-tara.json and that it is not tracked. YAML validation passed.
- M10 CI ran all five upgraded actions successfully, but failed on the same 26 M2 Linux-only Clippy findings; recorded the failure and link above, without changing Rust code. M3 CI confirmation and attestation verification remain for the next audit.
- Self-review: no UI changes; prescribed Turkish gate messages retained, no scan bypass added, JSON kept out of console output, release jobs unchanged.

### 2026-11-24 — M10
- Verified all five tag-to-commit mappings against the GitHub API; updated exactly 12 uses references in gate, release and release-page to their prescribed full SHA and version comment. Both pnpm steps now read packageManager; retained all other inputs, cache paths, keys and run steps.
- Claude's verified facts: Node 24 actions require runner 2.327.1 or newer; ubuntu-24.04 supports it. Checkout v7 fork restrictions do not apply to the workflow triggers; credentials are stored under RUNNER_TEMP. Explicit pnpm cache remains; setup-go's go.mod-based cache key means a cold first run is expected.
- YAML validator passed, search verified 12 exact pins and zero duplicate pnpm version inputs; modern-tara 0.6.0 exited 0 (no applicable code stack); full gate passed all eight stages, `Hepsi geçti.` No application changes or new release from this CI-only card.
- M2 Ubuntu CI failed on 26 Linux-only Clippy findings; recorded exact messages and locations above for Claude per decision 3. M10 CI awaits confirmation.

### 2026-11-24 — M2
- Cargo 1.100.0 verified; `cargo fix --edition --allow-dirty --all-features` exited 0. Set edition 2024, rust-version 1.100, pedantic warnings; updated CI, Debian packaging and full gate to the prescribed toolchain and Clippy command.
- Modernised the Windows lint findings: bounded integer conversions, slice arrays, explicit unit patterns and test iterator; preserved Tauri command signatures with item-level lint expectations. Scoped Unix-only code and dependencies to Unix (pure helpers remain covered by Windows tests), eliminating the two unused-dependency warnings without changing their versions. No Cargo.lock changes.
- Windows all-target/all-feature Clippy exited 0 without warnings; cargo build exited 0; 15/15 Rust unit tests passed; modern-tara 0.6.0 found zero issues; all eight full gate stages passed, `Hepsi geçti.` Linux-only CI findings, if any, are reserved for Claude per M2. Debian release build will use Rust 1.100.0 on the next tag.
- Self-review: no UI or Turkish string changes; IPC lock handling unchanged; same command signatures, bounds, tests and security checks. GitHub Ubuntu acceptance pending.

### 2026-11-24 — P-35
- M1 commit 7396863 passed the full local gate; origin push refused twice: `TALVORA_DELIVERY_GATE_BLOCKED: Context7 evidence vendorSources must be 0–12 HTTPS URLs.`
- Preserve M1 under the P-34 precedent; the actually verified Go reference is now a bare HTTPS URL, with no source or code changes. Requested correction of the AGENTS.md example.

### 2026-11-24 — M1
- Applied the literal Go, Node, pnpm and ES2024 pins to the named configuration and documentation files. Go 1.27.4 verified; `go mod tidy` exited 0 with no go.sum changes.
- Supporting change: pnpm 12.21.0 generated its package manager dependency lock document in `pnpm-lock.yaml` when running typecheck; retained it for the new packageManager pin and frozen installs.
- Linux amd64 `go vet ./...` and workspace typecheck exited 0; modern-tara 0.6.0 exited 0, zero findings. Full gate passed all eight stages, including Go race tests, Vitest and cargo check: `Hepsi geçti.` GitHub CI confirmation pending.
- Self-review: configuration only; no visible, usability or Turkish UI changes. Correctness: versions and typechecks verified; no security mechanisms changed.

### 2026-11-24 — modern gate cards for modern-tara 0.6.0 (Claude)
- M3 rewritten for `modern-tara` 0.6.0: the full gate's scan step fails when the tool is missing (no false green since 0.5.0), its JSON report goes to `var/modern-tara.json`, it is skipped only inside GitHub Actions, where the job's new step runs the Action `bingoweb/modern-tara@v0.6.0` after a full-history checkout. New version card M10 moves the five CI actions to their newest releases pinned by commit (checkout 7.0.1, setup-go 7.1.0, setup-node 7.1.0, pnpm/action-setup 6.1.1, cache 6.1.0) and takes the pnpm version from `packageManager`; it sits after M2 and before M3 (user, 2026-11-23: "Mevcut sıra kalsın"). AGENTS.md gains MODERN CODE (scan before each commit), the scan in CONTINUE PROTOCOL step 6, §6 1b, a §7 line and the Fast gate fallback; CODEX-PROMPT names the scan; M1 and M2 name their AGENTS.md lines by anchor. Rehearsed until FINE.

### 2026-11-22 — Go cleanup cards (Claude)
- `modern-tara` 0.3.0 scans Go with Go's own `go fix` modernizers (gated by the `go` line, Linux-only files through a `GOOS=linux` pass). On this repository it finds 69 Go findings in 41 files (67 high, 2 low), none that needs a newer Go. M7–M9 apply them with `go fix` itself, folder by folder (`internal/board` 35, `internal/server` 18, the rest 14). M3's CI action moves to the v0.3.0 tag. Rehearsed until FINE.

### 2026-11-22 — modern gate and cleanup cards (Claude)
- M3: `scripts/check.mjs` runs `modern-tara` (published at `bingoweb/modern-tara`, v0.2.0) on changed lines and stops only on high-confidence `modern` findings; CI uses the pinned action. M4–M6: folder-by-folder cleanup of 783 findings (kumanda 347, sahne 310, packages and scripts about 100), mostly logical CSS properties and modern colour notation, by hand, with no visible change (Claude checks screenshots). Go cleanup follows once the tool scans Go. All rehearsed until FINE; they wait for Makine-Bakimi G10 (the tool on this PC) and M1.

### 2026-11-22 — modern toolchain cards (Claude)
- New section "Modern toolchain and code" in ROADMAP with M1 (Go 1.27.4, Node 26.13.1, pnpm 12.21.0, ES2024 target, `engines` and `packageManager`) and M2 (Rust 1.100.0, edition 2024, clippy pedantic, clippy in the gate). Both need Go back on the PC (Makine-Bakimi G9: Go was removed on 2026-11-22 on Claude's wrong premise) and stop with `[?] … bekleniyor` until then. Go stays the host stack (user, 2026-11-22). Next: the modern gate card (M3) after `modern-tara` is published, then folder cleanup cards. Rehearsed; queued before the open `[C]` lines so they do not wait behind them. The same day Claude merged `754bf1d` (the H1 handle fix below), which had reached GitHub only, so both remotes carry one history again (`a3ed681`); M2 lists its `fullscreen.rs`.

### 2026-11-12 — [C] H1 slim handle, full-screen hide (Claude)
- User: the right-edge handle was too big, could not be closed or shrunk, and stayed over full-screen apps; asked Claude to fix it directly.
- `fullscreen.rs`: 700 ms read-only X11 probe (_NET_ACTIVE_WINDOW → _NET_WM_STATE_FULLSCREEN or covers the root; desktop/dock never; own PID keeps the last answer) → `tp://fullscreen` to "handle"; `tp://fullscreen-request` on mount. ADR 0016 widens the x11rb scope.
- HandleWindow: `handleVisible()` (windowBehavior.ts) hides the closed handle in full screen, closes an open menu, and hides it 15 min from the new menu item; collapsed size 28 × 120, CSS slim tab.
- Verified: 6 Rust unit tests; live probe on Xvfb with a fake WM (covering window → true, 800×600 → false, FULLSCREEN state → true, DESKTOP type → false); vitest (3 new) and full gate. Pushed to GitHub only (local Gitea not reachable from this session).

### 2026-11-09 — glib recheck (Claude)
- Dependabot #1 (`glib` 0.18.5, GHSA-wrw7-89jp-8q8g) rechecked at the user's request: P-9 stands (see its 2026-11-09 update). Nothing in TahtaPilot or its 19-crate Tauri/GTK chain calls `VariantStrIter`; the newest Tauri 2.12.5 / wry 0.57.1 / tao 0.37.2 still pin `gtk` 0.18 and `webkit2gtk` 2.0.2, so no update fixes it yet. Recheck trigger: wry/tao on `gtk` ^0.19 (that line already uses the patched `glib` 0.22).
- User decision ("Kapat"): the alert is dismissed on GitHub as `not_used` (2026-11-09). The recheck now lives only in P-9, since GitHub will not remind us any more.

### 2026-11-06 — Audit 22 (Claude)
- No commits since c5cc6f6; CI green; agent queue empty; no proposals; no agent findings. Server /healthz 0.220.
- Board 063a03a2 offline since 2026-11-05 11:33 UTC on 0.216 (last self-test clean); it will take 0.217–0.220 when switched on. Open Dependabot alerts: only #1 glib (P-9, recheck before Kapı 1).

### 2026-11-06 — Audit 21 (Claude)
- Range 88f8b81..6cbbba8: D104, D105, P-33, P-34 (ChatGPT). Both cards applied literally (selftestNames, checkNames, guard regex, mediaProgress, media events, markup); Turkish commits, one `Card:`.
- D105 shipped plain markup on the board → Claude built [C] D105v at once (checked while playing audio and video).
- P-33 decided: GitHub errors/warnings are always reported as dated findings (AGENTS.md REPORTING item 6, user rule); repeats of P-9 name P-9. P-34 decided: proposal-only commits record one real lookup (AGENTS.md DELIVERY EVIDENCE). Findings lines processed.

### 2026-11-06 — P-33 (agent)
- Reported the user's requirement to notify Claude about every observed GitHub error; current one-medium-vulnerability warning repeated on D104 and D105 pushes.
- The existing glib alert is already handled in decided P-9; P-33 requests a reporting policy, not a duplicate vulnerability fix.
- No code, dependencies, settings or release files changed; no new GitHub Actions failure verified.
- Full gate: `Hepsi geçti.` (`EXIT:0`); no product change or new test required for this proposal.
- Delivery repair: origin push was blocked because proposal-only Context7 evidence had empty libraries; verified the mapped GitHub Actions reference and refreshed evidence without weakening the gate.
- Work contract rejected a second `Card: P-33` commit; the immutable recovery and its exact errors are recorded as separate P-34.

### 2026-11-06 — D105 (agent)
- Change: added prescribed mediaProgress helper, audio/video metadata/time events, accessible progress line and exact Turkish label; no styles added.
- Tests: new media progress test failed first, then content model 7/7 and stage 57/57 passed; typecheck passed.
- Full gate: guards, Go race, contracts, TypeScript, Vitest and Cargo passed; `Hepsi geçti.` and `EXIT:0`. Context7: `/reactjs/react.dev`.
- Self-review — cosmetics: only plain progress markup was added; final styling and visual review await Claude's 2.4w.
- Self-review — usability: unknown duration hides progress; elapsed and total times use the existing scene clock formatter.
- Self-review — Turkish: `Oynatma süresi` copied exactly from the card.
- Self-review — correctness/security: playback, server, phone, timers and CSS unchanged; no physical ETAP validation claimed.

### 2026-11-06 — D104 (agent)
- Change: switching boards clears previous output and feedback; nine self-test names are translated with unknown-name fallback; C2PA guard covers WebP and JPEG.
- Tests: new translation test failed first, then lab 5/5 and phone 124/124 passed; image guard clean (618 files), typecheck passed.
- Full gate: Go race, contracts, TypeScript, Vitest and Cargo passed; `Hepsi geçti.` and `EXIT:0`. Context7: `/vitest-dev/vitest`.
- Self-review — cosmetics: no CSS or class names changed; lab preview visual check remains.
- Self-review — usability: previous board receipt and feedback clear on selection; no DOM check exists for this state.
- Self-review — Turkish: nine prescribed display names copied exactly.
- Self-review — correctness/security: WebP/JPEG added to ADR 0015 scan; no API, polling or token behavior changed.

### 2026-11-06 — [C] 2.4v and 1.35v (Claude, Kalem method)
- User: "tasarımda kalem skilini kullan" (inside D10), then "boyalı sanat ekle", 11-axis audit for TahtaPilot, and after 7 rounds "bu hali yayımla, cilayı sürdür".
- 2.4v: painted board, tray, matte magnets, paper/strip/sticky note/correction slip/index card, gold stickers, marker icons (ChatGPT, magenta keyed, metadata stripped, WebP ~0.3 MB). Kalem rounds A: 2,30 / 2,15 / 2,53 / 2,76 / 2,88 / 3,18 / 3,18.
- 1.35v: painted bench, service tags, paper clip, instant photo, tape, receipts. Rounds B: 2,25 / 2,00 / 2,35 / 2,65 / 2,71 / 2,59 / 2,41 (last round fixed after scoring: overlapping empty-state lines, clip over the name, clipped select, 14 px receipts at 390).
- Logic found by the audits → D104 (lab stale result, Turkish self-test names, WebP/JPEG C2PA guard). Still open for a decision: audio/video progress and the old page lingering during a page turn (both need state).
- Evidence and audit reports: C:Users	aylaKalemprojeler	ahtapilot-24v and tahtapilot-135v.

### 2026-11-06 — Audit 20 (Claude)
- No commits since cb88f8a; CI green; agent queue empty, no open proposals or queue additions. Server `/healthz` 0.216; releases v0.212–v0.216 (five).
- Lab: board 063a03a2 on 0.216, offline since 2026-11-05 11:33 UTC (after school); last self-test (0.216) has no failed check. 1.32/1.33 lab commands and capture still wait for it to be online.
- Open for Claude: `[C] 2.4v`, `[C] 1.35v`, the `[~]` visual and field checks; then Kapı 1 (user approval).

### 2026-11-04 — Audit 19 (Claude)
- No commits since 04eac8d; queue empty, no open proposals. Board 063a03a2 still offline (last seen 11:30 UTC), so 1.32 lab commands still wait.
- D97 queue line cleaned: its old pending note contradicted the acceptance.

### 2026-11-04 — Audit 18 (Claude)
- No commits since audit/2026-11-04-01; CI of a11c8ec green. Queue empty, no open proposals or queue additions.
- Lab: classroom board 063a03a2 updated itself 0.190 → 0.216; its self-test at 2026-11-04 06:32 UTC has no failed check (media, stage, vault, system). D94, D96, D97 and the D100 self-test accepted; phone-video playback moved to the 2.8–2.10 field item.
- Board offline since 11:30 UTC, so 1.32 lab commands (info, logs, shot, live, press, reload) still wait for it to be online.

### 2026-11-04 — Audit 17 (Claude)
- Range audit/2026-11-03-16..5738186: D102 (plus Claude's D103v and audit docs). Card applied literally: script hash equals the reference, all 66 images byte-identical to Claude's verified scratch output, guard block exact. Turkish commit, one `Card:`; CI green; releases 0.215/0.216 published, five kept. Full gate re-run by Claude: `Hepsi geçti.`; phone main JS 457 KB → 91 KB (gzip 50 → 24 KB).
- Visual: phone at 390 px (Canlı, Araçlar) and the public release page: all icons and images render; no c2pa left in the page.
- Context7: agent's candidate `/nodejs/node/v26.0.0` checked and added to docs/CONTEXT7.md.
- User decision: the public releases repository history still held the tagged images → squashed to one commit `TahtaPilot sürüm sayfası` (noreply author) and tags v0.212–v0.216 moved to it; releases and latest download unchanged. Older .deb assets (≤ 0.215) still contain them until they age out of the newest five.

### 2026-11-03 — D102 (agent)
- Change: exact reference script SHA-256 b48bae9ad889ca4f0dc00de8b34d041086369aba765fc91462070c1fe8eafa52; 66 assets stripped, second run 0; guard added.
- Checks: guard clean (594 files), SVG grep empty, phone main JS 91,438 bytes; phone 123/123, assets 65/65, production build and typecheck passed.
- Full gate: Go race, contracts, TypeScript, Vitest and Cargo passed; `Hepsi geçti.` and `EXIT:0`. Context7 map candidate: Node.js 26 → /nodejs/node/v26.0.0.
- Self-review — cosmetics: no layout or styling changed; 390 px and release-page visuals await Claude.
- Self-review — usability: existing icon paths and entry points remain; second strip run was idempotent.
- Self-review — Turkish: no UI strings changed.
- Self-review — correctness/security: script hash matches its reference, all 66 images cleaned and C2PA guard passes; physical visual check remains.

### 2026-11-03 — Audit 16 (Claude)
- Range audit/2026-11-03-15..f9ee278: D101. Card applied literally; Turkish commit, one `Card:`; CI green (run 41686914237); release 0.214 published, five releases kept. Full gate re-run by Claude: `Hepsi geçti.`; audit script: no findings.
- D101 visual (phone demo, 11 photos, 320/390 px): the notice shows for 4.0 s after a batch that ends in < 0.5 s, then clears. It was drawn in success green with the check because the batch is already `opened` → Claude's [C] D103v.
- Finding: 66 image assets carry a C2PA manifest naming an AI tool; 364 of the 457 KB phone JS are these manifests. User chose "Temizle ve engelle" → ADR 0015, D102 (method and guard verified by Claude in a scratch clone; reference `docs/reference/d102/`).
- Classroom board 063a03a2 still offline on 0.190 (last seen 2026-11-03 14:32); D94/D96/D100/1.32 field checks wait for it.

### 2026-11-03 — D101 (agent)
- Change: chooseMany clears the prior notice at batch start and lets the 4000 ms timer expire after a fast batch; unmount cleanup remains.
- Red/green: both new regressions failed before the exact card change, then all 5 targeted tests passed.
- Phone: 123/123 tests, TypeScript and Vite production build passed.
- Full gate: guards, Go vet/race, contracts, TypeScript, Vitest and Cargo passed with `Hepsi geçti.` and `EXIT:0`.
- Self-review — cosmetics: no markup, styling, layout, status-priority or loading-state changes.
- Self-review — usability: fast batches retain the limit notice for four seconds; a new batch starts with no stale notice.
- Self-review — Turkish: no strings or localization changed.
- Self-review — correctness/security: 4000 ms, 10-file limit, batch.ts and unmount timer cleanup unchanged; visual field review remains with Claude.

### 2026-11-03 — Audit 15 (Claude)
- Range audit/2026-11-03-14..f000e3c: 2.9v, D98, D99, D100. Cards applied literally; commits Turkish, one `Card:` each; CI green on all four; release 0.213 published. Full gate re-run by Claude: `Hepsi geçti.`.
- D98: the "Load test latency" step passed in CI run 41679224767; the gate still runs the race suite once.
- D100: blob memory is bounded by the 90 MiB spool limit; the audit script's CSP note is a false positive (`asset.localhost`/`blob:` are local). Field part waits: the classroom board is offline on 0.190.
- D99 defect (phone demo, 320 px, 11 photos): the `finally` clears the ten-file notice when the batch ends before 4 s, so it never showed. User chose "always 4 s" → D101.

### 2026-11-03 — D100 (agent)
- Change: video/audio stage and remote stage self-test now use fetched blob URLs and release them on cleanup; CSP explicitly permits blob media.
- Packaging: the Debian dependency and smoke check now include gstreamer1.0-tools and gst-launch-1.0.
- Red/green: missing module and two self-test regression failures before implementation; targeted media tests green (8/8).
- Shell: 56/56 tests and typecheck passed; the full gate finished with `Hepsi geçti.` and `EXIT:0`.
- Self-review — cosmetics: no new loading element or text; the audio icon and image/PDF paths remain as specified.
- Self-review — usability: media appears after blob loading; play, pause and end controls are unchanged.
- Self-review — Turkish: no copy or theme strings changed.
- Self-review — correctness/security: abort and revoke cleanup, unchanged asset scope; CI package smoke, visual review and physical ETAP media/stage checks await Claude.

### 2026-11-03 — D99 (agent)
- Change: the batch-limit timer no longer delays processBatch; it hides the four-second notice asynchronously and is cleared in chooseMany's finally block.
- Red/green: the new 11-file picker regression test failed with zero prepare calls before timers and passed after the exact card change (3/3 targeted tests).
- Acceptance: the first of 11 files starts preparing before any timer advancement, batchLimit stays visible initially and disappears after 4000 ms; prepareFile/uploadFile are stubbed.
- Phone: 121/121 tests passed; TypeScript check and production Vite build succeeded.
- Full gate: guards, Go vet/race, contracts, TypeScript, Vitest and Cargo completed with `Hepsi geçti.` and `EXIT:0`.
- Scope review: no changes to batch.ts, Turkish strings, the 10-file maximum, send order, data confirmation or status priority.
- [~] Claude visual check of the limit notice during an active batch at 320/390 px and on a real phone remains in the existing 2.9 field item.

### 2026-11-03 — D98 (agent)
- Change: Go race and non-race build tags select the latency assertion; race runs retain all other 2,000-ack checks. The duplicate CI race step is replaced by the standalone latency step.
- Red/green: baseline race test passed but did not print the required conditional log; after the change the complete race e2e suite passed and printed the new log.
- Local latency: normal run healthy p95=31.61 ms, faulty p95=1161.96 ms, faulty max=3.6578414s; both count=1000. All thresholds are unchanged.
- Verification: race e2e (3 tests), standalone non-race load, Linux vet, and full gate passed; full gate ended with `Hepsi geçti.` and `EXIT:0`.
- Scope review: only the four D98 code/CI files changed; no skip, timeout, seed, count, disruption or limit was changed.
- Git: fetch succeeded and origin status was aligned (ahead=0, behind=0); the explicit pull was blocked twice by OpenAI security checks despite no divergence.
- Remote CI: verify the pushed commit's Load test latency step and record its healthy/faulty lines in the next Claude audit.

### 2026-11-03 — 2.9v [C] (Claude)
- Phone: "Kopyaladığını gönder" is a full-width row instead of a lone tile; PasteSheet is the torn-out sheet with a ruled, dashed writing area and the hint `send.pasteHint`; several shared files lie on a sheet stack with a handwritten "ve k dosya daha"; the batch navigator centres the handwritten position. Checked at 390 and 320 px (no overflow), no new motion. Retry and live batch states need a real phone (field line).

### 2026-11-03 — Audit 14 (Claude)
- Range `audit/2026-11-02-13..6b556ff`: D96, D97, D90, 1.32, 1.14, 2.8, 2.9, 2.10 (ChatGPT). One card per commit, `Card:` lines, Turkish commits, release notes copied, Context7 evidence real. `audit.mjs` clean; Claude's full gate `Hepsi geçti.`.
- CI: 1.14's run 41588331271 red by chance (healthy p95 401 ms > 300 ms under `-race` on the shared runner; 1000/1000 acks); the agent went on without a follow-up. Later runs green → D98 (limits checked without race, duplicate race step removed, saves Actions minutes).
- Code read: lab service (fixed kinds, signed POSTs, size limits, dedup), retry/wake lock, batch, clipboard: correct to the cards. One defect: more than ten files wait 4 s before sending → D99.
- Live: releases v0.177–v0.210 in both repositories (five each), board release 3 files, VPS 0.210 (D90 done). D97 VPS unit installed with the user's go-ahead. Classroom board 063a03a2 offline at 0.190 → lab field checks (1.32, 1.33, D94, D96) wait for it.
- Phone at 390/320 px (demo): no horizontal overflow; "Kopyaladığını gönder" sits alone in the second row with the same icon as "Dosya gönder", and PasteSheet has no sheet surface → Claude's `[C] 2.9v`. Retry and batch lines are not reachable in demo; checked in 2.9v.
- Queue: D98 → D99; Claude: `[C] 2.9v`, `[C] 1.35v`, `[C] 2.4v`.

### 2026-11-03 — 2.10 (agent)
- Change: added user-tap clipboard reading for up to ten images or the first HTTP link; missing or blocked clipboard access opens a focused PasteSheet for native paste, while empty content shows a four-second status.
- Red/green: the clipboard module and shared URL extractor failed first; 23 focused tests and all 120 phone tests passed after implementation.
- Gate: phone typecheck and production build passed; Go race, contracts, TypeScript, Vitest and Cargo full gate ended with `Hepsi geçti.` and `EXIT:0`.
- Supporting: moved `firstHttpUrl` from `shareInbox.ts` to `linkInput.ts` as specified; adjusted the existing link sheet test to expect four buttons instead of three.
- Self-review / cosmetics: existing quiet buttons and sheet classes, the required 120 px paste field and no new CSS, colours or motion.
- Self-review / usability: a copied image uses existing single/batch sending, a copied link opens the existing confirmation, and failed access offers direct paste without settings advice.
- Self-review / Turkish: every visible string is copied exactly from the card into the theme strings file.
- Self-review / correctness and security: no clipboard reads without a tap or paste, no persistence or permissions API, no new server/board intent; [~] physical and 320/390 px visual checks remain pending.

### 2026-11-03 — 2.9 (agent)
- Change: the file picker takes up to ten files; the pure queue prepares and sends them sequentially with one aggregate mobile-data question and the existing network retries. The board ends on the first sent file; phone previous/next controls use Bag reopening with re-upload on invalid state.
- Android Share Target: reads the first ten non-empty files into one inbox entry; legacy single-file records remain readable. The confirmation shows the first file and the count of remaining files.
- Red/green: the new batch module, batch Bag helper and several-file inbox cases first failed; 20 targeted acceptance tests passed after implementation.
- Gate: 110 phone tests, phone typecheck and production build passed; full gate passed Go race, contracts, TypeScript, Vitest and Cargo, ending with `Hepsi geçti.` and `EXIT:0`.
- Supporting wiring: `App.tsx` keeps the latest batch across Live/Bag/Tools tab changes; the existing service-worker and SendPanel test fixtures follow the new record and props.
- Self-review / cosmetics: reused existing buttons, status line, sheets and icons, with exact theme strings; no new CSS, motion, colours or board visuals.
- Self-review / usability: files keep browser order, unsupported or failed items are skipped without stopping later uploads, one cancel stops the whole batch, and all successful files enter the ten-item in-memory Bag.
- Self-review / correctness and security: uploads and board intents contain only prepared metadata and material IDs, never local filenames; per-file size limit and existing retry semantics remain unchanged.
- Pending: [~] 320/390 px look review and real Android Share/iPhone/ETAP 23 field checks (Claude); not claimed as completed.

### 2026-11-03 — 2.8 (agent)
- Change: added bounded upload retries (2/5/10/20 seconds), offline and visibility recovery, best-effort screen wake lock, manual retry with the original in-memory blob, and the 50 MiB data confirmation threshold.
- Red/green: missing retry module and the old 20 MiB limit failed first; 27 targeted acceptance tests passed after implementation.
- Gate: 101 phone tests, phone typecheck and production build passed; the full gate ended with `Hepsi geçti.` and `EXIT:0` (Go race, contracts, TypeScript, Vitest and Cargo).
- Self-review / cosmetics: used only the existing quiet button and touch-height token; status strings match the card exactly; no CSS, assets or extra states.
- Self-review / usability: network failures retry without questions or reselecting the file; the retry button appears only on a final network failure, and wake lock release covers completion, errors, cancellation and unmount.
- Self-review / correctness and security: 410/415/422 and 507 are never retried; every attempt requests a fresh ticket; uploaded blobs stay in memory; server protocol and the 90 MiB file cap are unchanged.
- Pending: [~] visual review at 320/390 px (Claude); physical Android/iPhone and ETAP 23 field checks were not performed.

### 2026-11-03 — 1.14 (agent)
- Change: two 1000-intent end-to-end load runs through the real server, board daemon, signed pairing and WebSocket controller, with a socket-based fake shell, a bounded eight-intent phone window, a 256-entry shell ack ledger and seeded 10% board poll disconnections.
- Red/green: a missing load runner failed compilation first; the complete test passed after implementation. A race-mode startup 401 was resolved by waiting for the first accepted signed board poll before requesting an invite, without relaxing replay protection.
- Measurements: the full gate's race run recorded healthy p50 76.28 ms / p95 112.52 ms and faulty p50 67.73 ms / p95 1188.40 ms, each with 1000 unique acknowledgements. The faulty reconnect run remained below the ten-second per-ack limit and the 90-second scenario deadline.
- Gate: go test -race -count=1 ./internal/e2e/ passed; full node scripts/check.mjs ended with Hepsi geçti. and EXIT:0, including Go race, contract, TypeScript, Vitest and Rust checks.
- Self-review / cosmetics: no product UI or assets changed; only test helpers and evidence were added.
- Self-review / usability: automated pairing and reconnect require no teacher setup; all 2000 commands complete without a retry prompt.
- Self-review / Turkish: no product strings changed.
- Self-review / correctness and security: P-256 phone challenge and signed board requests stay intact; retries reuse intent IDs; deterministic disruptions exercise long-poll recovery. Physical ETAP 23 execution is not claimed.

### 2026-11-03 — 1.32 (agent)
- Change: board lab uses signed `lab=1` poll, signed results and JPEG uploads, IPC shell commands, 3 s live frames, bounded in-memory log ring, and cached build/Office metadata.
- Red/green: log-ring and lab command tests first failed on missing implementations, then passed; real IPC fake-shell tests cover chunk order/size, signed uploads, timeout, offline shell, live limits, deduplication and unsigned poll rejection.
- Gate: `go test -race -count=1 ./internal/board/`, Linux `go vet ./...` and full `node scripts/check.mjs` passed (`Hepsi geçti.`, `EXIT:0`) after correcting the first gate's gofmt failure.
- Self-review / cosmetics: no product display changed; IPC protocol documents optional screen dimensions.
- Self-review / usability: info, logs, self-test and screen capture return structured lab results without board-side UI or manual steps.
- Self-review / Turkish: no product text or translated UI changed.
- Self-review / correctness and security: fixed lab command kinds only, signed requests/responses, 4 MiB/200 KiB capture bounds, 64 KiB IPC frame limit and 64-ID deduplication; real ETAP field check remains Claude-owned.

### 2026-11-03 — D90 (agent)
- Change: board release create and upload list only the Debian package, `manifest.json`, and `manifest.json.sig`; the second release-note header line now matches the prescribed Turkish text.
- Red/green: targeted publishing checks failed before the workflow change, then six assertions passed; workflow YAML validated.
- Gate: full `node scripts/check.mjs` completed with `Hepsi geçti.` and `EXIT:0`, including Go race, TypeScript, Vitest and Rust.
- Self-review / cosmetics: no in-product UI change; release notes now identify the two signature files as not needed by teachers.
- Self-review / usability: the release page has one installer for the teacher.
- Self-review / Turkish: the card's wording was copied character for character.
- Self-review / correctness and security: server repository publication, three-file signing, manifest and updater remain untouched; live CI, assets and VPS version await Claude.

### 2026-11-02 — D97 (agent)
- Change: added `StartLimitIntervalSec=0` after `Wants=network-online.target` in only the board and VPS update service `[Unit]` sections.
- Red/green: initial `grep -c` returned 0 for each unit; afterward both had exactly one directive in the required section and position.
- Gate: the full `node scripts/check.mjs` passed with `Hepsi geçti.` and `EXIT:0`; included Go race, contracts, TypeScript, Vitest and Rust. Debian package build was not available on the Windows host.
- Self-review / cosmetics: no UI changes.
- Self-review / usability: existing paths, timers, updater commands and users remain unchanged.
- Self-review / Turkish: no product strings changed.
- Self-review / correctness and security: official systemd 252 documentation confirms 0 disables unit start rate limiting; VPS unit reinstall and board field check remain pending (Claude).

### 2026-11-02 — D96 (agent)
- Change: media diagnostics select `Missing decoder:`/`Missing element:` first, then the element's error, then the final line or the command error; no full fixture path is returned.
- Red/green: new `TestSelftestMediaDetail` failed with undefined helper before implementation; its four required cases passed afterward.
- Gate: board `go test -race -count=1 ./internal/board/`, Linux `go vet ./...`, and full `node scripts/check.mjs` all passed; the background full-gate run ended `Hepsi geçti.` (`EXIT:0`) after one 110-second tool timeout.
- Self-review / cosmetics: no product UI change.
- Self-review / usability: the existing nine checks, 60-second media timeout, and 120-byte UTF-8 detail cut are unchanged.
- Self-review / Turkish: no user-facing strings changed.
- Self-review / correctness and security: GStreamer cause precedence and absolute fixture-path removal tested; physical board result awaits Claude.

### 2026-11-02 — Audit 13 (Claude)
- Range `audit/2026-11-02-12..5f7422e`: D95, D94, P-32, D89 (ChatGPT). One card per commit, `Card:` lines, Turkish commits, release notes and evidence correct; CI green on all four; releases only for D94 (0.174) and D89 (0.175).
- D95 live: 0.174 build 8 min 24 s (cache saved), 0.175 cache restored, build 2 min 34 s; accepted (target 2.5 min, 4 s over is runner noise).
- D94: implemented as written, but Claude's literal media code keeps GStreamer's last line; reproduced in Debian 12 → only `ERROR: pipeline doesn't want to preroll.` would reach the report → D96 (code verified in a scratch module).
- D89: server release v0.175 in bingoweb/tahtapilot-sunucu holds both files. VPS updater reinstalled with the user's go-ahead (User queue "D89 VPS"); `/healthz` 0.175. Found `tahtapilot-server-update.path` failed since 31 Oct (`unit-start-limit-hit`); reset and started → D97 (both updater services). D90 open.
- P-32 decided: option 1 (`commit` from `build.json`, ≤ 4 KiB, cached); 1.32 open with an amended `TestLabInfoFields`.
- No agent screen changed in this range (D82w, Claude's own, was approved in audit 12). Queue: D96 → D97 → D90 → 1.32.

### 2026-11-02 — D89 (agent)
- Change: publish server and web files to `bingoweb/tahtapilot-sunucu` before the board release; VPS updater downloads those files there but verifies the original signed manifest.
- Red/green: `TestServerAssetBase` first failed with undefined symbols, then passed. Targeted CI publication-order assertions passed; workflow YAML validation passed.
- Gate: `go test -race -count=1 ./internal/update/`, Linux `go vet ./...` and full `node scripts/check.mjs` passed; final line `Hepsi geçti.`.
- Self-review / cosmetics: no user-facing display changes.
- Self-review / usability: both repositories keep five releases; no manual action by a teacher.
- Self-review / Turkish: the VPS instructions match the card's exact Turkish sentence.
- Self-review / correctness and security: original manifest signatures, asset SHA-256 checks and board release contents retained; live CI and release assets await Claude, as does VPS updater reinstall.

### 2026-11-02 — D94 (agent)
- Change: vault permissions are restored under the service umask; first missing system status passes; GStreamer failure reports the first error, capped at complete UTF-8 runes.
- Red: missing system, decoder detail, and UTF-8 tests failed as expected before the source change; new Linux-only umask regression added.
- Green: targeted board tests and `go test -race -count=1 ./internal/board/` passed; Linux `go vet ./...` passed (cross-compiled checks).
- Gate: full `node scripts/check.mjs` ended `Hepsi geçti.` (Go race, contracts, TypeScript, Vitest, cargo).
- Self-review / cosmetics: no UI or visual design change; lab report text follows the card.
- Self-review / usability: nine existing check names/order and once-per-version marker retained; first system update no longer causes a false failure.
- Self-review / Turkish: no product strings changed. Correctness/security: private-directory and readability checks preserved; Linux test execution and field result remain to be checked on Linux and the ETAP board.

### 2026-11-02 — D95 (agent)
- Change: release job restores `actions/cache@v4` before Docker build; uses the runner cache mount and fixes its ownership. No product or publishing change.
- Red/green: targeted workflow assertions first failed (`D95 cache step missing or incorrect`), then passed; YamlDotNet YAML validation passed.
- Gate: `node scripts/check.mjs` ended `Hepsi geçti.` (guards, gofmt, Go vet/race, contracts, tsc, Vitest, cargo).
- Self-review / cosmetics: no visible product changes; workflow matches the prescribed card.
- Self-review / usability: credential-gated restore precedes the build; no new step for teachers.
- Self-review / Turkish: no UI strings or release wording changed.
- Self-review / correctness and security: only the build cache is saved, not artifacts or secrets; first/second release cache checks and timing remain with Claude.

### 2026-11-02 — D89 setup (Claude, user go-ahead)
- User: "tahtapilot-sunucu işini hallet". Claude created the public repository bingoweb/tahtapilot-sunucu (README only, wiki and issues off); TP_RELEASES_TOKEN is the classic `repo` token, so CI can publish there. D89 queued after 1.32 (D95 → D94 → 1.32 → D89); D90 still waits for User queue "D89 VPS".

### 2026-11-02 — D95 queued (Claude)
- User asked why GitHub downloads so much on every release. The release job's Debian build (≈5 min of ≈6.5) starts from an empty Docker volume on each fresh runner; the private repository spends Actions minutes on it (71 runs on 1–2 Nov). User chose to keep the downloads cached → D95 at the queue head (CI only, no release). D82w shipped as 0.173 (CI green, run for 5cfda19).

### 2026-11-02 — D82w [C] (Claude)
- Board: long phone names wrap to two lines (64u above 18 characters) instead of "telefo…"; "Bana bakın" 190u with an 880u, 10 px red underline; timer digits in Playpen Sans (plain zero) in fixed 0.66em cells; QR hint balanced, D80's life line styled (4u blue, 1 s linear, still under reduced motion); "Telefonları unut" last, 16 px apart, red danger look.
- Phone: pairing A hint "Tahtada beliren kodu telefonunun kamerasıyla okut." and a QR-like mini code with three finder corners; pairing E without the red banner for gone/expired; D81 name chips in the tp-chip look, 44 px.
- Found while checking: `.tp-marker-draw` used a dash of 1 path length, which stops short on stretched non-scaling strokes (the wider attention underline drew only 55%); dash and gap are now 3, every marker line draws fully.
- Checked in the browser at 1600 × 900, 1920 × 1080 (board) and 390 / 320 px (phone, no horizontal overflow); handle menu only by code (needs the Tauri shell). Phone tests 91/91, both typechecks, full gate `Hepsi geçti.`.

### 2026-11-02 — Audit 2026-11-02-12 (Claude)
- Range `audit/2026-11-01-11..81c0493`: D91, D81, D87, P-31, 1.33, 1.34, 1.35 (ChatGPT) and D92, D93 (Claude in another session at the user's request). Full gate by Claude `Hepsi geçti.`; CI green for every commit; releases v0.157–v0.172, list holds five (D91 live), notes start with the install line (D88 live); VPS `/healthz` 0.172.
- Cards follow their texts; no rule breaks found. Commit trailers in D92/D93 sit in one paragraph with `Sürüm notu:` (WorkContract reads the last line, fine).
- P-31 decided: option 1, Linux disk helper files added to 1.32 with literal code; 1.32 reopened.
- Field (journal): classroom board 063a03a2 on 0.172 paired, phone ready 97–173 ms, content acks 187–268 ms; offline now (school internet down). Its self-test failed media, vault, stage, system → traced to umask (vault → stage), a self-test that runs before the first system update, and a media check that hides the error → D94 at the queue head.
- Lab token set on the VPS with the user's go-ahead (User queue 1.31). Reading the board report rows from the server DB was refused by the session's permission check; not needed for D94.
- `[C] D82w` (looks of D80/D81, board and pairing) and `[C] 1.35v` are Claude's next work.

### 2026-11-02 — D93 (Claude, user request)
- User: 0.171 installed, but "Kod alınamadı" and a full-screen QR view that cannot be closed. Server healthy (0.171), no board rows: the package shipped the placeholder `TP_SERVER_URLS` from `board.env.example`. Autostart Exec and icon pointed at missing files; duplicate menu entry; fixed board name "3/A".
- User decisions via questions: QR view always closable (handle menu reopens it); Claude fixes and releases today. Done as D93; qrModel tests red→green; local 0.172 build smoke `SMOKE OK`; packaged server key matches the live one; full gate `Hepsi geçti.`.

### 2026-11-02 — D92 (Claude, user request)
- User: installing on Pardus ends with "Bağlantı Hatası!". The Pardus Package Installer shows that text for any failed `apt` run. Reproduced in the ETAP 23 container: with the old field app `tahta-pilot-sahne` 0.0.2 installed, dpkg refuses to overwrite `/usr/bin/tahtapilot-sahne`.
- Fix in `build.sh` (`Conflicts`/`Replaces: tahta-pilot-sahne`) and a regression step in `smoke.sh`; smoke red on 0.170, green on the fixed package; full gate `Hepsi geçti.`. Released as the next product release.

### 2026-11-02 — 1.35
- Added a separate lab HTML entry and no-cache /lab routes outside the phone SPA; CI's existing web tarball includes the new output.
- Plain developer panel lists boards, self-tests, screen shots, live frames, current state and fixed command controls; board/state/live polling runs at 10/2/3 s.
- Bearer lab token stays only in device localStorage; 401 clears it, and JPEGs are fetched with authorization as blobs.
- Red/green: four Vitest acceptance tests and the Go lab page route test failed before implementation, then passed.
- Phone suite 91/91, TypeScript typecheck, production Vite build, Linux vet and full Go/TS/Rust gate passed: `Hepsi geçti.`.
- Context7 Vite, React and MDN documentation and official sources verified for this card; no libraries or styles added.
- Self-review: cosmetics intentionally plain for Claude; command feedback and board selection work; card Turkish is verbatim; token isolation, polling cleanup and route separation tested.
- [~] Visual check pending (Claude); no real ETAP board or phone was operated.

### 2026-11-02 — 1.34
- Added the dependency-free `tp-lab` CLI for token-protected boards/info/logs/state/selftest/reload/press/intent/send/shot/live commands and scenario execution.
- Scenario runner polls the full state every 500 ms, stops at the first failed step, saves JPEGs only in the chosen output directory, and writes a Turkish `report.md` with TRT time and failure logs.
- Added the prescribed smoke/handle/content JSON scenarios and a Turkish developer README with examples; API errors never expose the lab token.
- Red/green: nine named acceptance tests plus one offline-board test failed before implementation and passed afterward (10/10). Targeted race test, Linux vet and full Go/TS/Rust gate passed: `Hepsi geçti.`.
- Context7 Go standard library HTTP/context/time APIs and the official net/http, httptest and time documentation checked; no Go dependencies added.
- Self-review: cosmetics unchanged; usage covers every specified command; Turkish report labels and TRT verified; credential isolation, JPEG limits and first-failure behavior tested.
- No physical board contacted; 1.32 remains pending Claude's P-31 decision. This tool-only card has no product release note.

### 2026-11-02 — 1.33
- X11 root capture builds JPEG entirely in memory, with BGRX conversion, aspect-preserving box scaling, 48 KiB base64 chunks, one capture at a time and no visible UI changes.
- Rust IPC routes shot/frame, press/reload and bounded console events; fixed in-app targets are labeled without changing existing components' appearance.
- Red/green: three new Rust tests and four new Vitest cases failed before implementation, then passed; all Rust unit tests 9/9 passed.
- Both normal and field-tests Cargo checks passed; full Go race/contract/TypeScript/Vitest/Cargo gate ended `Hepsi geçti.`.
- Context7 X11, Tauri and MDN DOM APIs verified; exact crates: x11rb 0.14.0 and jpeg-encoder 0.7.1 (docs.rs).
- Self-review: cosmetics unchanged; usability has explicit permitted targets/results; Turkish strings unchanged; correctness enforces JPEG size and IPC frame limits.
- [~] Real X11 root capture on a physical ETAP 23 is for Claude after release; no real board or Tauri desktop shell was opened.

### 2026-11-02 — P-31 (1.32)
- Clean main at 283dca8; baseline fast gate passed with `Hepsi geçti.`.
- The card requires Linux `syscall.Statfs` disk capacity and Windows tests but forbids additional platform-specific source files.
- Verified with `go doc`: `syscall.Statfs` exists for GOOS=linux and is absent on Windows; `os.StatFS` is also absent.
- No partial product code or tests were written; 1.32 is on hold pending Claude's file-scope decision.
- Self-review: no visual or Turkish changes; no security limits, transport, or update logic modified.

### 2026-11-01 — D87
- Reconstructed the full board document from snapshots and sequential patches; invalid or missing revisions return no_state and enqueue sync at most every 10 s.
- Lab commands use baseRev 0 while unsynchronized; finished, missing and expired command waiters release their entries.
- Red/green: seven new named acceptance tests failed before implementation and passed afterward; strict unsigned array indices were also tested.
- Targeted `go test -race ./internal/server/`, Linux `go vet ./...` and full gate all passed; final gate: `Hepsi geçti.`.
- Context7: Go encoding/json generic decoding and deep-copy behavior; official RFC 6901 JSON Pointer semantics checked.
- Self-review: cosmetics and visible Turkish unchanged; lab usability now sees complete state; state copy, patch validation and waiter lifecycle covered by race tests.

### 2026-11-01 — D81
- The name input has the prescribed example and two one-touch choices; the 40-character cap, redemption, and existing pairing flow are unchanged.
- Selecting a chip changes the name and label, then focuses the enabled connect button without submitting.
- Red/green: all three new tests failed before implementation, then passed; phone tests 87/87 and typecheck passed.
- Full gate: `Hepsi geçti.` (Go race, contracts, TypeScript, Vitest, Cargo).
- Context7 and official React docs verified refs, effects and controlled inputs.
- Self-review: cosmetics plain for D82w; usability both choices and focus; Turkish copied verbatim; correctness/security unchanged.
- [~] Visual check pending (Claude); no physical phone tested.

### 2026-11-01 — D91
- Added the cleanup step after publishing; the red missing-step check failed before the edit and passed afterward; workflow YAML validated.
- Git Bash sample `old=` output:
  v0.151
  v0.150
  v0.149
- Full gate passed with `Hepsi geçti.` (Go race, contracts, TypeScript, Vitest and Cargo).
- Self-review: cosmetics/usability and Turkish text unchanged; version-filtered deletions only warn on failure; official GitHub Actions and CLI docs checked; [~] live release check pending (Claude).

### 2026-11-01 — Audit 2026-11-01-11 (Claude)
- Range `audit/2026-11-01-10..33d5a1e`: D80 (agent), D88 (Claude at the user's request, P-30), Claude's docs commits. Full gate by Claude `Hepsi geçti.` (before and after D88); CI green for all, run 41347037078 for D88 (no release, D64 holds).
- D80 follows its card; its `s-qr__life` line stays unstyled until `[C] D82w`, so the board shows no countdown meanwhile (accepted, D82w follows D81).
- D88 live: the regenerated page shows "Tahta paketini indir" → `releases/download/v0.155/tahtapilot_0.155_amd64.deb` (HTTP 200). The notes header appears from the next product release (v0.154/v0.155 edited by hand).
- Finding outside TahtaPilot: ChatGPT's `git pull` was refused with SOURCE_EDIT_POLICY_VIOLATION (P-30 evidence) → a Talvora issue, not a card here.
- Vault: no ready TahtaPilot ideas or inbox notes.

### 2026-11-01 — D88 (Claude, P-30)
- Executor: Claude, at the user's request after the connector refused the page.go edit (P-30 decided). Card applied literally: notes header (three printf lines + TP_VERSION env) and the direct `releases/download/v<v>/tahtapilot_<v>_amd64.deb` link "Tahta paketini indir".
- Red/green: TestPageLatest failed on the old `releases/latest` link, then passed; new TestPageHistoryIgnoresInstallHeader passes (header lines never reach the history). `go test ./cmd/tp-release/` ok.
- Notes step run locally in Git Bash (TP_VERSION=0.155, RANGE=1f5aa83~1..1f5aa83): `**Tahtaya kuracağın dosya:** \`tahtapilot_0.155_amd64.deb\``, blank, the explanation sentence, `**Bu sürümde:**`, the fallback bullet, `Kaynak: 1f5aa83`.
- Context7: `/websites/pkg_go_dev_go1_25_3` (fmt.Sprintf operand order), `/websites/github_en_actions` (steps.<id>.outputs in env; added to the map).
- Self-review: cosmetics/usability — the page shows one obvious download link; Turkish — header copied from the card, diacritics checked; correctness — no release file, manifest or updater touched; D64: no release from this commit.

### 2026-11-01 — P-30 (D88 blocked)
- Initial branch parity with origin/main confirmed; baseline fast gate passed.
- New D88 acceptance tests were added; the red fast gate failed at TestPageLatest as expected (old latest-release link).
- Both prescribed and smaller page.go patches were refused twice by the connector security check; exact error and options are recorded in P-30.
- All D88 test edits were reverted with the approved editor; no product or CI files changed.
- Self-review: cosmetics and usability unchanged; prescribed Turkish copy not published; red failure confirmed, baseline restored.
- D88 waits for a decision before the 2 November field installation.

### 2026-11-01 — One board file on the release page (Claude)
- User: the release shows several files and it is unclear what goes where; wants one all-in-one deb. Finding: the board deb is already all-in-one (shell, daemon, updater, system update, self-test files; Pardus-repo dependencies). The other assets are the VPS server binary, the web bundle and the signed manifest pair; the second deb was the old field app v0.0.2-saha.
- User decisions: make the page unmistakable today without touching the update pipeline (D88); after the field test move the server files to a new public repository bingoweb/tahtapilot-sunucu (D89 transition, D90 removal); keep the name tahtapilot_<v>_amd64.deb; no board is installed yet, so no migration step.
- Claude (user-approved) deleted every public release and tag except the newest five, v0.151–v0.155 (69, incl. v0.0.2-saha); version selection and the page read only the remaining ones. User rule (same day, permanent): the release list always holds only the newest five → D91 (CI deletes older releases after each publish; D89 extends it to the server repository). Claude rewrote the release-page "Kurulum" section and added the D88 header to the v0.154 and v0.155 notes by hand.

### 2026-11-01 — D80
- QR countdown and unused label removed; inviteLife provides a clamped 1-to-0 share for the original 55-second interval, and QrCard exposes --tp-life under the caption.
- Existing QR refresh, manual mode and error flow remain unchanged; the visual styling belongs to D82w.
- Red/green: three new life tests failed before implementation, then passed; stage tests 46/46 and Sahne typecheck passed.
- Full gate: guards, gofmt, Go vet and race, contracts, TypeScript, Vitest and cargo check passed; last line "Hepsi geçti.", EXIT:0.
- Context7: React dynamic style objects and CSS custom-property typing verified against official docs.
- [~] Visual check pending (Claude).

### 2026-11-01 — Audit 2026-11-01-10 (Claude)
- Range `audit/2026-11-01-09..b187421`: 1.31 (lab server, Claude at the user's request), D77, D78, D79. Full gate run by Claude `Hepsi geçti.`; CI green for all four; audit script's six "secret" hits are test tokens and the empty example value.
- D77–D79 follow their cards (attributes, markup, strings, tests). Their plain markup reached releases 0.151–0.153 unstyled → Claude built the phone looks now (D82v, split); the board and pairing part becomes D82w after D80/D81. Atkinson Next also slashes the zero → D82w item 3 corrected.
- 1.31 findings → D87: `/state` returned the newest envelope, which is a patch after the first change; the waiter map never shrank. 1.34/1.35 amended to read the state document and treat 404 `no_state` as "not yet".
- Finding D85 (`Date.now()` stamp uniqueness): accepted. Two share attempts are two separate user actions on one phone; a match needs the same millisecond, and the record is deleted on read. No card.

### 2026-11-01 — D79
- Attention switch reflects only BoardState scene and uses the theme attention message; its show/hide actions retain the existing intents and confirmed keys without an optimistic toggle.
- Timer presets 1/3/5/10 share one row; active timer displays formatClock(remainingMs) and the Live-equivalent pause/resume, add-minute and clear actions.
- Tabs expose tablist/tab roles, aria-selected and accessible names equal to their visible labels; the unused tools.timerHint key was removed.
- Red/green: five acceptance tests failed before implementation and all passed after it; phone 84/84, typecheck and production build passed.
- Full gate: guards, gofmt, Go vet and race, contracts, TypeScript, Vitest and cargo check passed; last line "Hepsi geçti.", EXIT:0.
- Context7: MDN switch aria-checked and tab aria-selected semantics confirmed.
- Self-review: no CSS, reducer, timer logic, or Live tab controls changed; [~] visual check pending (Claude).

### 2026-11-01 — D78
- displayStem drops the last extension; Bag and new file components show the stem and preserve the type badge.
- SendingSheet covers preparing/uploading/waiting, adds is-sent on opened, and unmounts after 900 ms. RecentStrip shows the newest three, uses reopenFromBag with invalid_state re-upload, and disables the board-current item.
- Red/green: displayStem failed and both component suites were missing before implementation; all six D78 acceptance tests passed after it.
- Phone tests 79/79, typecheck and production build passed; full gate passed with Go race, vet, contracts, TypeScript, Vitest and cargo. Last line: "Hepsi geçti.".
- Supporting files: RecentStrip.test.tsx and SendingSheet.test.tsx for the required new-component tests; corrected the fake ACK fields after TS2345.
- Context7: React Effect timeout cleanup and Vitest fake timers verified from current mapped references.
- Self-review: no CSS, storage, Bag-limit, or wire-name change; only the specified 900 ms completion timeout. [~] Visual check pending (Claude).

### 2026-11-01 — D77
- The web-address input now focuses on mount and has the prescribed attributes and placeholder; sheet action buttons follow the required two-row markup.
- The three send actions disappear while the link sheet is open and return on close; URL normalization, confirmation and clipboard behavior remain unchanged.
- Red/green: 2 acceptance tests failed before implementation, then all 3 passed; phone 73/73, typecheck and production build passed.
- Full gate passed after 1.31 was committed: Go race, vet, contracts, TypeScript, Vitest and cargo; final line "Hepsi geçti.".
- Context7: React 19.2.8 focus behavior and Vitest 4.1.6 hoisted partial mocks confirmed.
- Self-review: no CSS, visual design or unrequested behavior changes; [~] visual check pending (Claude).

### 2026-11-01 — 1.31: lab server (implemented by Claude, P-29)
- New `lab.go`, `lab_api.go`, `lab_store.go`, migration `0004_lab.sql`; `TP_LAB_TOKEN` (empty = lab off, < 43 characters = start refused).
- Poll `lab=1` carries due lab commands (resend after 120 s, 3 deliveries, 10 min queue limit); lab intents use the phone envelope and their acks never reach a phone.
- `withBoardAuthLimit`: only the shot route accepts 4 MiB; board lookup before the body read; signature, skew and replay unchanged.
- 19 named tests plus `TestLabTokenLength`; `go test -race ./internal/server/ ./internal/config/`, Linux vet and full gate `Hepsi geçti.`.
- Supporting changes: `cmd/tahtapilot-server/main.go` starts `RunLabRetention`; `internal/server/store` tests now expect schema version 4 and the `lab_commands` table (marker migration moved to 0005). Self-review: no UI change; errors map to 400/401/404/413/415/429; token never logged.

### 2026-11-01 — Audit 2026-11-01-09 (Claude)
- Range `audit/2026-11-01-08..77ddca6`: D85 (share stamp) and D86 (status writer joined) follow their literal techniques; full gate run by Claude.
- P-29 decided with the user: 1.31 is implemented by **Codex** (ChatGPT's connector refuses its auth code). 1.32–1.35 wait for 1.31; the cosmetic cards D77–D82v move ahead so ChatGPT keeps working.

### 2026-11-01 — P-29 (1.31)
- Lab server implementation stopped because repeated allowed editor calls for required authentication failed with a connector security refusal.
- Temporary product and test changes were fully reverted; no incomplete lab endpoints or security-limit changes remain.
- The baseline fast gate passed before the attempt. A full gate was initiated after cleanup; its final result is reported separately.
- Context7 Go 1.27.3 standard-library authentication APIs checked; P-29 awaits a decision.
- Self-review: no cosmetic, usability or UI text changes shipped; existing security boundaries and product code restored.

### 2026-11-01 — D86
- `Daemon.Run` cancels and joins the status writer before returning; the status format and interval are unchanged.
- The 50-iteration configuration-error test passed before the fix too, so the intermittent baseline failure was not reproduced; after the fix the board race suite passed three times (150 iterations), Linux vet passed, and full `pnpm check` ended `Hepsi geçti.`
- Context7 `/websites/pkg_go_dev_go1_25_3`: cancellation and closed-channel behavior; Go 1.26 release notes checked.
- Self-review: no product appearance, usability or Turkish text changes; shutdown and status-file cleanup tested.

### 2026-11-01 — D85
- Share redirects and saved inbox records carry the same attempt timestamp; the app deletes and rejects records with a different timestamp, retaining legacy launch behavior.
- New and updated acceptance tests failed before implementation; 70 phone tests, typecheck, production build and classic worker output passed. Full `pnpm check`: `Hepsi geçti.`
- Context7 `/mdn/content`: URLSearchParams `get` and Date.now; visual and existing Android field checks pending.
- Self-review: no new visible copy or design; matching, mismatch deletion, legacy and failure paths checked; timestamp uniqueness limitation recorded for Claude.

### 2026-11-01 — Audit 2026-11-01-08 (Claude)
- Range `audit/2026-11-01-07..f4a9d59`: one proposal commit (P-28), no product code.
- P-28 decided: per-attempt `at` stamp in the share redirect; `takeShared(expectedAt)` accepts only the matching record. D85 rewritten and reopened.
- CI: D76 and D83 runs green; later runs (docs only and D84) were still queued at audit time.

### 2026-11-01 — P-28: failed empty share save
- D85's literal empty-record fallback passed its two named tests, but cannot remove an old record when that write also fails; a temporary mocked probe reproduced the limitation.
- Initial fast gate passed; the full gate picked up the intentionally failing probe and failed Vitest. All D85 product/test edits were reverted; the original three worker tests passed.

### 2026-11-01 — Audit 2026-11-01-07 (Claude)
- Range `audit/2026-11-01-05..c979807`: D76 (request nonce), D83 (share redirect), D84 (brief order), P-27. Full gate as the signed-in user; CI green for D76, later runs pending at audit time.
- D76: every signed request signs and sends the same `uri`; poll, events, material and report checked. D84: script hash equals the reference. D83: built `sw.js` contains no `export`, so the classic service worker still parses.
- P-27 decided: route-specific body limit for the shot route only; 1.31 amended and reopened.
- New D85 (stale share after a failed share) and D86 (daemon joins its status writer; flaky Windows test) from the agent's findings; the other findings were already handled and are removed.
- `.gitattributes` gives `*.ps1` CRLF; the context script works either way, the D84 reference hash only applied at copy time.

### 2026-11-01 — P-27: signed lab shot body limit
- The 1.31 shot limits exceed the existing 64 KiB `withBoardAuth` request-body guard; the required security-boundary change needs a decision.
- Initial fast gate passed (`Hepsi geçti.`); no 1.31 product or test files were changed.

### 2026-11-01 — D84
- Replaced the context script byte for byte with the prescribed reference; SHA-256 matched `bdc567249cdaaad058658d2d4281373d418030fb0f9951e45b834a135c745ffb`.
- Before: STATUS first and 58,218 characters; after: current card first, 17,694 characters, and explicit `-Card 1.31` first. Full `pnpm check`: `Hepsi geçti.`
- Context7 map candidate: PowerShell 7.6.9 → `/microsoftdocs/powershell-docs`.
- Self-review: no product appearance, usability or Turkish copy change; script output and hash verified.

### 2026-11-01 — D83
- Share-target requests redirect into the app after successful saves and after form parsing or inbox writes fail.
- Three new tests passed after failing before implementation; all 67 phone tests, typecheck and production build passed.
- Full `pnpm check` passed: `Hepsi geçti.`; the generated service worker has no module export.
- Self-review: existing appearance and Turkish copy unchanged; failed shares return to the app; error paths tested. Visual review and Android field check remain pending.

### 2026-11-01 — D76
- Every signed board request uses a random query nonce; the per-second wait was removed while signature and replay verification remain unchanged.
- Added six acceptance tests; board/server/e2e race tests (222 top-level tests), Linux vet and full `pnpm check` passed: `Hepsi geçti.`
- Supporting test updates: `clock_test.go`, `forget_test.go`, `invite_test.go`, `lease_test.go`, `pairing_test.go` accept the new query parameter while retaining path and clock checks.
- Self-review: cosmetics, usability and Turkish: no visible change; correctness and security: signed URI, rollback, uniqueness and replay rejection verified.


### 2026-11-01 — Audit 2026-11-01-05 (Claude)
- Range `audit/2026-11-01-02..3ff1a14`: 2.5v (Claude), D74, D75, 2.7, 2.6, proposals P-25 and P-26. Full gate `Hepsi geçti.` as the signed-in user; CI green.
- D75 guard exception verified narrow (one exact call in `link.rs`); 2.7 URL check rejects other schemes, whitespace and control characters.
- P-26 decided with the user: random query nonce on every signed board request; D76 rewritten and reopened; 1.14 reopened after it.
- New D83: the share-target service worker must redirect into the app even when reading or saving the shared file fails.
- Look-ahead: 1.31 no longer invents an origin `lab` (envelopes carry no origin; the board derives it from the type); lab intents use the normal queue.
- Possible (not a card): a cross-site page could POST a file to `/paylas`; the app still asks "Tahtaya gönderilsin mi?" before anything is sent.

### 2026-11-01 — P-26: D76 clock rollback conflicts with identical-request serialization
- The three acceptance tests, board/e2e race tests, Linux vet and full `pnpm check` passed on the attempted D76 implementation.
- A temporary fake-clock probe reproduced the same time and Ed25519 signature after time 100 → 103 → 100; server replay rejection follows from the existing replay key, but was not tested over HTTP.
- The literal pruning rule removes the earlier key, while signed server clock corrections can move the signing clock backwards; P-26 asks Claude for the safe behavior and exact acceptance.
- All D76 product and test changes were reverted; the baseline source is unchanged. Queue additions were applied; the existing 1.14 `[?]` marker was left for Claude.
- On the restored source, `pnpm check --fast` ended with `Hepsi geçti.`

### 2026-11-01 — P-25: 1.14 latency acceptance needs a Claude decision
- Test-first: the missing load fixture failed to compile, then the real server/daemon, fake shell, P-256 phone, signed pairing and seeded 10% poll-loss test ran.
- All 1,000 intent IDs had one successful ack and one unique shell execution in 76.31 s; p50=1,998 ms and p95=3,000 ms. The stated p95 <1,000 ms acceptance failed.
- The initial fast gate passed; neither race nor full gate was claimed for the failed card. Both new test files were reverted, leaving the original product unchanged.
- Claude decides the exact transport or load acceptance adjustment in P-25; the first agent queue has no other open card.

### 2026-11-01 — 2.6: Android share target for files and links
- Red/green: four IndexedDB inbox tests first failed on the missing module, then passed; the server share redirect first returned 404, then 303; both server acceptance tests passed.
- Phone production build emitted root-level `sw.js`; full Go race, contracts, TypeScript, Vitest and Cargo checks passed with the full gate ending `Hepsi geçti.`.
- Supporting wiring outside the listed files: `App.tsx` handles pairing-safe share launch and the Tools install prompt; `LinkSheet.tsx` accepts the prefilled shared URL.
- Filled gaps (Doldurulan boşluklar): the optional Tools card uses existing theme tokens for padding, border, spacing and the phone touch target; no new visual vocabulary was introduced.
- Self-review cosmetics: file confirmation reuses the existing paper sheet, icon and button classes; 390 px physical/browser visual review remains with Claude.
- Self-review usability: files need confirmation before existing upload (including the 20 MiB warning); links prefill the existing sheet, unusable shares show a four-second message, and installation remains optional.
- Self-review Turkish: all five share UI strings were copied exactly from the 2.6 card; the release note is preserved.
- Self-review correctness/security: no cache or offline storage of pages; shared file names stay on the phone; inbox entries expire after ten minutes and are deleted on read; real Android/ETAP field acceptance remains [~].

### 2026-11-01 — 2.7: confirmed phone URLs in the board browser
- Red/green: four phone URL tests failed without the module, then passed (HTTPS prefix, blocked schemes, length and hostname).
- Two Rust acceptance tests passed; 60 kumanda tests, both TypeScript checks, phone production build, standard and field-test Rust checks passed.
- The full gate passed Go race, contracts, TypeScript, Vitest and Cargo and ended `Hepsi geçti.`.
- Self-review cosmetics: phone uses existing 2.5v Send classes without CSS changes, and board notice uses the existing token styles; real 390 px visual check pending Claude.
- Self-review usability: file/link/photo buttons, clipboard, confirmation hostname, board opening feedback (3 s) and spawn failure (5 s) are wired; actual ETAP field check remains [~].
- Self-review Turkish: seven new phone/board phrases copied exactly from the card; the 2.7 release line is preserved for the commit.
- Self-review correctness/security: HTTP/HTTPS only, 2048 limit and no whitespace/control chars in Rust; URL not logged or stored in BoardState; the browser is system-selected.

### 2026-11-01 — D75: one-path browser exception in protected guards
- Scratch guard 1: `xdg-open` in `apps/sahne/src/x.ts` was rejected before and after the fix.
- Scratch guard 2: one `std::process::Command::new("xdg-open")` in `apps/sahne/src-tauri/src/link.rs` was rejected before and allowed after the fix.
- Scratch guard 3: two such calls in `link.rs` were rejected; another opener alongside the allowed call was also rejected.
- Audit scratch: the exact link call was allowed, other files, raw `xdg-open` and mixed methods were rejected. No scratch files were committed. Both JS syntax checks and the full gate passed (`Hepsi geçti.`).
- Self-review cosmetics: no phone, board or theme visuals changed.
- Self-review usability: the approved opener can be introduced by card 2.7, not by this guard-only card.
- Self-review Turkish: no new product copy; existing violation text preserved.
- Self-review correctness/security: one literal is removed only for the `link.rs` guard scan, while duplicate calls and all other viewer hand-offs remain forbidden.

### 2026-11-01 — D74: accurate send states, accessible controls and Bag time
- Red/green acceptance: `dedup reports full progress` failed at 0% then passed at 100%; `keeps sentAt when a reopened item gets a new material id` failed before the shared Bag replacement method and then passed.
- The 56 phone tests and TypeScript typecheck passed; the full gate passed all Go race, contract, TypeScript, Vitest and Cargo checks, ending `Hepsi geçti.`.
- Self-review cosmetics: existing Claude-styled classes and CSS remain unchanged; 320/390 px visual verification awaits Claude.
- Self-review usability: preparation, dedup and offline waiting have correct feedback; page and zoom controls have clear labels, and Bag shows the original send time.
- Self-review Turkish: all six new visible strings are copied exactly from the D74 card; Bag time uses `tr-TR` formatting.
- Self-review correctness/security: upload ticket and size limits remain unchanged, sentAt stays in session memory, and reopening with a new material ID preserves it.

### 2026-11-01 — Audit 2026-11-01-02 (Claude)
- Range audit/2026-11-01-01..7db3810 (D73v, D70, D71, D72, D50, 2.5, P-24): one card per commit, trailers right, full gate `Hepsi geçti.`, CI green. D70/D71/D72/D50 match their cards.
- Visual (390/320 px): the Bag broke names letter by letter and pushed "Tekrar aç" off screen (`.tp-btn` width 100%) — fixed in 2.5v; a disabled "Web adresi gönder" was visible — hidden until 2.7 (user).
- User decisions: P-24 → narrow guard exception (D75, user approves the protected-file change); the phone paper loses its red margin line (D76v, "kafa karıştırıyor").
- During the audit the user also asked to replace the "Geliştiren" label and the big GIF with a modern animated signature → D77v (Claude).
- New cards: D74 (send states), D75 (guard). Queue: D74, D75, 2.7, 2.6, 1.14.
- OLASI (not a card): the system round and a release install can both run `apt-get update`; a release would then fail with `apt-update-failed` and retry on the next 2-minute timer — acceptable, watch on the field.

### 2026-11-01 — P-24: approved browser opener blocked by guard
- 2.6 was deferred under the explicit queue dependency rule because `LinkSheet` and `normalizeUrl` belong to later card 2.7.
- 2.7 phone URL tests (four) and Rust validation tests (two) passed; `cargo check` and both TypeScript checks passed.
- The mandatory fast gate failed at `scripts/guards.mjs:62`: literal `xdg-open` is forbidden unconditionally, despite the user-approved exception in `AGENTS.md:306` and literal 2.7 card.
- `scripts/audit.mjs:84` has the same unconditional restriction. Neither security check was changed or bypassed.
- Every 2.7 source, CSS, Rust, test and theme change was reverted using Talvora patches; only P-24 documentation remains.
- Claude must decide a guarded HTTP/HTTPS-only exception or amend the prescribed card; 1.14 remains the next independent queue card.

### 2026-11-01 — 2.5: phone file, camera and lesson Bag sending
- Red/green: new prepare, upload and Bag test files were initially missing; 18 acceptance tests now pass, including bitmap resizing, SHA-256, HTTP/progress, CloudLink upload ticket timeout and dedup/invalid-state recovery.
- Added browser file/camera pickers, exact 2.1 extension acceptance, JPEG downscaling, 20/90 MiB limits, ticketed XHR upload, progress and incoming/opened states; filename stays on the phone.
- Content controls use existing signed intent ACK handling; the in-memory Bag keeps ten sends, preserves the Blob and retries an invalid-state reopen.
- The web-address button is present but disabled until the separately authored 2.7 LinkSheet/browser logic; the later 2.6 Android Share Target is not part of this card.
- Phone tests, TypeScript and production build passed; the full gate passed Go race, contracts, TypeScript, Vitest and Cargo and ended `Hepsi geçti.`. Real phone and ETAP checks remain [~].
- Self-review cosmetics: plain existing theme classes and tokens only; visual 320/390 px verification pending Claude, including any required 2.5v design.
- Self-review usability/Turkish: feedback for upload, conversion and opening, content control actions and in-memory reopen; new Turkish copy comes verbatim from the card.
- Self-review correctness/security: server receives ext/size/SHA-256 but never filenames; file Blobs are not persisted, and upload responses are checked before sending.

### 2026-11-01 — D50: board online threshold follows the poll hold
- Red `TestControllerBoardOnlinePollHoldBoundaries` failed for online at 65 s with a 25 s hold and at 130 s with a 90 s hold under the old fixed 60 s rule.
- Applied the prescribed `max(60*time.Second, s.cfg.PollHold+40*time.Second)` expression in `controllerBoardOnline`, exactly as amended by P-23.
- Green regression verified 25 s hold: online at 65 s, offline at 66 s; 90 s hold: online at 130 s, offline at 131 s.
- `go test -race ./internal/server/` and the full gate passed, ending `Hepsi geçti.`.
- Context7 verified Go built-in `max` and the `time.Duration` unit arithmetic against the official Go specification.
- Self-review cosmetics/usability/Turkish: no screens or interface strings changed; phones no longer see healthy long-polling boards as offline solely because of the fixed timeout.
- Self-review correctness/security: board authentication, lease handling, the polling transport and the 30 s last-seen write throttle remain unchanged.

### 2026-11-01 — D72: protect recent material from global spool eviction
- Red test confirmed an offered upload evicted another board's 10-minute-old file; green tests protect that file and still evict a 20-minute-old file.
- The `offer` eviction loop now skips items younger than `spoolEvictMinAge = 15 * time.Minute`; a full spool returns `errSpoolFull`. The `sweepLocked` routine and 8-hour retention are unchanged.
- The pre-existing `TestSpoolLimitsAndSweep` fixture now uses one-hour-old material so its eviction assertions remain valid under the new protection.
- `go test -race ./internal/server/` passed. The first full gate hit the known unrelated Windows board TempDir cleanup race already recorded in the D63 finding; the second full gate passed and ended `Hepsi geçti.`.
- Context7 confirmed Go `time.Time.Sub` returns an elapsed `time.Duration` for the exact 15-minute comparison.
- Self-review cosmetics/Turkish: no UI screens, visual design or product strings changed.
- Self-review usability/security: fresh lesson files remain downloadable while space exhaustion uses the existing error path; no spool capacity, authentication or cleanup-policy changes beyond the card.

### 2026-11-01 — D71: recover from damaged application update state
- The red `TestRoundRecoversFromDamagedState` showed a malformed `state.json` stopped the signed release check before the manifest request.
- The green test verified a completed release install, a fresh valid `state.json`, and the original corrupt bytes preserved in `state.json.bad` even when an older archive existed.
- Only JSON parse failures are recovered; other file read errors keep their existing error path. Archiving failures also return an error rather than discard the corrupt original.
- Context7 confirmed Go `os.Rename` replaces an existing non-directory destination on the supported systems.
- Full gate passed Go race, contracts, TypeScript, Vitest, Cargo and ended `Hepsi geçti.`.
- Self-review cosmetics/usability/Turkish: no interface or wording changes; the recovery runs automatically and logs a single English warning.
- Self-review correctness/security: existing signed-manifest verification, recovery safeguards and update permissions remain unchanged.

### 2026-11-01 — D70: independent package-by-package Pardus system updates
- Red/green: the standalone system tests first failed for missing SystemRound/state fields; exact download, simulation, per-package install and cleanup order, pause/resume, invalid package names, low disk, separate state and cooldowns passed after implementation.
- App release checks no longer run system upgrades; a separate root oneshot unit and hourly timer are included in the Debian package, while board self-test reports the status and remaining package count.
- Supporting file `cmd/tahtapilot-update/main_test.go` was required to test the card's unknown-argument exit code 2; this is the only added test file outside the card's explicit files list.
- Update and board Go race tests, Linux vet, gofmt, shell syntax, and full gate all passed, ending `Hepsi geçti.`; physical ETAP 23 verification remains [~].
- Self-review cosmetics: no new screens, layouts, fonts, colours or animations.
- Self-review usability: no prompts or automatic reboot; phone control stops the round between packages, and TahtaPilot release checking has its own unit.
- Self-review Turkish: no UI strings changed; technical logs remain in English as required.
- Self-review correctness/security: simulated package names are validated before any install, package removal is disallowed, state/status writes are atomic, and failure/cooldown guards remain in place.

### 2026-11-01 — D73v (Claude): three visual fixes on the phone
- Pairing screen A: the scanning ruler spans only the mini board and no longer crosses the corner brackets. Live: the timer ring uses `formatClock` (`2:59`, as on the board) instead of `02:59`. Tools: timer tiles show `tools.timerHint` "Tahtada geri sayım" instead of repeating "Sayaç".
- Checked in the browser at 390 × 844 (pairing, Tools, Live with a running timer); fast gate `Hepsi geçti.`

### 2026-11-01 — Audit 2026-11-01-01 (Claude): deep audit, bug hunt and visual check
- Range `audit/2026-10-31-22..a7b14d3`, 16 commits (D48, D49, D57–D69, P-23). Every card matches its text; full gate `Hepsi geçti.` with Go race tests; CI green (runs take 12–17 min with the release jobs).
- User decision (audit question): Pardus updates stay automatic but go package by package in their own service → D70; the D57 design blocked TahtaPilot releases for up to 3 h and was unsafe on abrupt power-off. ADR 0013 amended.
- Bug hunt: a damaged `state.json` stopped all updates (D71); spool eviction could delete a file another board had not fetched (D72). P-23 decided (option 1).
- Visual check on the phone at 390 px (pairing, Live, Tools): three fixes for Claude (D73v). The board shell needs Tauri and cannot be opened in a browser; its scenes were checked through the phone preview.

### 2026-11-01 — P-23: D50 formula conflicts with acceptance boundaries
- Starting fast gate passed (`Hepsi geçti.`), with a clean repository after origin fast-forward sync.
- Red first: with a 90-second hold and a 130-second-old timestamp, the existing 60-second rule reported offline.
- After the literal D50 code change, the 25-second hold at age 61 reported online, while the card requires offline; the formula computes 65 seconds.
- Controller code and the new test file were reverted using the source editor; the discrepancy is recorded under P-23 for a decision.
- Self-review cosmetics/usability/Turkish: no delivered application or interface change; existing behavior retained.
- Self-review correctness/security: no online-status threshold was silently changed; card acceptance remains pending.

### 2026-11-01 — D57: silent Pardus system updates outside phone control
- Red/green fake-runner acceptance: active use, 24 h success / 6 h attempt guard, low disk, exact four-command upgrade, failure short-circuit, independent 3 h timeout.
- The updater records atomic 0644 system status, permits package upgrades without removal or automatic restart, and keeps app-release behavior separate.
- Board self-test now reports the ninth `system` check, including missing/upgraded/failed/low-disk and pending-restart details; server accepts nine checks, rejects ten.
- Focused Go race (update/board/server), Linux vet, gofmt, and full gate passed, ending `Hepsi geçti.`; real ETAP field remains [~].
- Self-review cosmetics: no screen, loading state or styling changed; no visual regression introduced.
- Self-review usability: idle board system updates are automatic, status is remotely observable, and active phone lessons are guarded.
- Self-review Turkish: no UI strings changed; release note copied verbatim into the commit.
- Self-review correctness/security: verified Go cancellation and Debian apt behavior; package removal/reboot commands absent, fake-runner and race tests green.

### 2026-11-01 — D58: install app releases during phone control
- Red/green `TestUpdaterInstallsReleaseWhileBoardIsInUse`: a new signed release no longer ends in `deferred-in-use` during an active lesson.
- Replaced D53 deferral tests: `inUse()` requires fresh active status (including 120 s boundary); dependencies wait during phone control and run when idle; rollback still works during a lesson.
- Update package Go race and Linux vet passed; full gate Go race (76.4 s), contracts, TypeScript, Vitest and Rust passed, final `Hepsi geçti.`
- Self-review cosmetics: no visible styles or strings changed; [~] visual check pending (Claude) on a real board.
- Self-review usability: app releases install during control, while separate dependency updates remain deferred when in use.
- Self-review Turkish: no product copy changed; prescribed release note copied verbatim into the commit.
- Self-review correctness/security: signed manifests, health checks, rollback and board in-use tracking preserved; physical ETAP installation not tested.

### 2026-11-01 — D49: recover from half-installed packages
- Red/green: renamed `TestUpdaterKeepsPackageAfterInstallFailure` to `TestUpdaterInstallFailureWithUntouchedPackageRetriesLater` and added half-installed rollback plus restricted-dpkg tests; package status/query and rollback initially failed, then passed.
- Fake runner verifies `ii |` old version retries, while `iF |` new version triggers `dpkg --configure -a` then cached `apt-get --allow-downgrades`; unsuccessful release is recorded.
- Update package Go race and Linux vet passed; full gate Go race (78.3 s), contracts, TypeScript, Vitest and Rust passed, ending `Hepsi geçti.`
- Self-review cosmetics: no presentation, loading or error screen changed.
- Self-review usability: untouched install errors retain retry; half-installed failures invoke recovery without teacher action.
- Self-review Turkish: no UI strings changed; prescribed release note will be copied verbatim in the commit.
- Self-review correctness/security: only `dpkg --configure -a` is permitted; cached previous package, existing apt flags and health-check rollback are retained. No physical ETAP install was run.

### 2026-11-01 — D48: failed phone intents are not replayed after reconnect
- Red/green `an intent rejected after 10 s is not sent again after reconnect`: an intent queued before first ready rejects with noAck at 10 s and is no longer sent on ready.
- Existing `rejects with noAck after 10 s but keeps the intent pending` had its resend expectation changed to not sent; all 14 CloudLink and 36 kumanda tests passed.
- Full gate passed Go race (77.7 s), contracts, TypeScript, Vitest and Rust; final `Hepsi geçti.`
- Self-review cosmetics: no UI elements or styles changed; [~] visual check pending (Claude).
- Self-review usability: failed commands no longer cause delayed board actions; a pending command before its first ready still sends within 10 s.
- Self-review Turkish: no product copy changed; prescribed release note will be copied verbatim in the commit.
- Self-review correctness/security: only the timeout removes its pending ID; pre-timeout retry, acknowledgment and connection behavior stay unchanged.

### 2026-11-01 — D69: accept iPhone MOV as video end to end
- Red/green: `TestSniffMOVHeaders` accepts `ftyp qt  ` and `moov` but rejects PDF; `TestMaterialMOVMediaMapping` returns video/mov; Rust `vault::tests::maps_media` resolves `.mov` to video.
- Contracts passed; protocol 37 tests passed; targeted server and board Go race passed; Rust vault test and cargo check passed.
- Full gate: Go race 74.6 s and every step passed, final `Hepsi geçti.`
- Self-review cosmetics: no styling or UI text changes; [~] real ETAP video visual/field check pending (Claude/user) after 2.5.
- Self-review usability: video extension is consistent across upload, schema, spool, board media and Sahne vault.
- Self-review Turkish: no product-facing strings modified.
- Self-review correctness/security: only prescribed MOV atoms are accepted, other signatures and limits are unchanged, no transcoding or new formats added.

### 2026-11-01 — D68: connect the controller to the last scanned board
- Red/green `TestControllerConnectsToLastScannedBoard`: after A and B approvals then A rescan, the old socket reported `Board B`; the updated code reports A's `Board` name with approved redemption.
- Server `go test -race -count=1 ./internal/server/` passed (54.0 s); full gate Go race (70.7 s), TypeScript, Vitest, Rust and all checks passed, ending `Hepsi geçti.`
- Self-review cosmetics: no UI/layout changes; **[~] visual check pending (Claude)** for the board name shown on the phone.
- Self-review usability: rescanning an already paired board immediately selects that board on the next controller connection.
- Self-review Turkish: no product-facing copy changed; prescribed Turkish release note preserved verbatim.
- Self-review correctness/security: approval order is updated inside the existing transaction; same-second SQL ordering is deterministic; approval status, leases and authentication unchanged.

### 2026-11-01 — D67: prepared files reach ready after cleanup errors
- Red/green `TestMaterialSweepFailureStillNotifiesReady`: the new injectable sweep hook was absent before the fix (compile red); injected cleanup failure now keeps the PDF and delivers `[downloading ready]`.
- Board `go test -race -count=1 ./internal/board/`, Linux `go vet ./internal/board/`, gofmt and full gate passed; full Go race 67.5 s, final `Hepsi geçti.`
- Self-review cosmetics: no new elements or styling; **[~] visual check pending (Claude)** for the existing prepared/ready states.
- Self-review usability: best-effort source/vault cleanup no longer blocks readiness once the file is prepared.
- Self-review Turkish: no product text changed.
- Self-review correctness/security: file permissions failure reports `failed/convert`; cleanup warnings are nil-logger-safe; downloads, conversion, vault limits and notice format unchanged.

### 2026-11-01 — D66: accept split UTF-8 characters at the TXT sniff boundary
- Red/green `TestSniffTxtCutCharacter`: split two-byte and three-byte UTF-8 suffixes were rejected before the exact fix and accepted after.
- Invalid 0xff, NUL and existing file signatures retain their rejection/acceptance behavior; only a truncated last rune in a 512-byte TXT prefix is ignored.
- Server `go test -race -count=1 ./internal/server/` passed (58.7 s); full gate Go race (85.9 s) and all steps passed, final `Hepsi geçti.` after test gofmt correction.
- Self-review cosmetics: no markup, layout or visual changes.
- Self-review usability: valid Turkish UTF-8 text uploads avoid intermittent rejection at the boundary.
- Self-review Turkish: no product-facing strings changed.
- Self-review correctness/security: original UTF-8 and NUL checks plus every other file signature remain unchanged.

### 2026-11-01 — D61: distinguish unprepared self-test files and stage disconnects
- Red/green `TestSelftestStageUnpreparedFiles` and `TestSelftestStageSendError`: both reported `no answer from the stage` before the fix; now report the prescribed distinct details.
- Preparation failure never sends to stage; send failure removes three temporary vault files; existing success and timeout tests remain green.
- Board `go test -race -count=1 ./internal/board/` and Linux `go vet ./internal/board/` passed; full gate Go race 73.8 s, final `Hepsi geçti.`
- Self-review cosmetics: no UI or design modifications; Visual: none.
- Self-review usability: remote diagnostics identify actual preparation or stage connection failures rather than an incorrect timeout.
- Self-review Turkish: no product-facing strings were changed.
- Self-review correctness/security: stage success, timeout, response validation, sending conditions and unconditional vault cleanup preserved.

### 2026-11-01 — D60: ignore stale media playback rejection
- Red/green delayed-play checks: stale AbortError no longer dispatches pause; stale decode failure no longer sets error; both active-error behaviors preserved (4 scenarios).
- Sahne Vitest: 44 tests across 11 files passed; Sahne TypeScript passed; full Go race and all other gate steps passed, ending `Hepsi geçti.`
- Self-review cosmetics: no changes to markup, classes or UI design.
- Self-review usability: switching files or pausing cancels obsolete playback failure side effects.
- Self-review Turkish: no product text changed; commit release note copied from the card.
- Self-review correctness/security: only playback effect liveness and cleanup changed; error classification, dependencies, handlers and controls untouched.
- Visual: none.

### 2026-11-01 — D65: full gate runs Go race checks like CI
- Red/green configuration assertion: `--fast` still uses `go test ./...`; the full gate now runs `go test -race -count=1 ./...`.
- Fast gate `Hepsi geçti.`; full gate completed in 93.8 s, Go race step 76.7 s, final line `Hepsi geçti.`
- Self-review cosmetics: no product UI, layout or visual changes.
- Self-review usability: fast checks remain quick; full local checks now catch the race failures that CI can detect.
- Self-review Turkish: no visible product strings changed.
- Self-review correctness/security: only the prescribed Go step's name and arguments changed; other gate steps and CI remain intact.

### 2026-11-01 — D64: publish only product changes and show real release notes
- Red/green `TestPageHistorySkipsReleasesWithoutNotes` (2 real, 3 fallback-only, 1 without bullets); existing page tests and release Go race passed.
- Extracted Bash scope case: all 8 specified paths classified correctly; both changed workflow run blocks passed `bash -n`, YAML validation passed; full gate `Hepsi geçti.`
- Self-review cosmetics: LATEST format, template wording and markup unchanged; only empty history rows are removed.
- Self-review usability: tooling-only commits no longer trigger releases; the page uses meaningful notes from up to 30 releases and TRT dates.
- Self-review Turkish: existing Turkish fallback string matched exactly; no new UI text introduced.
- Self-review correctness/security: signing, manifest, version step and note generation untouched; filter precedes sort and ten-row truncation.
- [~] Claude-owned next-live-release/page verification pending; local Windows Git Bash ignores the named Europe/Istanbul time zone (UTC-3 works), unlike the intended Ubuntu runner.

### 2026-11-01 — D59: correct signature wait for fast board clocks
- Red/green `TestSignTimeFastBoardClockDoesNotSpin`: 2,268,356 clock reads before the one-line change, at most 5 after; full board `go test -race -count=1`, Linux vet and full gate `Hepsi geçti.`
- Self-review cosmetics: no UI or visual changes.
- Self-review usability: repeated same-path requests wait for the next corrected signature second without a CPU spin.
- Self-review Turkish: no product strings changed.
- Self-review correctness/security: signature format, corrected time, per-path map, mutex and context cancellation remain unchanged; wait is bounded to 1 ms–1 s.
- The actual ETAP 23 field retry/pairing check remains pending under D42; not claimed as physically verified.

### 2026-11-01 — D63: retry self-test handled marker writes
- Red/green `TestSelftestHandledMarkerRetriesWrite` (three injected write failures, fourth succeeds), 20 repeated Windows race runs for both marker tests, full board race and Linux vet passed; final full gate `Hepsi geçti.`
- Self-review cosmetics: no user interface or design changes.
- Self-review usability: short retries persist the requested marker without waiting for another request or rerunning the complete self-test.
- Self-review Turkish: no product strings changed.
- Self-review correctness/security: ten bounded attempts with cancellable 50 ms waits preserve the existing stored marker and reporting behavior.
- Out-of-card issue: parallel daemon temporary-directory cleanup failed on one gate run; second gate passed, finding filed for Claude.

### 2026-10-31 — Audit 2026-10-31-22 (Claude): full code audit; P-21, P-22 decided; D63–D69
- Range `audit/2026-10-31-20..ef4b62b`: B1, D45, D62 accepted (B1 did not fix the cause, see D63). Local full gate and `go test -race -count=1 ./...` green; CI green on every commit.
- Whole-project read (server auth, pairing, controller, queue, spool, update mirror; board transport, material, self-test, updater; phone link; live phone page at 375 px). Verified findings: Windows rename vs reader stalls the self-test marker (D63, root cause of P-21); tooling-only release 0.100, note-less table rows, UTC LATEST date (D64); local gate without race (D65); Turkish `.txt` refused when byte 512 cuts a character, about one file in four (D66); cleanup error leaves "converting" (D67); a phone paired with two boards controls the board approved last, not the one scanned (D68); iPhone `.mov` rejected (D69).
- User decisions (2026-10-31): last scanned board wins; the page table hides note-less releases; `.mov` accepted as video. Card 2.5/2.6 pickers now include `video/quicktime`; PROTOCOL.md updated for D68.
- Look-ahead: D58 restores immediate installs (the D53 12-hour deferral is still live until then).

### 2026-10-31 — P-22: one-time cross-cutting anomaly audit
- User-requested one-time read-only investigation; no product, CI, test, security or repository settings changed.
- Findings: a report callback precedes durable self-test markers and error retry can stall; B1's longer deadline did not resolve the failing board race gate (P-21).
- Read-only D62-path filter check returned `publish=true` for a CI/release-tooling-only change; latest-release UTC date can disagree with its TRT history row.
- The local full gate runs plain Go tests while CI requires `-race -count=1`; all four evidence-backed findings and explicit repair decisions are filed as P-22 for Claude.
- Existing D59 [?] remains unchanged; D60 is the next open implementation card after this one-off report.

### 2026-10-31 — P-21: D59 blocked by an unrelated self-test race failure
- Initial fast gate passed; D59 regression first failed with 1,446,258 clock reads and passed after the exact one-line fix. Focused race test and Linux vet also passed.
- Mandatory full board race test failed: `TestSelftestRequestArrivingDuringRunIsQueued` retained the prior handled marker after 10 seconds; a 10-repeat focused race run reproduced the failure.
- D59 source and test changes reverted; no D59 delivery or full-gate success claimed. The failure requires files outside D59's scope.
- P-21 requests a separate baseline repair or an explicit amended card. D59 awaits Claude; D60 is the next open card.

### 2026-10-31 — D62: publish only product changes and generate release history
- Red/green `TestPageHistoryFromReleases` and `TestPageHistoryEmptyKeepsTemplate`; release Go race passed; all three modified workflow shell blocks passed `bash -n` and YAML validation; full gate `Hepsi geçti.`
- Self-review cosmetics: no template wording, markup or release title changed; table uses existing formatting.
- Self-review usability: test-only changes do not publish; release notes deduplicate teacher-facing lines; the page reads published releases directly.
- Self-review Turkish: existing product strings preserved; the specified fallback release note is copied verbatim.
- Self-review correctness/security: versioning, signing and manifest untouched; invalid tags excluded, newest ten sorted and timestamps converted to TRT.
- Live GitHub release/page validation: [~] Claude-owned; no deployment or GitHub settings changed here.

### 2026-10-31 — Claude: release faults found, D62; user decisions on releases
- User report: the version number keeps rising but the release seems unchanged. Found: 0.098 came from a test-only commit (no product change); release notes are commit subjects; the page's release table reads an empty `CHANGELOG.md` ("Henüz sürüm yok.").
- User decisions (2026-10-31): no release without a product change; each card carries a Turkish `Sürüm notu:` line that goes into the commit and the release notes; the page's release table fills itself from the releases. AGENTS.md §8 and the commit row updated; open user-visible cards got their release note lines.

### 2026-10-31 — D45: remove orphan upload parts at server startup
- Tests: `TestSpoolRemovesOrphanParts` failed before the change and passed after; server `go test -race -count=1` passed; full gate ended `Hepsi geçti.`
- Self-review cosmetics: no UI or visual changes.
- Self-review usability: interrupted root-level `.part` uploads are cleaned on restart; board folder files remain intact.
- Self-review Turkish: no product text changed.
- Self-review correctness/security: only regular root files ending in `.part` are removed; removal errors are ignored silently as prescribed.
- Filled gaps: none.

### 2026-10-31 — B1: stabilize the self-test request marker assertion under load
- Initial fast gate failed once: `TestSelftestRequestArrivingDuringRunIsQueued` still saw handled `1793394000` after the third report; 10 focused repeats and the second fast gate passed before this test-only adjustment.
- The marker polling deadline changed from 3 to 10 seconds, retaining the same final handled-value assertion and 5 ms polling interval.
- Tests: ten focused Go race repetitions passed, and the full gate ended `Hepsi geçti.`
- Self-review cosmetics: no visual changes; usability: runtime and user workflows unchanged.
- Self-review Turkish: no product strings changed.
- Self-review correctness/security: the durable marker is still mandatory; test-only timeout tolerance changed, no application or safety logic changed.
- Filled gaps: none.

### 2026-10-31 — Audit 2026-10-31-20 (Claude): D42, D55, D44, D38, D40 accepted; P-20 decided; D59–D61
- Range `audit/2026-10-31-19..8779347`, 6 commits; full gate `Hepsi geçti.` (Claude's own run), CI green for every card commit. Commit texts Turkish and human, one card per commit, self-review blocks present and honest.
- Audit script KRİTİK `t.Skip` in `convert_test.go` is the card's Linux-only guard (D44 Acceptance), not a skipped red test; CI on Linux ran it green → D44 field line closed.
- P-20: intermittent connector refusal, no rule broken by the agent; D45 reopened unchanged.
- D59: `signTime` wait uses the raw clock against the corrected second → busy loop on fast board clocks. D60: an overtaken `AbortError` from the previous file dispatches a stray pause. D61: misleading `stage` detail when files were never prepared.
- D40 visual approved (no new visual state). No new strings in this range; nothing to check for Turkish.

### 2026-10-31 — D40: distinguish blocked playback from a broken media file
- Tests: two red/green regressions, Sahne 44 tests, TypeScript and full gate `Hepsi geçti.`
- Self-review cosmetics: no new layout, icon, string or animation; existing pause control remains.
- Self-review usability: rejected autoplay or aborted playback dispatches `content.pause` instead of showing a file error.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: only DOMException NotAllowedError/AbortError pauses; other failures and media `onError` remain unchanged.
- Visual: [~] stage autoplay refusal and pause state pending Claude review.
- Filled gaps: none.

### 2026-10-31 — D38: serialize daemon intents behind content vault lookup
- Tests: red/green two queue regressions, Sahne 42 tests, TypeScript and full gate `Hepsi geçti.`
- Self-review cosmetics: no UI or visual state changed.
- Self-review usability: later controller intents wait until the content vault check completes; non-intent frames stay immediate.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: vault validation and ACK text remain unchanged; task failures do not block later tasks; board-handle dispatch is unchanged.
- Filled gaps: none.

### 2026-10-31 — D44: terminate timed-out LibreOffice process groups
- Tests: red/green `prepareOffice` test, existing Office conversion/timeout tests, board Go race, Linux vet and full gate `Hepsi geçti.`; Linux child-process test skipped on Windows [~].
- Self-review cosmetics: no screens, animations, loading states or other visuals changed.
- Self-review usability: the Linux process-group cancellation targets soffice descendants that could otherwise retain the shared LibreOffice profile.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: Linux `Setpgid` and negative-PID `SIGKILL` follow the card; `WaitDelay` is five seconds, non-Linux remains a no-op and existing environment arguments are unchanged.
- Field: a Linux/Pardus runtime test must still confirm `kill -0` fails for the background child after timeout [~].
- Filled gaps: none.

### 2026-10-31 — D55: verify stage PDF, video and audio through the self-test
- Tests: red/green Go stage response/timeout and vault cleanup, server report, Stage media/error/20-second timeout/missing entry and strict IPC tests; board/server Go race, Linux vet, Sahne 40 tests, TypeScript and full gate `Hepsi geçti.`
- Self-review cosmetics: no new UI, overlays, audio playback, animations or visible scene changes.
- Self-review usability: the existing self-test reports actual WebKit PDF pages and detached media readiness without interrupting the lesson.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: a trusted shell returns the IPC result; files are atomically written with 0644 and removed on success/timeout; 60-second daemon and 20-second media limits apply.
- Verification: Windows file permissions are not POSIX-readable, so 0644 assertions run on POSIX; physical ETAP 23 playback and cleanup remain [~].
- Filled gaps: none.

### 2026-10-31 — D42: unique signature seconds for each board request path
- Tests: new red/green `signTime` tests for matching/different paths and cancellation; both P-19 clock tests, board Go race, Linux vet and full gate `Hepsi geçti.`
- Self-review cosmetics: no screen, animation, loading or error presentation changes.
- Self-review usability: a repeated download or invite request no longer reuses the prior second's identical signature.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: eight board signing call sites use the shared mutex and cancellable clock; server replay protection and signed canonical bytes remain unchanged.
- P-19: only `clock_test.go` fake local and server times advance together per request, preserving clock-skew and callback checks.
- Field: real ETAP 23 request retry and pairing verification remain [~] in Monday's existing test.

### 2026-10-31 — Audit 2026-10-31-19 (Claude): D54, D56, D39, D41, D43, D47 accepted; P-19 decided
- Reviewed against the cards: D54 (retry forever, signed `selftest` repeat with durable marker, `field selftest` line), D56 (no dependency upgrade while deferred; in-use restored from the snapshot's controller), D39 (invite reset when the QR view closes), D41, D43 (both approval paths), D47 (5-minute auto-reject, cleanup on change). All match.
- Re-ran here: `go test -race` board/server/update green, sahne 35 and kumanda 35 tests green. Note: the daemon tests failed once only because this container still had `/usr/share/tahtapilot/build.json` from Claude's own end-to-end run (the self-test then wrote into the test's temp dir after `Run` returned); removed, green. Not a product bug — on a board the process exits with the daemon.
- P-19: Option 1 (advance the fixture clocks; strict `signTime` unchanged); D42 back to `[ ]` with `clock_test.go` in its files.
- Findings closed: Dependabot `glib` reminders (P-9 stands: accepted risk, re-check at Tauri upgrades and before Kapı 1); SECURITY.md §6 file list updated to the 2.1 extensions.
- Queue: D42 next (needed for Monday), then D55 and the rest.
### 2026-10-31 — P-19: D42 frozen-clock test contradiction
- Baseline fast gate passed before selecting D42; no D42 code or tests were modified.
- `internal/board/clock_test.go:45-57,85-95` uses frozen fake clocks for repeated signed Receive calls, conflicting with D42's strict per-path timestamp progression.
- D42 marked [?] pending a test-fixture scope or timestamp-behavior decision from Claude; other cards can proceed.
- Self-review cosmetics/usability/Turkish: no product UI or strings changed.
- Self-review correctness/security: no signature implementation, replay cache or verification rule was weakened.
- Filled gaps: none.

### 2026-10-31 — D47: expire unanswered approval cards after five minutes
- Tests: red/green QR lifetime assertion (300000 ms), Sahne Vitest 35 tests, Sahne TypeScript and full gate `Hepsi geçti.`
- Self-review cosmetics: the existing approval card, underlying scene and all visual states are unchanged.
- Self-review usability: an unanswered card closes after the server pairing lifetime, allowing the board's existing scene to return.
- Self-review Turkish: no user-facing strings were added or changed.
- Self-review correctness/security: the existing `approval.decide` path sends `accept: false` only for the active pairing; timer cleanup handles dismissal and ID replacement.
- Field: Claude visual verification and a physical ETAP 23 five-minute pairing timeout remain [~] in the existing Monday field test.
- Filled gaps: none.

### 2026-10-31 — D43: remember approval before the phone ready screen
- Tests: red/green assertion covering both approved branches, Kumanda Vitest (35 tests), Kumanda TypeScript, full gate `Hepsi geçti.`
- Self-review cosmetics: ready screen layout, empty/error states, animations and buttons remain unchanged.
- Self-review usability: a reload after board approval keeps the paired flag without requiring a second QR scan.
- Self-review Turkish: no user-facing string or theme copy changed.
- Self-review correctness/security: only approved responses write `tp.paired`; rejected and expired paths, existing button write, URL replacement and `onStart` remain unchanged.
- Field: Claude visual review and a real-phone ready-screen reload remain [~] under the existing Monday test.
- Filled gaps: none.

### 2026-10-31 — D41: close manual QR mode after a board pairing decision
- Tests: focused red/green decision-branch assertion, Sahne Vitest 34 tests, Sahne TypeScript, full gate `Hepsi geçti.`
- Self-review cosmetics: existing QR, approval card and every visual state remain unchanged.
- Self-review usability: the manual QR view ends when the board accepts the pairing decision, without requiring a second close action.
- Self-review Turkish: no UI copy changed.
- Self-review correctness/security: `setManualUntil(null)` executes only after `out.ack.ok` and the existing decision frame; no change to pairing validation or transport.
- Field: Claude visual review and real ETAP 23 pairing check remain [~] in the existing Monday field test.
- Filled gaps: none.

### 2026-10-31 — D39: clear the previous invitation when the QR view closes
- Tests: red/green focused QR-effect assertion, Sahne Vitest (34 tests), Sahne TypeScript, full gate ending `Hepsi geçti.`
- Self-review cosmetics: the existing QR card design, empty white sheet, error presentation and refresh timing are unchanged.
- Self-review usability: a closed QR view clears the old URL and timestamps, so reopening waits for a fresh invitation.
- Self-review Turkish: no user-facing string changed.
- Self-review correctness/security: only the hidden-view branch changes; existing QR refresh timers, signed invite flow and handlers remain intact.
- Field: visual check by Claude and actual ETAP 23 QR reopen remain [~] under the existing Monday pairing test.
- Filled gaps: none.

### 2026-10-31 — User decision: releases install at once, even during a lesson
- Answer to the ADR 0012 / D53 conflict: "Ders sırasında da olsa hemen kurulsun." ADR 0012 stands; D58 removes the release deferral of D53. The in-use state stays for dependency and Pardus system updates (D56, ADR 0013 / D57).
### 2026-10-31 — Claude: ADR 0013 and D57 — automatic Pardus system updates
- User decision: Pardus updates install silently and fully automatically; timing "whenever the board is idle" (not under phone control). ADR 0013 written, AGENTS.md §6.12 exception extended, D57 queued after D49 (needs its dpkg allowlist, D55's eight checks and D56's in-use state).
- Found while writing it: ADR 0012 (2026-10-30) says app releases install at once with no busy check, but D53/D56 (Claude, 2026-10-31) defer them while a phone holds control. Asked the user (answer: install at once → D58).
### 2026-10-31 — D56: defer dependency upgrades and restore in-use status after restart
- Tests: red/green upgrade skip during deferred-in-use and retained up-to-date upgrade; 10 snapshot JSON cases, board/update Go race (-count=1), Linux vet and full gate `Hepsi geçti.`
- Self-review cosmetics: no layout, visual or animation changes.
- Self-review usability: no dependency upgrade while a phone controls an active deferred release; daemon startup restores the saved controller state before status writes.
- Self-review Turkish: no UI copy or theme strings changed.
- Self-review correctness/security: only JSON object controllers mark in-use; null/missing/invalid data are ignored, original 12-hour cap and signed flow remain unchanged.
- Field: real classroom ETAP 23 active phone lease across a daemon restart and dependency-upgrade guard remain [~] for Monday.
- Filled gaps: none.

### 2026-10-31 — D54: reliable delivery, remote repeat and readable self-test results
- Tests: red/green 13th-attempt delivery, cancellation, signed vs unsigned poll, higher/equal tokens, in-flight request serialization, file mtime, JSON journal; 10 concurrency race repetitions, board/server Go race (-count=1), Linux vet and full gate `Hepsi geçti.`
- Self-review cosmetics: no board or phone layout, motion or graphics changed.
- Self-review usability: report delivery continues through a network outage; remote repeat uses the existing signed poll; logs expose only short board id, version and failed check names.
- Self-review Turkish: prescribed VPS self-test heading and two commands added; no product UI strings changed.
- Self-review correctness/security: signed response verified before callback, one serialized test runner, handled tokens stored atomically at 0600, version marker written only after report delivery.
- Field: real classroom ETAP 23 report, request and server journal verification remains [~] under the existing Monday field test.
- Filled gaps: none.

### 2026-10-31 — Audit 2026-10-31-16 (Claude): D46, D51, D52, D53 accepted; P-18 decided; D56
- Reviewed the four commits against their cards: signature-first skew check with a signed `clock_skew` answer only for valid signatures, opt-in `clock=1`, in-memory offset, stage uses one clock; seven self-test checks; `field` journal lines without device data; release deferral with stale-status fallback and 12-hour cap. All match. Re-ran in the container: `go test -race ./internal/...` all green, sahne 34 tests green; audit pre-report: one ORTA (Go-only `PollResponse` change) — expected, HTTP board messages have no TS twin.
- P-18: Claude's own planning commits carried `Card: D54`; tag `audit/2026-10-31-16` clears the way, no history rewrite; AGENTS.md §8 now forbids open card ids in Claude's commits.
- D56 from the agent's D53 finding (dependency upgrades during a lesson) plus a gap found here (in-use lost on daemon restart). Order: D54, D56, then D39, D41, D43, D47, D42 before Monday.
### 2026-10-31 — D53: postpone release installation during phone control
- Tests: red/green immediate status changes, controller name/null, lease.end and release, active/stale status, 12-hour cap and state clearing; board/update Go race (-count=1), Linux vet, full gate `Hepsi geçti.`
- Self-review cosmetics: no visual, layout or animation changes.
- Self-review usability: in-use status writes immediately; the updater postpones release installation without user interaction; existing 30 s status ticker and update units stay unchanged.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: bounded 120 s status age, persisted RFC3339 deferral, 12-hour cap; no server, signing, content or scene changes.
- Field: real ETAP 23 lesson update verification pending in the existing Monday user queue [~]; separate daily dependency upgrades remain a finding for Claude.
- Filled gaps: none.

### 2026-10-31 — D52: server field performance metrics
- Tests: red/green JSON slog cases for one ACK, 35/45 s board gap and 20 s phone reconnect; server Go race (-count=1), Linux vet and full gate `Hepsi geçti.`
- Support outside card files: `controller_test.go` waits for the replaced socket to detach before advancing its fake clock; the initial race run found concurrent access from the new `hub.detach` timestamp.
- Self-review cosmetics/usability: no UI changes; field timing records need no teacher measurements or new inputs.
- Self-review Turkish: no user-facing text changed.
- Self-review correctness/security: log only board id prefix, intent type, durations and ACK result; no device IDs, names, IPs, arguments, response or database changes.
- Field: real classroom timing sample awaits the existing Monday user-queue entry [~].
- Filled gaps: none.

### 2026-10-31 — D51: automatic clock and vault self-test checks
- Tests: red/green seven-check ordering, clock known/unknown, vault 0755/0700/private symlink, report allowlist; board/server Go race (-count=1), Linux vet, full gate `Hepsi geçti.`
- Self-review cosmetics: no visible UI or styling changed.
- Self-review usability: the existing automatic report now includes clock skew and vault readability without teacher input.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: signed clock offset read under mutex; resolved vault path and 0005 mode bits; report maximum stays eight.
- Field: Windows cannot represent Unix 0700 directory search bits; verify permissions and readability on the real Linux ETAP 23 board [~].
- Filled gaps: none.

### 2026-10-31 — D46: signed board clock correction
- Tests: red/green signing, 401, poll, IPC and Stage cases; Go race (-count=1) in three packages, Linux vet, 12 Stage IPC tests and full gate `Hepsi geçti.`
- Supporting tests: updated two poll query expectations in `transport_test.go` and skipped the new clock notification in the `e2e/daemon_link_test.go` intent reader.
- Self-review cosmetics: no style changes; scene timer and QR labels use the corrected clock. [~] Real ETAP visual check pending.
- Self-review usability: board learns server time without endpoint switching; Monday physical board clock check pending.
- Self-review Turkish: no user-facing strings changed.
- Self-review correctness/security: signature-first 401, strict signed time, unchanged skew/replay and in-memory-only offset.
- Filled gaps: none.

### 2026-10-31 — Claude: live server read access checked (user approved SSH)
- Read-only over SSH: server `0.082` healthy and updating itself; release webhook arrives (`update hook … v0.082`); `TP_UPDATE_HOOK_SECRET` set, `TP_GITHUB_STATUS_TOKEN` not set (no `tahta/<name>` commit status yet — optional, Claude reads reports directly). `sqlite3` present: `boards` 0, `board_reports` 0, devices 0 — the production database is clean before Monday. Journal readable, so D52/D54 `field` lines can be collected after the test.
### 2026-10-31 — Audit 2026-10-31-15 (Claude): remote test cycle, D54–D55
- End-to-end check in the container with the real server and daemon binaries (open enrollment, poll hold 5 s, fake shell sending `hello`): the board enrolled, the self-test ran and the report was stored in `board_reports` (version, server, shell, Office passed; media failed only because the container has no GStreamer). Delivery works.
- Gaps for testing from home: delivery gives up after 10 attempts; no way to repeat a test without a release; the report is only in the database → D54 (Monday-critical). The stage itself never opens content in the self-test → D55 (after D42).
### 2026-10-31 — Audit 2026-10-31-14 (Claude): Monday field test coverage, D51–D52
- Checked what Monday's real-board test needs against the cards and the self-test. Missing: the clock difference and vault readability in the automatic report (D51), and any measurement for Kapı 1 ack time/breaks/time to control (D52, server journal, nothing asked of the teacher). D53: every code commit is a release and installs within 2 minutes, restarting the stage mid-lesson — updates now wait while a phone holds control (reverted for app releases by D58, user decision).
- Queue reordered for Monday: D46, D51, D52, D53, D39 (stale QR on reopen would fail a scan), D41, D43, D47, D42 first; content/update fixes after. One "Monday field test" entry in the user queue lists the whole run.
### 2026-10-31 — Audit 2026-10-31-13 (Claude, core-first pass): D46–D50
- Read from the core outward: protocol (Go/TS parsers), reducer, engine, ledger, patches; reqsign, board auth, replay cache, lease, queue, poll, controller hub, pairing, invite, forget; daemon, IPC, long-poll, link, endpoints, session policy; Rust IPC/vault; the updater; the phone link.
- D46 (high): no clock correction on the board — >180 s skew locks it out (and flips endpoints), a lagging clock is refused after each server restart, and board/phone timers disagree. D47: the approval card never expires and blocks every scene. D49: a failed install has no rollback.
- D48: a "failed" phone intent is resent after reconnect. D50: online window vs. `TP_POLL_HOLD`.
- Checked and sound: parser parity Go/TS, reducer guards (system/board-only), ledger, patch/rev recovery on the phone, server forbids `system.*`/`approval.decide` from phones, queue staleness, lease replace/timeout, IPC peer policy, vault path checks, updater signature/downgrade/rollout.
- Order: D42, D44, D46, D47, D49, then D38–D45, D48, D50, then 2.5.
### 2026-10-31 — Audit 2026-10-31-12 (Claude, deeper pass): five more bugs, D41–D45
- Went through the server spool, board download/conversion, auth/replay, stage flows and pairing again, plus `go test -race ./internal/...` (all green).
- D42 (high): deterministic Ed25519 + replay cache → a retried material download in the same second gets 401 and fails permanently; same for repeated bodiless calls (invite). D44 (high): a timed-out `soffice` leaves `soffice.bin` running and blocks every later conversion.
- D41: the manual QR view returns after approval. D43: reloading "Hazırsın" forgets an approved phone. D45: orphan `.part` files in the spool after a crash.
- Order: D42, D44 first (field-breaking), then D38–D41, D43, D45, then 2.5.
### 2026-10-31 — Audit 2026-10-31-11 (Claude, deep): D37, 2.3, 2.4 + UI/UX pass; D38–D40
- D37 matches its card. 2.3: signed ranged download with resume, size/SHA-256 checks, 0600 parts, atomic rename, LibreOffice with a 120 s limit as the system user, 7-day/2 GiB vault sweep — matches; the switch from `DynamicUser` to a static `tahtapilot` user relies on systemd moving `/var/lib/private/tahtapilot` back (field check with 1.13). 2.4: vault lookup rejects bad ids and symlinks; CSP scope limited to the vault — matches.
- Bugs found → cards: D38 (intents after `content.open` overtake it / get `invalid_state`), D39 (QR view can show an expired code on reopen; Claude's 1.7c state), D40 (autoplay refusal shown as a broken file).
- UI/UX: phone pairing, live/tools, board QR, Yoklama, timer/attention and menu were checked in the browser while building 1.7c–1.12v at 320/390 px and 1600×900/1920×1080 — no overflow, Turkish copy correct. Design notes for 2.4v recorded on the 2.4 card (no `tp-spin` on the board; timer note over content).
### 2026-10-31 — 1.12v (Claude): stage look in the notebook design
- `ScenePresenter`: attention and idle-timer scenes on `Whiteboard` (scene unit `100cqh / 900`); attention = highlighted message + red `MarkerLine`; timer = title, marker digits re-written per digit (`tp-rewrite`), `Ruler` (5 parts, elapsed fraction), `Bell` ringing once at zero, `--warn` red in the last 10 s; over attention/content a corner note (`tp-sheet`). Idle phone preview shows the school mark and name. The ring is gone (DESIGN.md §7.7).
- Handle: three grooves instead of the `tutamac` icon on aluminium; menu rows white with ink border and offset shadow; confirm card on white; `.s-btn` sticker buttons (yellow primary).
- Tests updated to the new look (scenes 20, sahne 33): highlighter + underline, ruler at 50%, warn class, bell, corner note, nothing on an idle board.
- Visual check (Chromium): timer running/last 7 s/done, attention with and without timer, menu and forget confirmation, phone preview.
- Filled gaps: new string `timer.elapsed(minutes)` as the ruler's accessible label; the phone preview loses its own frame (the white board brings one).
### 2026-10-31 — 1.11v (Claude): phone app in the notebook design
- `App.tsx` markup only: `Paper` root, `ConnectionChip` (board name, state text, green/amber/grey dot, `tp-spin` while connecting), `SchoolMark` 42 px, tab icons (`tahta`, `sayac`, `canta`), `ActionIcon` swaps the icon for a red `MarkerLine` tick while an ack is confirmed (same 900 ms timer as before), buttons use `tp-btn`/`tp-btn--quiet`, credit 140 px.
- `app.css` app section rewritten from DESIGN.md §7.1/§7.3; logic, timers and tests untouched.
- Visual check (Chromium, demo link): live idle, tools, tick feedback, running timer, attention at 390×844 and 320×640; no horizontal overflow.
- Filled gaps: the attention tool tile is yellow (main action); preview framed as a small white board (`--tp-frame` border).
### 2026-10-31 — 2.4: Stage content and vault lookup
- Added restricted Rust vault lookup with valid material IDs, fixed extension precedence and three passing tests; Tauri asset protocol exposes only the configured vault directory.
- Implemented PDF/image/video/audio content and touch controls, PDF page counts, zoom pan and five-second incoming notices; phone preview shows only media icons and status.
- Red/green: four pure scene model tests; Rust vault tests (3), stage tests (33), TypeScript, production stage bundle, Cargo check and full gate passed (`Hepsi geçti.`).
- Supporting changes beyond card file list: `apps/sahne/src/dev/bundle.test.ts` now requires PDF resources in production; Cargo.lock gained `http-range` for the prescribed `protocol-asset` Tauri feature.
- Self-review cosmetics: plain existing token styles only; Claude-owned `2.4v` appearance and physical ETAP verification remain `[~]`.
- Self-review usability/security: no external file paths or video control bar, missing material returns `invalid_state`, and local asset scope stays in the vault.
- GitHub reminder repeated under "Claude için bulgular": Dependabot #1 medium `glib`, advisory GHSA-wrw7-89jp-8q8g; P-9 still awaits a Claude decision.

### 2026-10-30 — 2.3: Board download, vault and conversion
- Implemented signed, bounded material downloads with six retries, endpoint fallback, Range continuation and HTTP 200 restart; size/SHA-256 mismatches remove the file and report checksum failure.
- One worker with eight waiting tasks handles signed material notices; local status intents are retried offline and their acknowledgments never travel to the server.
- Final files use a 0755 vault and 0644 permissions; a seven-day/2-GiB sweep removes old files first; Office uses the existing serialized, 120-second LibreOffice conversion.
- Red/green material tests, 11 targeted material regressions plus a local-ack test, existing Office tests, board Go race, Linux vet and full gate passed (`Hepsi geçti.`).
- Self-review cosmetics: no visual elements changed; actual ETAP display checks remain open.
- Self-review usability: downloads, resumes, cached reopening, conversion status and failure reports follow the required sequence.
- Self-review Turkish/security: no UI strings changed; file names stay out of state/logs, board signatures and hashes remain enforced, and the outdated security-doc allowlist is recorded for review.

### 2026-10-30 — D37: File-specific PDF page counts
- Schema, intent type and reducer now require a 22-character materialId; stale page counts are rejected without changing the open file. Board-only policy and count clamping remain intact.
- Red/green: four failing assertions before implementation; 14 core tests passed afterward (two new regression tests). JSON Schema, Go and TypeScript fixtures, type checks and full gate passed (`Hepsi geçti.`).
- Self-review cosmetics: no appearance, motion or display state changes.
- Self-review usability: late counts cannot modify another document; active-document page clamping still works.
- Self-review Turkish: no product strings changed; the protocol row follows D37 verbatim.
- Self-review correctness/security: invalid or missing material IDs are `bad_args`, stale valid IDs are `invalid_state`; origin and count limits are unchanged.

### 2026-10-30 — Audit 2026-10-30-10 (Claude): 1.19, 1.11, 1.12, 2.1, 2.2 accepted; D37
- 1.19 (signed self-test reports, GitHub statuses), 2.1 (content contract) and 2.2 (upload spool: 90 MiB file, 300 MiB per board, 1 GiB total, 5-minute single-use tickets, one upload per device) match their cards; CI green on every commit.
- 1.11 and 1.12 respected the split: only layout CSS with existing tokens, no new colours, fonts or motion; their look is `[C] 1.11v` / `1.12v`.
- Finding resolved: `content.pages` gets `materialId` (D37, before 2.3); 2.4's dispatch line amended.
- Dependabot glib alert (P-9) stays under findings; not part of this audit.
### 2026-10-30 — 2.2: Server upload tickets and temporary material spool
- Implemented 5-minute single-use upload tickets, active phone lease checks, SHA-256, 23 allowed file signatures and quotas of 90 MiB/file, 300 MiB/board and 1 GiB total; 8-hour retention, five-minute sweep and restart indexing.
- Streaming PUT returns 201 on success, cleans temporary files on failure and handles 400/410/415/422/429/507; dedup adds a fresh `system.incoming` notification without reuploading.
- Signed board GET enforces board ownership, returns 404 for other boards and supports HTTP byte ranges; file names, paths and contents are never included in board state.
- Red/green integration tests, updated `go test -race -count=1 ./internal/server/`, Linux Go vet and full gate passed (`Hepsi geçti.`). Linux cross-vet first hit Windows GCC `fatal error: sys/mman.h: No such file or directory`; `CGO_ENABLED=0` enabled the intended Go Linux check without changing code or checks.
- Self-review cosmetics: server-only change; no visual design or UI changes.
- Self-review usability: tickets, duplicate sends, failures and ranged download follow the specified response contract.
- Self-review Turkish: no new product strings; the new PROTOCOL section documents the HTTP contracts in Turkish.
- Self-review correctness/security: replay protection stays intact, files are scoped to their signed board, quotas and expiration are enforced; no uploader file names are stored or logged.

### 2026-10-30 — 2.1: Content state and intent contract
- Added a strict content scene, incoming file status and ten intent schemas, with four new valid cross-language fixtures; existing snapshot fixture gained incoming=null.
- Reducer implements content open/page/zoom/play/pause/close/pages/link and system.material; daemon-only system.incoming is forbidden at every shell origin.
- Stage and phone snapshot validators now accept content/incoming; necessary supporting changes: CloudLink, existing typed test states and the legacy snapshot fixture.
- Red/green: 12 reducer tests, 2 stage IPC tests and 1 phone snapshot test; contract schema, Go fixture package, TypeScript and full gate (`Hepsi geçti.`) passed.
- Self-review cosmetics: contract-only change, no design or UI strings.
- Self-review usability: progress/failure is visible via BoardState; ready opens the content scene without a separate phone intent, and the timer overlay remains.
- Self-review Turkish: no new product copy; protocol documentation reflects the exact types and limits.
- Self-review correctness/security: IDs and media/zoom values validated, invalid origins denied, no file names/paths in state; same-materialId ambiguity recorded under findings.

### 2026-10-30 — 1.12: Stage handle and scene controls
- Added 48×160 icon handle, one-shot hint and lease dot; 320×500 seven-action menu with 5 s idle close, QR access, disconnect confirmation and forget confirmation.
- Routed `forget-devices` directly through the existing Rust IPC listener and `forget-error` through the stage to the handle for 5 s.
- Attention uses existing entry classes; stage/preview timers share a progress ring and readable digits; no theme/design changes.
- Four red/green tests, Stage production build and full gate (`Hepsi geçti.`) passed.
- Self-review cosmetics: existing assets, typography and tokens only; visual check [~] awaiting Claude.
- Self-review usability: 64 px menu targets, confirmation/cancel paths and 5 s feedback; actual ETAP 23/4 m check [~].
- Self-review Turkish/correctness: card text copied exactly into strings; Tauri v2 event semantics and single stage state owner preserved.

### 2026-10-30 — 1.11: Phone Live and Tools functional interface
- Four feedback acceptance tests and ready-board-name assertion were red then green; 34 phone tests, production build and full gate (`Hepsi geçti.`) passed.
- Live uses the existing scene mirror, five connection indicators, a 5 s offline delay, timer ring and 900 ms ACK/4 s error feedback; Tools offers 1, 3, 5 and 10 minutes.
- Supporting wiring: `BoardLink.ts`, `CloudLink.ts` and `cloudLink.test.ts` expose the existing server-ready boardName to the header; `main.tsx` already used the specified CloudLink.
- Filled gaps: ring width is twice `--tp-touch-phone`; flex minimums, existing spacing and equal tab tracks prevent layout overflow by construction (visual verification pending).
- Self-review cosmetics: plain markup and existing tokens/assets only, no theme redesign; 320/390 visual check [~] pending Claude.
- Self-review usability: action responses, offline timing and screen states implemented; real phone appearance pending.
- Self-review Turkish: literal card copy preserved; unknown server and transport text never rendered.
- Self-review correctness/security: 34 tests, production TypeScript/Vite, effect cleanup, non-optimistic board state and full gate passed.

### 2026-10-30 — 1.19: Board self-test and GitHub commit statuses
- Five fixed checks run once per version, independently of enrollment; reports use the existing signed board channel and verified 204 responses.
- The server strictly validates and stores at most 50 reports per board; an optional server-side GitHub status publisher never logs its token.
- Red/green acceptance, board/server Go race, Linux vet and full gate (`Hepsi geçti.`) passed; real ETAP field status remains [~].
- Supporting changes: the IPC hello and signed poll callbacks, plus schema migration test expectations, were required for the card.
- Self-review cosmetics: no visible screen changes or new UI states.
- Self-review usability: automatic on-version startup flow; physical board validation remains pending.
- Self-review Turkish: prescribed status descriptions preserved; no UI strings changed.
- Self-review correctness/security: signature checks, request bounds, retention, subprocess timeouts and token secrecy checked.

### 2026-10-30 — Claude: design split refined (user decision)
- The user narrowed Claude's coding to theme and design only; logic stays with the agent (AGENTS.md point 8 rewritten).
- 1.11 and 1.12 are agent cards again (logic + plain markup, skipping their Design lines); Claude restyles them in `[C] 1.11v` / `1.12v`. Same split for 2.4/2.5 (`2.4v`, `2.5v`). Next agent card: 1.19.
### 2026-10-30 — 1.8f (Claude): pairing screens in the notebook design
- `Pairing.tsx` rebuilt with Paper, NameLabel, MarkerLine, Highlight, Stamp, StarSticker; routing, API, polling and storage of 1.8d unchanged; failures now land on screen E (`errorView`/`errorKind` in `pairingView.ts`, four tests) instead of a line on screen A.
- Strings per the card (tuples for highlighted headings; `connect` "Tahtaya bağlan", `doneTitle` "Hazırsın", `start` "Derse başla"; `waitTitle` removed).
- Shared fixes in `school.css`/`MarkerLine`: label key column 64 px with baseline alignment and word breaking (a 40-character name at 320 px broke mid-word); `preserveAspectRatio` + non-scaling stroke for circles around text.
- Visual check (Chromium, mocked pairing API): A, B (empty, 40 characters), C, D, E (gone, network) at 390×844 and 320×760, reduced motion; no horizontal overflow.
- Filled gaps: chip shows `strings.app.name` (no board name during pairing); circled action uses `clamp(19px, 6.6vw, 26px)` so it fits 320 px; sticker 60 px at the label's top right.
### 2026-10-30 — 1.8e (Claude): "Yoklama" approval card
- `ApprovalCard.tsx` on `Whiteboard`: heading "Yoklama" with a red marker underline, index card (`tp-sheet`, `tp-magnet-in`, green magnet), kicker, name (80u, ellipsis), hint, accept/reject buttons (132u, ≥ `--tp-touch`).
- `StageWindow`: approval comes first (before QR and scenes); the window shows and takes touch while it is set; a touch dispatches `approval.decide` (the existing decision frame path).
- Strings: new `approval.heading`, `approval.kicker`, `approval.hint`, `approval.accept`, `approval.reject`.
- Visual check (Chromium): 1920×1080 and 1600×900 with a 50-character name (ellipsis works).
- Filled gaps: the index card keeps only its red header rule at 100u (blue ruling crossed the 80u name); `tp-check-draw` is not used because the card disappears on the same touch.
### 2026-10-30 — 1.7c (Claude): QR view on the board
- `qrModel.ts`: `qrVisible`, `nextRefreshLabel`, `qrMatrix` (uqr 0.1.2, ECC M, border 2); seven acceptance tests incl. one rect per dark module.
- `QrCard.tsx` on `Whiteboard`: kicker, highlighted title, hint or red error, "Yeni kod" countdown, blue marker arrow, QR on a magnet sheet, doodles, school mark + name, credit, 72u close in manual mode.
- `StageWindow`: `paired` from welcome, `tp://pairing-qr` (new `EVT_PAIRING_QR`, sent by 1.12) opens 3 minutes; invite request at once and every 55 s, 10 s without answer → error; the window shows and takes touch while visible.
- Visual check (Chromium, Sınıf Defteri fonts): 1920×1080 manual and 1600×900 error; fixed overlaps (credit vs. tray, arrow vs. long error).
- Filled gaps: `pairing.qrClose` "Kapat" as the close button's label; text column 600u, arrow 770u/300u, credit 84u from the bottom.
### 2026-10-30 — 1.21 (Claude): "Sınıf Defteri" design system
- `tokens.css` holds the DESIGN §2 palette, compatibility aliases, `--tp-u` and the three font tokens; `applyTheme` only sets `--tp-school-accent`.
- Inter replaced by Atkinson Hyperlegible Next/Mono and Playpen Sans (`@fontsource-variable/*` 5.3.0) in both apps; builds bundle the woff2 files, no `fonts.googleapis.com`.
- Motion: eleven DESIGN §6 classes; reduced motion shows end states; loop list test now names the two waiting loops.
- Primitives: Paper, NameLabel, MarkerLine, Highlight, Stamp, StarSticker, Doodle, Bell, Magnet, Ruler, Whiteboard (+ `school.css`); `react-dom` dev dependency for the render tests.
- Tests: theme 17 (contrast + applyTheme), assets 65, scenes 14; tsc; full gate. No screen changed yet (1.7c, 1.8e, 1.8f restyle them).
### 2026-10-30 — Audit 2026-10-30-09 (Claude): D34–D36 accepted; P-17 decided; design work moves to Claude
- D34 (1011 instead of 4401 for server errors, lease kept when the notice queue is full), D35 (board forgets every phone; server, board, IPC frames) and D36 (three release attempts with recovery) match their cards; no findings.
- User decision: Claude builds the design itself. AGENTS.md PERMANENT PROMPT point 8; queue marker `[C]` for 1.21, 1.7c, 1.8e, 1.8f, 1.11, 1.12; the agent continues with 1.19.
- P-17 decided: no WorkContract change; Claude commits 1.21 after the audit tag. 2.4 and 2.5 will be split into agent logic + Claude look before the agent reaches them.
### 2026-10-30 — P-17: 1.21 commit blocked by duplicate planning trailers
- Baseline: clean `440e0ce`; fast gate passed. Red-first design-system tests were made green; 87 focused tests, both production builds and the full gate passed (`Hepsi geçti.`).
- Git WorkContract rejected the required 1.21 commit twice: `A commit for card 1.21 already exists after the newest audit tag.`
- Read-only history confirmed `857f985` and `4282ea8` both end in `Card: 1.21`, though both are planning commits, not the completed implementation.
- All uncommitted 1.21 sources, tests, dependencies, lockfile and records were reverted via `talvora_apply_patch`; the index was reconciled and the working tree verified clean.
- Self-review — cosmetics/usability: no design-system UI was shipped; implementation remains queued for Claude to resolve its identity.
- Self-review — Turkish/security: no product strings were shipped; the commit guard was not bypassed or weakened. See `docs/PROPOSALS.md` P-17.

### 2026-10-30 — D36: retry transient GitHub release API failures
- Baseline: clean `bd677e9`; fast gate `Hepsi geçti.`; red check proved no retry or recovery existed.
- Preserved the release command, version, title, notes and five assets; added three attempts, 20-second pauses and existing-release upload/edit recovery.
- Four mocked command flows passed: immediate success, success on retry, partial release recovery, and final failure after three attempts.
- YAML validated (YamlDotNet), extracted release step passed `bash -n`, and full gate ended `Hepsi geçti.`.
- Self-review — cosmetics: no UI or other workflow steps changed; usability: temporary publish errors can recover without losing the release.
- Self-review — Turkish: no interface strings changed; release title and notes retain their previous text.
- Self-review — correctness/security: only the specified step changed; credentials, version selection and the five asset paths are unchanged; third unrecovered failure exits 1.

### 2026-10-30 — D35: revoke every paired phone from the board
- Baseline: clean `809d05e`; initial fast gate ended `Hepsi geçti.`.
- Red first: server forget route returned 404, board client and IPC methods were missing, and Stage did not recognize the two forget frames.
- Added signed, bodyless board-only revocation; one transaction revokes devices, ends the lease, rejects pending pairings and removes unused invites; active phone closes with 4401 and controller notice clears.
- The board client verifies signed 204; IPC clears `owner.json` and sends `welcome.paired=false`. Stage sends `forget-devices` and strictly validates `forget-error`, with no UI added.
- Acceptance: server and board `go test -race -count=1`, Linux/amd64 `go vet ./...`, Stage Vitest (9 tests) and full gate passed (`Hepsi geçti.`).
- Self-review — cosmetics: no visible layout, animation or new UI; usability: existing shell link reports failures and refreshes ownership on success.
- Self-review — Turkish: no product strings changed; docs follow existing terminology and spelling.
- Self-review — correctness/security: devices stay in the database with `revoked_at`, unsigned/bodyful requests are rejected, original phone credentials cannot reconnect, and signatures remain mandatory.

### 2026-10-30 — D34: transient controller errors preserve phone pairing
- Baseline: clean `857f985`, initial fast gate ended `Hepsi geçti.`.
- Red first: `TestControllerDatabaseErrorIsNotForgotten` returned 4401 instead of 1011; `TestControllerReadyWhenNoticeQueueFull` could not receive `ready`.
- Device lookup now distinguishes `sql.ErrNoRows` from DB failures; lease acquisition keeps the committed lease when the controller notice cannot be queued, logging the prescribed warning.
- Acceptance: both new tests passed after the fix; `go test -race -count=1 ./internal/server/`, Linux/amd64 `go vet ./...` and the full gate passed (`Hepsi geçti.`).
- Self-review — cosmetics: no UI changes; usability: a full board queue no longer rejects a valid phone.
- Self-review — Turkish: no user-facing strings changed; correctness/security: bad signatures and unknown devices still get 4401; 4409/4410 and all other controller paths remain unchanged.

### 2026-10-30 — Claude: "Sınıf Defteri" design chosen; DESIGN.md and visual cards
- The user rejected the generic look and chose the classroom-notebook design (primary school, white boards): `docs/DESIGN.md` is binding and replaces VISUAL.md §1 and older visual values.
- New cards: 1.21 (tokens, three bundled OFL fonts at 5.3.0, motion classes, shared primitives) before 1.7c; 1.8f (pairing screens restyled) after 1.8e.
- Amended with a `Design (2026-10-30)` line: 1.7c, 1.8e, 1.11, 1.12 (also the D35 "Telefonları unut" menu entry and its confirmation), 2.4, 2.5. AGENTS.md font allowlist updated.
- Queue order (Claude's decision): after D34–D36 the pairing chain 1.21 → 1.7c → 1.8e → 1.8f comes before 1.19, because the real-board pairing test (User queue 1.7b) waits for the QR and approval cards. Claude does the visual checks of every design card from screenshots.
### 2026-10-30 — Audit 2026-10-30-08 (Claude, deep): nine commits, whole-repo security pass, visual check, releases live
- Range `audit/2026-10-30-07..3ea0dcb`, 9 commits; remotes equal, tree clean, full `pnpm check` passed in the user session. D31, D32, D33, 1.10b, 1.8d and 1.7b match their cards; supporting changes (`main.tsx` URL, `DemoLink.reconnect`, one `StageWindow` type guard) are minimal and logged. P-15 and P-16 were correct stops.
- Whole-repo security pass (request signing and replay cache, enrollment, invites, pairing, lease, controller WebSocket, poll/events, IPC peer policy, board clients): signatures, replay and size limits hold. Two real gaps: a temporary server error closes the phone with 4401 and makes it forget its pairing → D34; a lost phone can never be removed (nothing sets `revoked_at`) → D35. A one-off GitHub HTTP 500 dropped the D31 release → D36.
- P-15 decided (real board is the field target, automatic through 1.19); P-16 decided (`TestMain` fake, environment unchanged); 1.19 back in the queue.
- Visual: 1.8d A–D + error at 320/390 px pass (Chrome, mocked API). Stage-side visual checks (1.15, D14, D21) still need the Tauri shell.
- Releases: `0.001`–`0.006` published; the VPS server followed each one by itself; `tahtapilot-server-update` redeployed with D31. Noted, no card: phone `sync` frames are queued without a lease check (approved devices only); IPC accepts the first local process of the session user (accepted in SECURITY §5).
### 2026-10-30 — 1.7b: signed QR invites and persistent board ownership
- Baseline: clean `9091ea8` after fast gate ended "Hepsi geçti.". Red-first checks: `TestInvite` lacked the transport method, `TestMarkPairedWelcome` lacked paired/welcome persistence, `TestLinkInviteFrames` lacked delivery/ownership, and stage Vitest lacked the invitation frame parser. All passed after implementation.
- Added a signed, bodyless `POST /v1/board/invite` with a 1024-byte response limit, signature verification, unknown-field rejection, complete JSON decoding, the prescribed 22-character invite check and matching HTTPS URL. Only signed HTTP 200 with a valid body yields `Invite{URL, ExpiresAt}`.
- The daemon handles `invite-request` with one carrier call in a separate goroutine, responds with `invite` or `invite-error` and returns `invite-error` before enrollment. The invitation token/address is not logged or written to disk.
- After an `approved` decision, `link.decide` calls `MarkPaired` once. The IPC server writes exactly `{"paired":true}\n` to `owner.json` atomically with mode 0600, sends a fresh welcome and reports the persisted owner on later connections; `paired` is omitted when StateDir is empty. The stage parser exposes typed invitation/error frames, `inviteRequestFrame` and a nullable welcome paired flag.
- Supporting file outside the card list: `apps/sahne/src/StageWindow.tsx:134` gained only `if (frame.t !== 'intent') return` because widening `Inbound` caused `TS2339: Property 'env' does not exist on type ... invite ...`; rendering of the future QR card remains in 1.7c. Stage fixture URLs were changed to allowed `http://localhost` to satisfy the existing external-resource guard, with no production URL change.
- Acceptance: Go board tests, `go test -race -count=1 ./internal/board/`, Linux/amd64 `go vet ./...`, stage Vitest and TypeScript passed; fast and full gates ended `Hepsi geçti.` after Go formatting. Self-review: no new visuals or Turkish UI copy, no invite logging/persistence, signature and 0600 permissions retained, and existing IPC behavior unchanged.
- [~] Real ETAP 23 first-pairing and restart verification awaits the board QR and approval cards; no physical board was accessible.

### 2026-10-30 — 1.8d: phone QR entry and pairing experience
- Baseline: origin/main at 6e016e6 with a clean working tree; initial fast gate ended "Hepsi geçti.".
- Red first: `entry.test.ts` and `pairingApi.test.ts` could not import the not-yet-created implementations. After implementation, all 14 route/API tests passed, alongside the 12 prior CloudLink tests.
- Added a pure entry-route decision for paired phones and valid 22-character invites; known phones ignore an invite and open App directly. New phones render scan or name screens without creating a WebSocket session before approval.
- Implemented strict pairing response status mapping, the public-key-only redeem POST and the two-second board approval status poll. A successfully approved pairing displays the done screen, and only its Start action sets `tp.paired` and navigates to App. Rejected, expired, used-code and network cases return to scan; the invite is not persisted. A `4401` callback clears the paired flag and shows the exact forgotten-phone notice.
- Used the existing SchoolMark (64 px), Credit (200 px), three specified illustrations, existing icons and animations, exact approved Turkish strings, a name field limited to 40 characters and the lower 40% action area. No additional visuals, packages or installation prompt.
- Doldurulan boşluklar (minor layout only): centered illustration and header with flex, spacing/padding derived from `--tp-radius`, existing `k-btn` and touch-size tokens; the error appears together with the scan instructions after an immediate return to A, without inventing an extra button or timeout. The card supplies no user-facing text for HTTP 400; `bad` returns to scan without a misleading label.
- TypeScript and the production phone build passed; the full gate ended "Hepsi geçti.". The existing Vite large-chunk warning was not changed. Self-review — cosmetics: provided assets and tokens only; usability: no account or manual repeat pairing for known devices; Turkish: all strings copied exactly; security: the invite is not stored and the private key remains in the 1.10b IndexedDB store.
- [~] Visual review of A–D and one error screen at 320 and 390 px, as well as live phone/board approval, is pending Claude or the user; the agent did not access an actual phone or ETAP board.

### 2026-10-30 — 1.10b: persistent device key and seamless phone connection
- Baseline: 8174853 after P-16, clean working tree. The unchanged fast gate ended "Hepsi geçti." before starting 1.19; all 1.19 source changes were avoided when P-16 was raised.
- Added IndexedDB `tahtapilot/keys/device` storage for a P-256, non-extractable private key, public-key base64url encoding, signed nonce response and one best-effort storage persistence request on key generation.
- Implemented CloudLink challenge/auth, online/waiting/offline/standby statuses, 25-second ping, clock offset, signed-out stop, immediate visibility/online/pageshow/focus wake, 1/2/4/8/10-second jittered reconnect, 10-second no-ack rejection with pending intent retention, 30-second resend age limit, and state revision/snapshot/patch recovery. Strict last state is saved to localStorage; the private key never is.
- Supporting changes: `apps/kumanda/src/main.tsx` passes the WebSocket URL required by the card; `apps/kumanda/src/link/DemoLink.ts` implements the new required no-op `reconnect()` interface method. The existing `apps/kumanda/package.json` test script already matches the card and was left unchanged.
- Twelve cloudLink acceptance tests failed first on the stub; after implementation all 12 passed. The extra queued-send/heartbeat case was covered; a test-only unhandled promise rejection was corrected without weakening the timeout. TypeScript, phone production build and full gate all passed (`Hepsi geçti.`). The existing Vite 500 kB chunk-size warning remains for the 1.11 phone UI card; it was not changed.
- Self-review — cosmetics: existing appearance and Turkish copy untouched except two exact approved connection strings; usability: transient connection loss does not require manual pairing; Turkish: `noAck` and `replaced` copied exactly; correctness/security: key only in IndexedDB, strict snapshot check, no optimistic reducer, no stale intent resend.
- [~] A real-phone sleep/background and visual connection status check remains pending after pairing screens are complete; no real ETAP board or phone was available to the agent.

### 2026-10-30 — D33: queued CI releases and systemd file modes
- Baseline: origin/main at aad1fd2, clean tree, fast gate ended "Hepsi geçti.".
- Before changes, three checks failed: workflow-level `queue: max` absent, post-unpack chmod absent, smoke unit-mode assertion absent. After the literal card changes, all three passed.
- Verified `.github/workflows/ci.yml` with the patch tool's YAML validator; `bash -n` for both Debian scripts passed. Only the top-level concurrency block, post-unpack chmod and unit test loop were changed.
- Built the default `0.0.0-dev` package in the prescribed Node 26/Debian 12 Docker container: `Built /out/tahtapilot_0.0.0-dev_amd64.deb`, `EXIT:0`. Installed and reinstalled it in a fresh `pardus/yirmiuc:23.5` container: `SMOKE OK`, `EXIT:0`; `systemd-analyze verify` reported **0 executable warnings** and **0 unit permission warnings**.
- Full `node scripts/check.mjs` ended "Hepsi geçti.". The container is Pardus 23.5, **not** a native ETAP 23 installation or an actual classroom board; real ETAP verification remains [~].
- Self-review — cosmetics: no UI was changed; usability: all pending release jobs can queue; Turkish: no product strings changed; correctness/security: only systemd file permissions, deployment queue and explicit smoke assertions changed.

### 2026-10-30 — D32: independent mirror downloads and school-wide IP capacity
- Starting tree at 471efc3 was clean; the fast gate ended "Hepsi geçti.".
- Red first: `TestMirrorRateLimit` rejected request 31, `TestMirrorManifestNotBlockedByPackageDownload` waited over 1 second, and `TestMirrorDownloadSurvivesClientCancel` found no cached package.
- Implemented the specified separate package mutex and context.WithoutCancel for upstream package requests. The existing HTTP client timeout, 30-second manifest cache, byte preservation, filename restrictions and three-package cache remain unchanged.
- Set the mirror-specific per-IP limit to 600 per minute; probe blob and webhook limits remain 30. Updated only PROTOCOL §7.1b's limit sentence.
- All three acceptance tests passed, five repeat runs under the race detector passed and the full `go test -race -count=1 ./internal/server/` passed. Linux vet passed; the full gate ended "Hepsi geçti.".
- Self-review — cosmetics: no visible UI changed; usability: package downloads do not delay metadata for other boards; Turkish: no product strings changed; correctness/security: only the prescribed limiter and upstream cancellation behavior changed, with existing cache checks intact.
- Field [~]: live server deployment and verification remain for the user or Claude.

### 2026-10-30 — D31: failed server release is not retried
- Baseline: origin/main at bfc3f06; clean tree and fast gate ended "Hepsi geçti.".
- Added `StatePath` defaulting to `<RootDir>/state.json`; missing state is accepted, invalid or unreadable state fails the round. Failed versions are written atomically with mode 0600 before rollback and are never cleared automatically.
- An equal signed manifest version is skipped before assets download or service restart; a newer signed version is installed normally. State write failures are joined to the health error.
- Red first: `TestServerUpdateRollsBack` and `TestServerUpdateSkipsFailedVersion` failed because `state.json` did not exist. Green: both passed, plus `TestServerUpdateRejectsInvalidState`; race tests and Linux vet passed.
- Full gate ended "Hepsi geçti.". The VPS updater binary is not redeployed here; user queue `D31 VPS` remains open.
- Self-review — cosmetics: no UI change; usability: failed updates no longer interrupt classrooms repeatedly; Turkish: no product text changed; correctness/security: file contents and permissions follow the card, invalid state never triggers an install.

### 2026-10-30 — Claude: sunucu kurulumu ve sürüm sırları (kullanıcı izniyle)
- `TP_RELEASE_SIGNING_KEY` Actions sırrı tanımlandı; tohumdan türetilen açık anahtar `packaging/debian/release-key.pub` ile aynı.
- VPS: D15 ayarları yazıldı; güncel kod `0.000` olarak 1.20 düzeniyle kuruldu (yedekli, sağlık kontrolü ve kendiliğinden geri dönüşle). Webhook ping `204`, ayna yanıt veriyor (sürüm yokken 502), güncelleyici turu `HTTP 404` (sürüm yok).
- Açık: `TP_RELEASES_TOKEN` yok; o gelmeden CI sürüm yayımlamaz, sayfa güncellenmez. D31 sonrası VPS güncelleyicisi elle yenilenecek.
### 2026-10-30 — Audit 2026-10-30-07 (Claude): six cards checked; P-14 decided; D31–D33
- Range `audit/2026-10-30-06..aea5955`, 6 commits. Remotes equal, tree clean, `audit.mjs` (12 "secret" hits are signing-key/token names in CI and tests, false positives), full `pnpm check` passed in the user session.
- Rules: D30, 1.13, 1.18, 1.18b and 1.20 stay inside their cards; 1.13's `cmd/tahtapilotd/main.go` and 1.20's `.path` unit, manifest `web` field and hook wake file are supporting changes the cards themselves require. 1.19 was a correct stop (P-14), and taking 1.20 next was allowed. One commit per card, `Kanıt` lines within rule 11.
- Bugs: the server updater reinstalls a release that just failed its health check every two minutes → D31. The mirror holds one lock for the whole package download and limits a school behind one address to 30 requests/min → D32. Workflow-level concurrency cancels pending pushes; units packaged 0755 → D33 (both were agent findings, now cards).
- P-14 decided (option 1, `0003_reports.sql`). Kumanda's 541 kB chunk warning: no action until the phone interface card (1.11); finding removed.
- Not yet verifiable: the release pipeline, the public page and the VPS updater only run after the GitHub secrets exist (User queue `1.18 GitHub`). Release page unchanged: still no release.
### 2026-10-30 — 1.20: signed server and phone releases
- Added the Linux server updater: signed server/web assets, guarded extraction, atomic symlink, health check, rollback and three-version retention.
- The release pipeline now builds server and phone assets; systemd timer/path, authenticated hook wake and one-time VPS instructions are ready.
- Supporting files: internal/update/manifest.go, internal/server/updatehook.go, infra/vps/tahtapilot-server-update.path and cmd/tp-release/main_test.go, necessary for signed asset fields, wake-up and verification.
- Four acceptance tests failed before implementation and then passed; Go race, 10 repeated rollback race tests, Linux vet/build, phone production build and 12 Bash blocks passed.
- Full gate ended "Hepsi geçti."; VPS setup and real release remain [~] for user/Claude.
- Self-review — cosmetics: existing UI unchanged; usability: automatic delivery and rollback; Turkish: no UI text altered; correctness/security: signature, hashes, TAR paths and health timeout enforced.

### 2026-10-30 — 1.19 blocked: P-14 migration sequence collision
- Synced origin/main at 968aa8b; clean starting tree and fast gate ended "Hepsi geçti.".
- The card requires 0002_reports.sql, but 0002_queue_seq.sql already exists and the migration engine demands unique consecutive 0001, 0002, 0003 names.
- Raised P-14 with the exact conflicting files and migration code; no card-specific source, schema or tests changed.
- Self-review — cosmetics: no UI changes; usability: blocked before affecting deployed boards; Turkish: no UI strings changed; correctness/security: existing migration history preserved.

### 2026-10-30 — 1.18b: automatic public release page
- Added tp-release page: only LATEST/HISTORY markers change; Turkish dates, the 10 newest releases and Unicode-safe 160-character notes; empty sources retain the template.
- Added release-page after the release job: read the latest tag/date, render, copy README/LICENSE/assets and commit only when changed; missing credentials emit a notice.
- Three acceptance tests failed first and then passed; Go race and Bash syntax checks of 11 workflow blocks passed.
- Full gate passed with the final line "Hepsi geçti."; first live GitHub page sync remains [~] for Claude.
- Self-review — cosmetics: other markers and layout unchanged; usability: page updates without manual steps; Turkish: prescribed copy and month names exact; correctness/security: token not printed and unrelated release files retained.

### 2026-10-30 — 1.18: signed continuous releases and server mirror
- Added `tp-release` keygen, ADR 0010 version selection and a signed manifest exactly accepted by the 1.17 verifier. The seed is only written to a private 0600 file; CI reads it only from the environment.
- Added the `release` job after the untouched `gate`: code-push filter, queued signing, latest `vA.BBB`, one-channel release and a safe notice when secrets are absent.
- Added `TP_UPDATE_REPO`, a byte-preserving HTTP mirror with 30-second hook-invalidated manifest cache, three disk packages, Range and 30/min/IP limit.
- Red/green tests: three tp-release cases, four mirror cases and one config test; `go test -race -count=1 ./cmd/tp-release/ ./internal/server/` and Linux vet passed.
- YAML validator and Bash syntax checks passed (9 blocks, 12 valid Actions expressions); full `node scripts/check.mjs` ended `Hepsi geçti.`.
- Field [~]: secret setup, live release and board installation remain for Claude or the user. Workflow-level concurrency caveat recorded in findings.
- Self-review — cosmetics: no UI changes; usability: no manual promotion; Turkish: no new UI strings; correctness/security: signature never printed and mirror bytes remain unchanged.

### 2026-10-30 — 1.13: one Pardus Debian package
- The default `0.0.0-dev` and release `0.023` packages built successfully in the prescribed Node/Debian 12 container; `dpkg-deb` preserved the requested Debian version.
- Both clean `pardus/yirmiuc:23.5` installs with the approved P-13 mirror passed dependency, file, metadata, permission, service, logo and no-prompt reinstall checks (`SMOKE OK` twice).
- `cmd/tahtapilotd/main.go` is the minimum supporting change for the card's `--version` acceptance; script syntax passed and full `node scripts/check.mjs` ended `Hepsi geçti.`.
- Real ETAP field enrollment and handle remain `[~]`; systemd verify permission warnings were recorded as a finding.
- Self-review — cosmetics: original school theme/logo embedded; usability: one installer package; Turkish: no UI strings changed; correctness/security: no private key or local override packaged.

### 2026-10-30 — D30: retry apt downloads and retain a verified package on install failure
- Added `Acquire::Retries=3` after the lock timeout for update, install, rollback and dependency upgrade apt commands.
- Kept the verified package after `install-failed`; the next round reuses it without a second download. Health-check failure still removes the rejected package.
- Four red/green acceptance cases passed, including the new cache-reuse test; Go race, Linux vet and full `node scripts/check.mjs` passed with `Hepsi geçti.`.
- Self-review — cosmetics: no UI change; usability: retries reuse the cached release; Turkish: no user-facing strings changed; correctness/security: no apt sources, in-round retry flow or signature checks changed.

### 2026-10-30 — Audit 2026-10-30-06 (Claude): D28, D29 correct; P-13 decided; D30
- Range `audit/2026-10-30-05..33bb22c`, 3 commits. Remotes equal, tree clean, `audit.mjs` 0 findings, full `pnpm check` passed in the user session.
- Rules: D28 and D29 match their cards literally (files, techniques, acceptance tests); one `- **Kanıt:**` line per card is allowed (AGENTS.md rule 11). P-13 was a correct stop with real evidence; no partial 1.13 change was left behind.
- Bugs: none in D28/D29. `cachePrevious` runs before the new download, so pruning keeps the previous and the new package.
- P-13 reproduced: `depo.pardus.org.tr` redirects to mirrors that miss files (exit 100, 185 × 404); a fresh run against `https://ulakbimdepo2.pardus.org.tr` fetched all 601 packages (exit 0). Decided option 1; 1.13 item 5 amended.
- Same mirror behaviour on boards: a failed install deletes the verified package and the next rounds download it again → D30 (`Acquire::Retries=3`, keep the package). First installs by teachers go through the board's own sources; if Pardus Package Installer reports a download error, trying again is enough.
### 2026-10-30 — 1.13 blocked: P-13 Pardus archive 404
- Synced origin/main at 8c89708; clean baseline fast gate ended with `Hepsi geçti.`
- The default `0.0.0-dev` package built in node:26.11.1-bookworm-slim (EXIT:0); it was not released.
- Clean pardus/yirmiuc:23.5 apt update succeeded with the required ETAP source, but package installation failed (EXIT:100).
- The Pardus mirrors return 404 for LibreOffice, libxmlsec1 and numerous other referenced dependency archives; evidence in P-13.
- Reverted all tracked 1.13 application, packaging, script and README changes; awaiting a Claude-approved repository decision.

### 2026-10-30 — D29: first-upgrade rollback cache
- Added per-tag signed manifest URLs for GitHub sources and verified the installed version before caching its package.
- The existing rollback path and new-version installation continue unchanged; missing or invalid previous releases do not block upgrades.
- Three acceptance tests failed first, then passed with an HTTP fake covering signed archives, HTTP 404 and invalid signatures.
- `go test -race -count=1 ./internal/update/`, Linux `go vet ./...` and the full gate passed (final line: `Hepsi geçti.`).
- Added one architecture sentence and refreshed D29-only Context7 evidence.

### 2026-10-30 — D28: silent apt installs and stale partial pruning
- Added the packaged default board environment before the optional local override in the updater service.
- All three apt install paths now pass exactly the two dpkg conffile options; stdin remains connected to the null device.
- Successful installs remove regular `.deb.part` files; an up-to-date round leaves existing partials alone.
- Acceptance tests failed first on all four cases, then passed. `go test -race -count=1 ./internal/update/` and Linux `go vet ./...` passed.
- Full `node scripts/check.mjs` ended with `Hepsi geçti.`; Context7 evidence refreshed for D28.

### 2026-10-30 — Audit 2026-10-30-05 (Claude): D27, 1.17, 1.17b correct; two updater gaps; P-12 decided
- Range `audit/2026-10-30-04..e4b212e`, 5 commits. Remotes equal, tree clean, `audit.mjs` (29 "secret" hits are the hook-secret config/test names, false positives; the D6 note is a Go-only poll field, no TS/schema counterpart), full `pnpm check` passed in the user session.
- Rules: D27, 1.17 and 1.17b stay inside their cards (files, decisions, acceptance tests; the `tahtapilotd.service` change is the one 1.17b allows). One commit per card, `Card:` lines correct; `c52a72b` is Claude's own card change. Missing: the User queue line for the 1.17 field check — added here.
- Bugs: Claude amended 1.17 three minutes after it was implemented, so the updater lacks `/usr/lib/tahtapilot/board.env` and the confdef/confold options (also needed for rollback and the daily dependency upgrade); stale `.deb.part` files are never pruned → D28. The first automatic upgrade can never roll back because the hand-installed version is not in the cache, and all boards upgrade together → D29.
- Noted, no card: after every board reboot `/run` is empty, so the first poll rewrites `update-now` and starts one extra round with the 3-minute signal window (a few 4 KiB manifest requests). A board between two polls or in 503 back-off sees a release only at the end of its next hold; the 1.17b field check will show whether 10 s holds. Tauri `app.restart()` after dpkg replaced the binary and `PathModified` with an atomic rename are verified in the field checks.
- P-12 decided (option 1, specified); 1.13 amended and back in the queue after D28, D29. Release page unchanged: no release yet, its status list is still accurate.

### 2026-10-30 — 1.13 blocked: P-12 Tauri SemVer versus A.BBB
- Git fetch/pull succeeded; working tree was clean at `29e1b34c10c2c8d1f119c5679e06846ef2565804`. Baseline `node scripts/check.mjs --fast` ended in `Hepsi geçti.`
- ROADMAP 1.13 requires the Tauri Debian bundler to use `TP_VERSION=A.BBB` as its Tauri version, and output a Debian package named `tahtapilot_${TP_VERSION}_amd64.deb`. ADR 0010 and the existing signed updater expect the same literal A.BBB package version.
- Read-only Tauri CLI validation with a build-time JSON config override of `productName=tahtapilot` and `version=0.023` failed at config parsing: `failed to parse config: \`tauri.conf.json > version\` must be a semver string`. Tauri's official `PackageVersion` deserializer uses SemVer, confirmed through Context7. The earlier Windows-only `--bundles deb` probe failed on platform support before config validation; it is not the version evidence.
- P-12 requests Claude to choose a fully specified packaging conversion with the A.BBB contract preserved or to rework the release/version contracts to valid SemVer. No source, build scripts, packaging config, Docker images, or system settings changed. No partial implementation requires reverting.
- The final `node scripts/check.mjs` passed all eight checks and ended in `Hepsi geçti.` The Docker build/smoke acceptance could not be executed to completion with the required release version until Claude decides P-12. Next open card: 1.18; release publication also depends on the unresolved packaging contract.

### 2026-10-30 — 1.17b: authenticated GitHub release wake-up
- Baseline `node scripts/check.mjs --fast` passed. Red-first `go test` initially failed for missing webhook configuration, update signal and board signal writer. The acceptance tests now cover disabled hooks, missing/wrong/uppercase signatures, ping, valid published releases waking a held signed poll in under one second, ignored actions/tags, per-IP rate limit, secret-safe logs and the 1 MiB body bound.
- `TP_UPDATE_HOOK_SECRET` remains optional and requires at least 32 characters when set. The webhook checks the exact raw body with HMAC-SHA256 and `hmac.Equal` before reading event metadata; accepted tags are `vA.BBB` with actions `published`, `released` or `edited` only. A signal uses a monotonic atomic int64 and wakes all current poll waiters without a database write.
- Signed board poll responses carry the new `update` int64. After Ed25519 verification and strict JSON decoding, the daemon writes only changed nonzero decimal values to `/run/tahtapilot/update-now` using `WriteFileAtomic` (0644). Write errors are logged once per value and never interrupt polling. The existing updater's systemd path/timer handles the actual signed release check.
- Supporting systemd change: `packaging/debian/tahtapilotd.service` already specified `RuntimeDirectory=tahtapilot` and lacked `RuntimeDirectoryPreserve=yes`; the latter was added to keep the update signal across daemon restarts. No external deployment or secret was modified.
- The targeted Go acceptance tests passed; `go test -race -count=1 ./internal/server/ ./internal/board/ ./internal/config/` passed; Linux `GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go vet ./...` passed. The final full `node scripts/check.mjs` passed all eight checks with the last line `Hepsi geçti.`
- [~] Live GitHub release to board update within ten seconds awaits server deployment and 1.13 .deb installation, recorded in the User queue. Next card: 1.13.

### 2026-10-30 — Claude: silent updates without any password (user decision)
- User: updates must be fully automatic and silent, never ask for the root/administrator password, and restart the app automatically when needed. The design already does this (root systemd service, postinst restarts the daemon, the shell restarts itself on a new version); one gap fixed before coding: a package file under `/etc` could become a configuration file and stop an unattended upgrade with a question. 1.13 moves package defaults to `/usr/lib/tahtapilot/board.env` and the smoke test proves a silent upgrade; 1.17 adds `--force-confdef/--force-confold` and stdin `/dev/null`.

### 2026-10-30 — 1.17: signed board updates with health checks and rollback
- Red-first Go manifest acceptance failed with undefined Manifest and VerifyManifest. Ed25519 verification of raw JSON now precedes strict parsing; version/codename/tag/commit/package/SHA-256/size/rollout/date rules, stable FNV bucket, and ordered GitHub-plus-mirror URLs pass targeted tests.
- The new root oneshot tool checks a signed manifest on every round, uses one HTTP client and a 30-minute context, retries during the three-minute signal window, resumes .deb downloads using Range, enforces size and SHA-256, and retains at most two successful packages. Failed packages are not retained (red-first rollback-cache test, then green).
- Installation uses fixed dpkg-query, apt-get and systemctl commands, with no shell or prompts; new versions are installed immediately. Failed health or mismatched daemon version causes a cached previous package rollback and records failedVersion for subsequent rounds. A separate red-first test confirmed the 90-second health period must start after apt install returns, not before apt update. Daily dependency updates are limited to the six specified packages.
- Daemon status writes the build version and Unix timestamp atomically at startup and every 30 seconds; IPC welcome includes the daemon version. Stage uses the approved Vite __TP_VERSION__ define and localStorage restart guard, with no restart for development versions or inaccessible storage. A build configuration probe with TP_VERSION=0.023 returned that exact version.
- The three systemd units implement a root oneshot, two-minute polling fallback and update-now path trigger. Architecture/security docs and Context7 evidence were refreshed. No production key, deployment secret, VPS or host setting was changed.
- Targeted Go manifest/updater/board and seven Stage IPC tests passed; Go race tests for internal/update and internal/board passed; Linux go vet ./... passed. The final full node scripts/check.mjs gate passed all eight checks, ending with Hepsi geçti.
- [~] Field: a real signed package upgrade and automatic rollback on an ETAP board require the unified .deb delivered by card 1.13. Rollback is verified in tests with a previous cached .deb; the first on-site upgrade must confirm a previous package is available for rollback.
- Next card: 1.17b.

### 2026-10-30 — D27: repeatable daemon-to-shell intent test
- CI run `41006765373` previously failed when a repeated registered `welcome` arrived before the expected first intent. Re-reading the unmodified test confirms that it expected exactly one welcome before the intent loop.
- Baseline `go test -race -count=20 -run '^TestDaemonForwardsServerIntentsToShell$' ./internal/e2e/`: 20 passing runs, demonstrating intermittent timing; the documented CI failure is the red evidence.
- `internal/e2e/daemon_link_test.go` now skips any valid JSON `welcome` frame in the intent read loop. The existing checks for intent type, origin, decoded ID and decoded intent type are unchanged; no sleep or production code change.
- After the fix, `go test -race -count=20 -run '^TestDaemonForwardsServerIntentsToShell$' ./internal/e2e/`: 20 passing runs (exit 0). `gofmt -l` returned no files.
- Full `node scripts/check.mjs` passed all eight checks; last line `Hepsi geçti.` Next card: 1.17.

### 2026-10-30 — Audit 2026-10-30-04 (Claude): D26 correct, P-11 decided, flaky test
- D26 matches its card (Unicode-aware boundaries, four-case acceptance). P-11 was a correct stop: the stage had no build-time version. Decided (option 1, extended); 1.17 back in the queue with the exact define and a localStorage restart guard that also fixes a restart loop the card would have caused (sessionStorage does not survive `app.restart()`), and dev builds never restart.
- CI run 41006765373 failed in `TestDaemonForwardsServerIntentsToShell` on a repeated `welcome` frame (timing-dependent test, unrelated to D26) → D27 before 1.17.
- Note: P-11 was written in Turkish; proposals are English (Language policy).
- 1.15 visual check stays `[~]`: `SchoolMark` and `Credit` are not placed on any screen yet; Claude checks them on the real screens when 1.8d/1.11 place them.
- Claude's own commits 1421f47 and 26782e8 named a tool in their body text (audit script finding); history is not rewritten, later commits follow §8.

### 2026-10-30 — 1.17 blocked: P-11 build version injection
- Baseline `node scripts/check.mjs --fast` passed with final line `Hepsi geçti.`; Git fetch/pull succeeded and the main branch was clean at `611fd2693eda8aed36fd89a6dab998d855af7f7e`.
- The literal 1.17 shell refresh requires `SHELL_VERSION` from `TP_VERSION` at build time. `apps/sahne/src/ipcLink.ts:21` currently hardcodes `0.0.0`, while `apps/sahne/vite.config.ts` exposes no such variable and is not an allowed file in 1.17.
- Read-only Vite configuration probe with `TP_VERSION=0.023` yielded `{"define":["__ETAP_SPIKE__","__FIELD_TESTS__"],"tpVersion":null,"viteVersion":null}`. Vite documentation confirms unprefixed environment variables are not exposed to browser code without explicit configuration.
- P-11 records two options for Claude to define an approved build-time transfer. No production code, tests, trust checks or service settings were changed. Downstream update cards depend on 1.17.

### 2026-10-30 — D26: Unicode-aware AI-word commit check
- Red-first `node -e` used the previous `AI_WORDS` regular expression with samples `"yapay zekâ ile"`, `"Yapay zeka"`, `"claudette"`, `"ChatGPT'ye"`; stdout: `false true false true` (first sample missed).
- Replaced only the `AI_WORDS` line in `scripts/audit.mjs` with the exact negative-lookaround and Unicode-property expression prescribed by D26; no other audit check changed.
- Green acceptance `node -e` using the D26 expression on the same four samples: `true true false true`; `node --check scripts/audit.mjs` passed.
- Full `node scripts/check.mjs` passed all eight checks with final line `Hepsi geçti.` No visual or interface changes. Next card: 1.17.

### 2026-10-30 — Claude: one channel, webhook created (user decision)
- User decision: every board gets every release at the same time. ADR 0012 item 6: no test channel, no prereleases, no promotion; every gated push becomes the latest release. 1.17, 1.17b, 1.18, 1.18b, 1.19 and 1.20 updated (mirror path `/v1/update/{file}`, release notes from the commit subjects, the server updates with the boards).
- The GitHub Releases webhook of `bingoweb/tahtapilot-releases` was created by Claude at the user's request; its secret stays outside the repository. Writing it into the server environment needs the user's permission for the VPS (User queue `1.17b webhook`).

### 2026-10-30 — Audit 2026-10-30-03 (Claude): D18, D20, D24, D25 correct; instant updates
- D25, D18 and D24 match their cards; CI green on every commit. D24 keeps the names out of every interface (only metadata, codenames and logs).
- D20: the AI-word pattern ends with `\b` without the `u` flag, so "yapay zekâ" is never caught → D26.
- User decision: only the user publishes, outside school hours, and every update must apply at once without a password. ADR 0012: no idle wait, the shell restarts at once, a GitHub webhook wakes the boards through the server (new card 1.17b), the timer stays as a 2-minute fallback. 1.17 rewritten; the health check now requires the daemon to report the new version.
- Bug found in 1.13 before coding: `systemctl enable --now` would keep the old daemon running after an upgrade; `postinst` now restarts it. The `.path` unit was added to the package.

### 2026-10-30 — D18: cache headers for the mobile phone SPA
- Red-first `TestSPACacheHeaders`: all seven requests returned no `Cache-Control` header. Green after the prescribed static-file branch changes.
- `/assets/` files: `public, max-age=31536000, immutable`; other static files: `public, max-age=3600`. `index.html`, SPA fallback, `manifest.webmanifest` and `sw.js`: `no-cache`.
- No route, `/v1/`, `/healthz`, compression or phone UI changes; source/test edits limited to `internal/server/server.go` and `internal/server/server_test.go`.
- `go test -race -count=1 ./internal/server/` passed. First full gate failed only `gofmt` because the new test fixture map entries were not aligned; the prescribed formatting was applied.
- Final `node scripts/check.mjs`: eight checks passed, ending with `Hepsi geçti.`. Next card: 1.17.

### 2026-10-30 — D24: signature and release codenames outside the UI
- Red-first `go test -count=1 ./internal/version/` failed to compile: `undefined: Codename` and `undefined: Signature`. Green after the prescribed implementation; `TestCodename` covers all nine requested versions, and `TestSignature` verifies the exact three names and order.
- Both start-up log lines now include `codename` immediately after `version`. Both HTML files have author metadata after viewport; Cargo and all three package manifests declare the same three authors. No visible UI text changed.
- `git grep -n "Arya" -- packages/theme apps/*/src` returned no matches (exit 1, empty stdout); source searches in theme and both app `src` trees also returned zero matches.
- `cargo check` passed; the lockfiles were not modified. Linux `go vet ./...` passed.
- The first full gate failed only `gofmt` on the newly added test file due to Windows CRLF. Re-created it using the required `*** Newline: lf` add-file directive (AGENTS.md, P-1); `gofmt -l` then printed nothing.
- The final full `node scripts/check.mjs` passed all eight checks; last line `Hepsi geçti.` Next card: D18.

### 2026-10-30 — D20: Turkish commit-style audit
- Red-first in the ignored throwaway clone `var/d20-audit-fixture`: the previous audit accepted `feat(x): y`, missed `Co-Authored-By` in the body and incorrectly flagged two Turkish subjects.
- Green `node scripts/audit.mjs e1a95c7`: `Bulgular: KRİTİK 0 · YÜKSEK 1 · ORTA 1 · BİLGİ 0` (3 commits, 1 changed file).
- Output: `YÜKSEK | §8 commit biçimi | 9862217 mesajda araç/yapay zekâ adı geçiyor` (`Co-Authored-By` body).
- Output: `ORTA | §8 commit biçimi | 81a8bbd İngilizce önek kullanılmış: "feat(x): y"`; correct Turkish commit `3a653dc` was not flagged.
- `scripts/audit.mjs` now parses `%b` body with `%x1e` records and applies the literal D20 rules; existing author e-mail check unchanged. No persistent Git configuration changes.
- `node --check scripts/audit.mjs` and all eight checks in `node scripts/check.mjs` passed; last line `Hepsi geçti.` No UI changes. Next card D24.

### 2026-10-30 — D25: undecodable queue row no longer blocks board
- Red-first `TestPollSkipsUndecodableRow` inserted invalid JSON at sequence 2 between valid intents 1 and 3; poll returned 500 `internal`.
- Applied the D25 literal fix only in `readQueue`: log `undecodable queue envelope skipped` with `seq`, advance cursor and continue without exposing envelope contents.
- Green acceptance test: HTTP 200 signed poll contained both valid intents, cursor 3, and the next poll acknowledged all three rows.
- `go test -race -count=1 ./internal/server/` passed; all eight full-gate checks passed with last line `Hepsi geçti.`
- Source changes limited to `internal/server/poll.go` and `internal/server/poll_test.go`; no UI changes. Next card D20.

### 2026-10-30 — Claude: share menu and pickers (user request)
- 2.6 written in full and queued: Android lists TahtaPilot in every app's Paylaş menu once it is added to the home screen (optional); a minimal service worker receives the file and the 2.5 flow sends it. iPhone cannot list web pages in its share menu; iPhone users use "Dosya gönder", which opens the photo library and Files.
- 2.5 pickers fixed (no `capture`/`multiple` on "Dosya gönder" so both platforms show gallery and files); D18 keeps `manifest.webmanifest` and `sw.js` uncached; Kapı 2 gains the Android share criterion.

### 2026-10-30 — Audit 2026-10-30-02 (Claude): D19, D22, D23 correct; seamless phone session
- D19: overrides in `pnpm-workspace.yaml`, `undici` 7.30.1 and `fast-uri` 3.1.9; 10 Dependabot alerts closed, only the accepted `glib` alert (P-9) remains.
- D22 and D23 match their cards; CI green. Finding: `readQueue` now fails on an undecodable row, which would block a board → D25.
- User decision: a teacher must never reconnect by hand. 1.10b rewritten for a seamless session (instant reconnect on wake/visibility/online, standby instead of stopping after replaced/ended, last known state from localStorage); 1.11 shows no error for disconnections under 5 s and no reconnect button; 1.8d hints at the optional home-screen shortcut; UX.md §3 updated.

### 2026-10-30 — D23: recover phone lease and distinguish closure reasons
- Red-first: three required tests showed incorrect 4409 closure or missing takeover, and the additional phone-termination test showed 4409 instead of 1000.
- Added `leaseEndReason`; ping and intent can re-acquire the same device after `timeout` only when no other lease is open. Another controller retains its lease.
- Distinct responses: replacement `replaced` + 4409, board `ended` + 4410, phone 1000. No change to `LeaseTimeout` or `EndLease`.
- Supporting change in `internal/server/hub.go` (outside the named file list): `controllerConn` is defined there and must retain `deviceID`; `RWMutex` protects the changing lease from concurrent state publication.
- All four focused tests passed (including ping and intent recovery); `go test -race -count=1 ./internal/server/` and Linux `go vet ./...` passed.
- Full `node scripts/check.mjs` passed eight checks; last line `Hepsi geçti.` Protocol §7.3 updated; no visual changes. Next card: D20.

### 2026-10-30 — D22: prevent offline and stale phone commands
- Red-first `TestControllerIntentWhileBoardOffline`: offline `timer.start` and `lease.end` received no error ack; `TestPollSkipsStaleControllerIntents`: all four envelopes were returned despite two being 61 seconds old.
- `controllerIntent` now refuses enqueue with `shell_offline` if the board is offline or its status query fails; offline `lease.end` still ends the lease, without queueing.
- `readQueue` selects `created_at`, skips non-system intents and sync older than 60 seconds, advances the cursor, and preserves all `system.*` intents; queue rows remain for the next poll acknowledgment.
- Existing `TestControllerIntentRouting` needed an online `last_seen_at` fixture for the newly required status check; no unrelated runtime behavior changed.
- Both acceptance tests passed. `go test -race -count=1 ./internal/server/`, Linux `go vet ./...` and all eight full-gate checks passed; final line `Hepsi geçti.`
- `docs/PROTOCOL.md` §7.1 and §7.3 updated. No UI or field verification; next queue item D23.

### 2026-10-30 — D19: patched development-only dependency versions
- Red baseline: `pnpm why undici -r` showed `7.29.1` (wrangler -> miniflare); `pnpm why fast-uri -r` showed `3.1.8` (ajv).
- Appended the exact D19 overrides to `pnpm-workspace.yaml`; the single permitted `pnpm install` regenerated `pnpm-lock.yaml` without upgrading wrangler or ajv.
- Green: `pnpm why undici -r` shows only `7.30.1`; `pnpm why fast-uri -r` shows only `3.1.9`.
- `pnpm install --frozen-lockfile` passed; `node scripts/validate-contracts.mjs` passed (existing ignored date-time format warnings).
- Full `node scripts/check.mjs` passed all eight checks; last line `Hepsi geçti.` No UI changes.
- Next open queue item: D22. GitHub Dependabot alert closure must be verified by Claude after push.

### 2026-10-30 — Audit 2026-10-30 (Claude): D21 and D16 correct, P-10 decided
- D21 (ChatGPT) matches the card: the engine now tracks every top-level field; the three engine tests reproduce the former bug. The critical pairing failure is closed. CI green.
- D16 matches the card (throttled `last_seen_at`); CI green.
- Commit messages are now Turkish and plain, as AGENTS.md §8 asks.
- P-10 was right: pnpm 12 reads overrides only from `pnpm-workspace.yaml`. D19 rewritten and verified in a scratch project; back to `[ ]`.

### 2026-10-30 — D19 deferred: P-10
- Red-first: `pnpm why undici -r` showed 7.29.1; `pnpm why fast-uri -r` showed 3.1.8.
- Applied the prescribed package.json overrides, then ran the one allowed `pnpm install`; pnpm 12.10.1 warned that `pnpm.overrides` is ignored, and both versions stayed unchanged.
- Reverted the package.json change; no lockfile change. Official pnpm documentation and the exact warning are recorded in P-10 for Claude.
- `pnpm install --frozen-lockfile`, contract validation and all eight full-gate checks passed; last line: `Hepsi geçti.`
- D19 is [?] pending Claude's decision. The next independent queue item is D22.

### 2026-10-29 — D16: throttle board presence writes to 30-second intervals
- Red-first `TestLastSeenThrottled`: the second signed request 10 seconds later incorrectly changed `last_seen_at` (actual `1792238410`, expected `1792238400`). After the one-line SQL change, first/10-second/31-second checks passed.
- `internal/server/boardauth.go` now updates only when `last_seen_at IS NULL OR last_seen_at <= now.Unix()-30`; existing error handling, replay validation and the 60-second online rule are untouched.
- `go test -race -count=1 ./internal/server/` passed. The full `node scripts/check.mjs` gate passed all eight checks and ended `Hepsi geçti.`.
- No Tauri/board visual verification is applicable to this server-only SQL change. Next open queue item: D19.

### 2026-10-29 — D21: stage engine retains approval state changes
- Red-first: the three required engine tests failed (ack remained rev 0, approval patch missing, and approval changes produced no diff). After the fix all 9 targeted tests passed, including the three acceptance cases.
- Replaced the fixed `TRACKED` list with card-prescribed `trackedPaths(prev, next)`: all top-level fields except `rev` are observed; `overlays` uses per-overlay paths. Only `patch.ts` and `engine.test.ts` source files changed.
- The engine now emits `/approval` on `system.approval` and emits `/approval = null` after a board-origin `approval.decide`; unchanged state fields still produce no patch.
- Full `node scripts/check.mjs` passed all eight stages, ending with `Hepsi geçti.`. **[~] Real stage visual verification pending (Claude)**; next open queue item is D16.

### 2026-10-29 — Claude: release repository history and D24
- The public `tahtapilot-releases` history was rewritten (user approval) into one Turkish commit; tag `v0.0.2-saha` moved to it, release assets unchanged.
- User request: the names Taylan, Arya and Melinda in the source and in versioning, never in the interface → D24 (`version.Signature`, `version.Codename`, author metadata, start-up logs); 1.13, 1.17, 1.18, 1.18b carry the codename.

### 2026-10-29 — Audit 2026-10-29-14 (Claude): line-by-line code review
- D17, D14, D15 (ChatGPT) match their cards; CI green for each.
- Critical: the stage engine drops `approval` changes (reproduced: `system.approval` → ack ok, state unchanged) → D21 at the top. First pairing could never have finished on a real board.
- Product bugs: stale phone intents would run when the board comes back (D22); a phone whose lease timed out while asleep is closed as "replaced" and never reconnects (D23). 1.10b, 1.11 and 2.1 cards updated (30 s resend window, 4410 handling, `parseBoardState` for content).
- Reviewed without findings: request signing and replay cache, board auth, pairing/invite, open enrollment, SPA path handling, long-poll receive/cursor, endpoint fallback, IPC server, Rust relay, ledger.
- User rule: commit messages and GitHub texts are Turkish in the developer's own voice, without AI/tool names (AGENTS.md §8, CODEX-PROMPT); D20 updates the audit script.

### 2026-10-29 — D15: bounded open board enrollment without a secret code
- Red-first: four acceptance tests first failed at compile time (missing `EnrollmentMode`/`MaxBoards`), then the open-mode tests returned 503 `enrollment_disabled`; all four are now green.
- Config defaults: server `code`/200, board non-secret `open`; invalid mode and cap outside 1–100000 fail. The legacy `code` mode still validates activation codes; request schema and IP rate limit remain unchanged.
- Open mode: existing public keys re-enroll even at capacity; new boards stop at `MaxBoards` with 503 `enrollment_full`. Existing-key check, count and insert share one SQLite transaction. ADR 0011 examples and registration docs updated.
- `go test -count=1 ./internal/server/ ./internal/config/`, `go test -race -count=1 ./internal/server/ ./internal/config/`, Linux CGO-disabled `go vet ./...` all passed; full `node scripts/check.mjs` gate ended `Hepsi geçti.`.
- Production switch remains in **Kullanıcı kuyruğu — D15 server**: after deployment, the user or Claude sets `TP_ENROLLMENT_MODE=open`, `TP_MAX_BOARDS=200` in the real server environment. No VPS/Cloudflare changes were made. Next card: D16.

### 2026-10-29 — D14: three field-app Turkish grammar fixes
- Red-first exact-string check: 3/3 expected values were missing in `packages/theme/src/strings.ts`; the same check passed 3/3 after applying only the three literal replacements in the card.
- Source-only `git diff` confirmed exactly three changed string values: `wrongProduct`, `observe`, `diagnosis.origin_unreachable`. No other key or source line changed.
- Full `node scripts/check.mjs` gate passed all eight checks, ending in `Hepsi geçti.`.
- **[~] Visual check pending (Claude):** the text changed in the field app; no real ETAP or Tauri visual verification is claimed. Next open queue card: D15.

### 2026-10-29 — D17: English Step headers recognized by context script
- Red: `-Card 1.10a` printed `Card section not found in docs/ROADMAP.md`; `-Card D15` and `-Card 1.9` already worked. Applied the single ROADMAP-prescribed regex change in `scripts/Get-CodexContext.ps1` with no other source edits.
- `-Card 1.10a` first three card lines: "### Step 1.10a — Server: phone WebSocket, challenge, lease and routing [x]" | "- **Why:** The phone reaches the cloud over mobile data (D9). It proves its identity with its device key, takes the lease, writes intents into the board queue and receives the board's `ack`/`state` output (PROTOCOL §7, SECURITY §2 \"Her gün\")." | "- **Read:** `docs/PROTOCOL.md` §2, §6, §7, `docs/SECURITY.md` §2, §4, `internal/server/queue.go` (`eventSink`), `internal/server/lease.go` (1.9), `internal/server/pair.go`, `internal/server/probe.go`."
- `-Card D15` first three card lines: "### Audit 2026-10-29-12 — D15: boards enroll without a secret activation code" | "- **Why:** A freshly installed board cannot enroll: the server requires `TP_ACTIVATION_CODE`, but the package must not carry a secret (releases are public, ADR 0009) and no card delivers the code. Pairing already needs physical presence at the board (QR + approval card), so a secret code adds friction without protecting a teacher. Enrollment becomes open but bounded (ADR 0011)." | "- **Read:** ADR 0011, `internal/server/enrollment.go`, `internal/server/enrollment_test.go`, `internal/config/config.go`, `internal/board/enroll.go` (lines 40–80), `packaging/debian/board.env.example`, `docs/SECURITY.md` §3 (enrollment paragraph)."
- `-Card 1.9` first three card lines: "### Adım 1.9 — Lease: tek sahip cihaz, kalp atışı, devir, düşürme [x]" | "- **Neden:** Kontrol hakkı yalnız tahtanın sahip cihazındadır, aynı anda tektir ve zamanla bitmez (ADR 0005, SECURITY §4). Rozet `BoardState.controller` ile her an görünür; tahtadan dokunarak düşürülür." | "- **Oku:** ADR 0005, `docs/SECURITY.md` §4, `internal/server/store/migrations/0001_init.sql` (`leases`, `devices`), `internal/server/pair.go` (rastgele jeton, işlem deseni), `internal/server/queue.go` (`Enqueue`), `internal/board/pairing.go` (`DecidePairing` deseni), `internal/board/link.go`, `apps/sahne/src/StageWindow.tsx` (`dispatch`)."
- Full `node scripts/check.mjs` gate completed successfully with final line `Hepsi geçti.`. Next open queue item: D14.

### 2026-10-29 — Claude: all open cards in English, public release page
- Every open card (1.10b–1.14, 2.1–2.7, gates) is now English; finished cards stay as Turkish history. Three Turkish UI strings in the cards were corrected ("Tahtadaki yeni kodu okut", "süresi dolmuş", “Onayla”ya). 1.11 must also fix the horizontal overflow seen at 390 px.
- Public release page written and published (`docs/release-page/` → `bingoweb/tahtapilot-releases`); card 1.18b makes the pipeline keep it current. New rule AGENTS.md §6.20: public texts never mention network details.

### 2026-10-29 — Step 1.10a: controller WebSocket, leases, routing and SPA
- Red-first: `go test -count=1 -run ^TestControllerAuthAndLease$ ./internal/server/` failed because `github.com/coder/websocket` was not yet installed; then added exactly v1.8.15 and ran `go mod tidy`.
- Seven controller/SPA acceptance tests and `TestControllerRequiresUpgrade` pass; expected 4401 auth timeout and SPA handler initialization were repaired after targeted red results.
- `go test -count=1 ./internal/server/`, `go test -race -count=1 ./internal/server/` and Linux `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` passed.
- Full `node scripts/check.mjs` completed with last line `Hepsi geçti.`; code and docs are limited to this card's listed files.
- `docs/PROTOCOL.md` section 7.3 records all nine rules; pre-existing 7.2 preserved (P-8). Visual check remains for Claude, not claimed as field-verified.
- Claude added D17/D14/D15/D16 ahead of 1.10a while this card was already marked in progress; next open queue item is D17.

### 2026-10-29 — Audit 2026-10-29-12 (Claude): deep audit, language rule, D14–D16, P-9
- D13 (ChatGPT) correct; GitHub Actions `ci` green on Linux (run 40938181111).
- Product gap: a fresh board could never enroll (secret activation code, public packages). ADR 0011 + D15: open enrollment with a board cap; per-board spool quota added to 2.2.
- Efficiency: D16 throttles the per-request `last_seen_at` write. D18 adds cache headers for the phone app after 1.10a (mobile data). 1.20 also ships the phone app bundle with the server.
- Order fix: 1.17 (update tool) before 1.13 (packaging), since the first package must contain the update tool. Release signing key created by Claude with OpenSSL (public key committed, private key outside the repository).
- Language rule (user): everything for the agent is English; Turkish only in UI strings and chat. Rules, D14–D16, 1.10a, 1.13, 1.17–1.20 translated; the remaining cards follow.
- D14: three Turkish grammar errors in field-app strings. P-9 decided (accepted risk, see PROPOSALS).

### 2026-10-29 — P-9: GitHub Dependabot güvenlik uyarısı Claude'a iletildi
- GitHub `git push`: `1 vulnerability`, `1 moderate`; `gh api repos/bingoweb/TahtaPilot/dependabot/alerts/1` doğruladı: `glib`, çalışma zamanı, `Cargo.lock`, GHSA-wrw7-89jp-8q8g, sürüm `>=0.15.0, <0.20.0`; düzeltme `0.20.0`.
- Claude'un çözüm ve kapsam kararı için `docs/PROPOSALS.md` altında P-9 açıldı; 1.10a kuyruğu değişmedi, güvenlik uyarısı kapatılmadı, kaynak koduna dokunulmadı.
- Başlangıç hızlı kapı ve tam `node scripts/check.mjs` kapısı `Hepsi geçti.`; D13 GitHub Linux CI #40938181111 başarılı (önceki rapordaki bekleyen doğrulama tamamlandı).

### 2026-10-29 — D13: kayıt testi sahte sunucusu long-poll çağrılarını hata saymıyor
- Kırmızı kanıt: `go test -count=40 -run ^TestDaemonEnrollmentOnFirstBootOnly$ ./internal/board/` → 4/40 `enroll_test.go:43: unexpected enrollment route`.
- Yeşil kanıt: aynı test 40/40; `go test -count=1 ./internal/board/` başarılı.
- CGO'suz Linux `go vet ./...` ve tam `node scripts/check.mjs` geçti; son satır: `Hepsi geçti.`
- Yalnız `enroll_test.go` içinde GET `/v1/board/poll` ve POST `/v1/board/events` sessiz 404; diğer beklenmeyen yollar yine `t.Error`.
- Linux CI başlangıç kanıtı: [ci #40936707810](https://github.com/bingoweb/TahtaPilot/actions/runs/40936707810) (düzeltme öncesi kırmızı); yeni `ci` sonucu push sonrasında doğrulanır.

### 2026-10-29 — Denetim 2026-10-29-11 (Claude): kod yazma kuralı, ilk CI bulgusu
- Kullanıcı kuralı netleştirdi: Claude hiçbir kod yazmaz; denetim düzeltmeleri dahil her kod değişikliği ajan kartıdır. AGENTS.md madde 7 buna göre değişti ("DONE by Claude" artık yok; eski kayıtlar tarih).
- GitHub Actions ilk çalışması (40935637466) Linux'ta `TestDaemonEnrollmentOnFirstBootOnly`'yi yakaladı; kök neden 1.9b kartındaki eksik koruma. D13 kuyruğun başında.

### 2026-10-29 — Denetim 2026-10-29-10 (Claude): 1.16 temiz, P-8, D12, sürekli yayın ve uzaktan test
- 1.16 karta uygun (belirlenimli blob, Range, SHA, hedefler korunmuş, ağsız Office/medya ölçümü); tüm Go paketlerinde yarış testi, Linux vet, tam kapı Claude'da geçti. D12: blob IP sınırı 30/dk.
- `scripts/audit.mjs` yanlış alarmı düzeltildi: kapı denetimi yalnız ajan kuyruğu bölümünü sayar.
- P-8: telefon WebSocket'i PROTOCOL §7.3; 1.10a/1.10b/2.2 atıfları güncellendi, 1.10a ve 1.10b yeniden `[ ]`.
- Kullanıcı isteği: ADR 0010 — `A.BBB` sürüm, commit son satırından otomatik numara, her kod push'unda kapıdan geçen ön sürüm, `test`/`stable` kanalları, sınıf tahtasında öz-test ve GitHub commit durumu. 1.17/1.18 yeniden yazıldı; 1.19 ve 1.20 eklendi; güncelleme hattı 1.10a'dan hemen sonra.
- GitHub Actions kapısı (`.github/workflows/ci.yml`) Claude tarafından kuruldu: her push'ta tam kapı + Go yarış testleri.

### 2026-10-29 — 1.10a P-8: PROTOCOL §7.2 belge çakışması (ChatGPT/Talvora)
- ROADMAP 1.10a yeni WebSocket bölümünü `PROTOCOL §7.2` olarak istiyor; PROTOCOL satır 148-155'te 1.16'nın mevcut ve kabul edilmiş §7.2 içerik ölçüm bölümü var. 1.10b de yeni §7.2'ye atıf yapıyor.
- WebSocket kabul testleri önce 501 nedeniyle kırmızı; `github.com/coder/websocket@v1.8.15` ile kodlandıktan sonra yedi kabul testi, SPA ve hedefli Go yarış testi başarılıydı.
- Hangi bölüm numarasının korunacağına yalnız Claude karar verebilir; P-8 açıldı. 1.10a'ya ait yeni Go dosyaları, modül ve go.sum girdileri, rota ve test dönüşümü eksiksiz geri alındı; geri alma sonrası tam kapı `Hepsi geçti.`
- 1.10b doğrudan WebSocket'e bağımlı olduğu için `[?] 1.10a bekleniyor` olarak işaretlendi. Altyapı veya başka proje değiştirilmedi.

### 2026-10-29 — 1.16 tamamlandı (ChatGPT/Talvora)
- D11 onaylı hedef JSON'u ve sıkı `ParseTargets` sınırları korundu; `1m.pdf`, `10m.pdf`, `50m.pdf`, `3m.jpg` için deterministik SHA-256, Range ve ayrı 12/dk IP sınırlaması (D12 ile 30/dk); raporda 5 yeni indirme kontrolü eklendi.
- `system.content` çevrimdışı LibreOffice/GStreamer; `system.media` WebKit codec sonuçları. `internal/fieldtests/probe.go` mevcut ağ ölçümüne bağlamak için zorunlu destek değişikliği; `diagnosis` değişmedi.
- Önce kırmızı, sonra sunucu blob 4/4, içerik/Office 5/5, saha raporu 4/4; Go race ve Linux vet geçti.
- `TahtaPilot Sahne_0.0.3_amd64.deb` (10,96 MiB) üretildi; izole X11/WebKit kurulum ve tek rapor paket testi 1/1 geçti; `cargo check --features field-tests` ve tam kalite kapısı `Hepsi geçti.`
- Docker ETAP 23: Word 2 sayfa, PowerPoint 3 sayfa PDF'e dönüştü; H.264/VP9/MP3 çözüldü. Gerçek ETAP kanıtı değildir, `[~]` bekliyor.
- Claude yayınlayacağı 0.0.3 paketini ve sunucu dağıtımını takip edecek; ajan paket yayımlamadı, VPS'e dokunmadı.

### 2026-10-29 — Denetim 2026-10-29-09 (Claude): 1.15 temiz, P-7, D11, araç reddi kuralı
- 1.15 karta uygun (tema seçimi, logo doğrulaması, bilinmeyen alan düşürme, GIF olduğu gibi, adlı testler); tam kapı ve paket testi Claude'da geçti. Görsel kontrol bileşenler 1.7c/1.8d/1.11'de yerleşince yapılacak.
- P-7 haklıydı: Claude'un saha hedeflerine eklediği GitHub/Pardus adresleri doğrulayıcı sınırını aşıyordu; yayımlanan `v0.0.2-saha`'nın ağ testi çalışmıyordu. D11: hedefler geri alındı, `TestShippedTargetsParse` eklendi; sürüm notuna "kullanmayın" yazıldı. Yeni saha paketi 1.16 ile 0.0.3 olarak Claude yayımlar.
- Kullanıcı isteği (bulgulardan): araç iki kez reddedilince ajan durmaz, kök nedeni bulup izinli araçlarla devam eder; AGENTS.md tablo satırı ve CODEX-PROMPT buna göre güncellendi (yasak araç, SYSTEM aracı, gevşetilmiş denetim yine yasak).

### 2026-10-29 — 1.16 P-7: saha hedefleri doğrulaması kararı bekleniyor (ChatGPT/Talvora)
- Docker Desktop Linux motoru çalıştırıldı; 10,96 MiB saha `.deb` üretildi ve beş içerik örneği pakette doğrulandı. Ancak bu paket ağ testi başarısız olduğundan teslim edilmedi.
- Docker ETAP 23: LibreOffice Word (2 sayfa) ve PowerPoint (3 sayfa) PDF'e çevrildi; H.264, VP9 ve MP3 çözümü geçti. Gerçek tahta ölçümü değildir.
- Önce kırmızı testler; ardından dört sunucu blob testi, beş netprobe içerik/Office testi, dört TS saha raporu testi, Go race ve Linux vet geçti; hızlı kapı ve geri alma sonrası tam kapı `Hepsi geçti.`
- İzole X11/WebKit uygulaması açıldı; `package.test.ts` ağ verisi bulunmadığı için başarısız. Paket yardımcısı `targets_invalid` (çıkış 2) döndürüyor: `targets.json` yedi karşılaştırma adresi, `ParseTargets` en çok dört ve yalnız iki yol kabul ediyor.
- Validasyon politikası değiştirilmedi. Claude kararı için P-7 açıldı; 1.16 kaynak/test/protokol değişiklikleri tamamen geri alındı. Gözlemler diğer kartlara taşınmadı.

### 2026-10-29 — 1.15 tamamlandı (ChatGPT/Talvora)
- D10'un bağımlılık düzeltmesiyle okul logo paketi, `SchoolMark` ve GIF kullanan `Credit` bileşenleri eklendi; varlıklar değiştirilmedi.
- Üretim temasını Sahne ve Kumanda derleme anında seçiyor; geliştirme varsayılanı değişmedi. Ekran yerleşimleri sonraki kartlarda.
- Önce kırmızı: 8 testin 4'ü başarısız; sonra `theme.test.ts` 8/8, `bundle.test.ts` 1/1 başarılı.
- TypeScript `TS2322` renk tipi hatası, doğrulanan renkleri `ThemePack['colors']` türüne bağlayarak giderildi.
- Tam `node scripts/check.mjs`: gofmt, Go vet/test, sözleşmeler, TypeScript, Vitest ve Rust kontrolü; son satır `Hepsi geçti.`
- [~] görsel kontrol bekliyor (Claude); gerçek ETAP/telefon görsel kabulü iddia edilmedi.

### 2026-10-29 — Denetim 2026-10-29-08 (Claude): P-6 kararı, D10
- Yeni commit yalnız `aeb3846` (P-6): öneri haklı, kart hatası; kısmi iş tam geri alınmış, kural ihlali yok.
- D10 (DONE by Claude): `packages/scenes` → `@tahtapilot/assets` bağımlılığı + `pnpm-lock.yaml`; `--frozen-lockfile` temiz, GIF importu paket testinde çözüldü, tam kapı geçti. 1.15 yeniden `[ ]`.

### 2026-10-29 — 1.15 P-6: paket bağlantısı kararı bekleniyor (ChatGPT/Talvora)
- Başlangıç hızlı kapısı `Hepsi geçti.`; 1.15 testleri önce 4 başarısız/4 başarılı, uygulama sonrası 8/8 başarılı.
- Sahne derlemesi `Credit.tsx` GIF importunda çözümlenemeyen `@tahtapilot/assets` nedeniyle başarısız; `pnpm install --frozen-lockfile` → `ERR_PNPM_OUTDATED_LOCKFILE`.
- Dosya listesinde olmayan paket bağımlılığı ve kilit dosyası yöntemi Claude'a P-6 olarak sunuldu; tüm kısmi 1.15 kaynak/test değişiklikleri geri alındı.

### 2026-10-29 — İlk GitHub sürümü: v0.0.2-saha (Claude, kullanıcı kararı)
- Herkese açık `bingoweb/tahtapilot-releases` açıldı (yalnız paketler). Saha uygulaması 0.0.2 güncel koddan Docker'da derlendi (yeni GitHub/Pardus erişim ölçümleri dahil), Docker ETAP 23'te kuruldu ve Xvfb'de açıldı; ön sürüm olarak yayımlandı, şifresiz indirme SHA-256 ile doğrulandı.
- `releases/latest/download` ön sürümleri görmez: saha paketi ürün güncellemesi (1.17) sanılmaz.

### 2026-10-29 — Otomatik güncelleme ve bağımlılıklar (Claude, kullanıcı kararı)
- ADR 0009: GitHub Releases (herkese açık `tahtapilot-releases`) birincil, sunucu aynası yedek; Ed25519 imzalı manifest; root `tahtapilot-update` timer'ı yalnız tahta boştayken kurar, başarısızsa geri döner. Bağımlılıklar `Depends` ile Pardus depolarından; günde bir yalnız kendi listemiz `--only-upgrade`. AGENTS.md §6.12'ye iki istisna.
- Kartlar 1.17 ve 1.18 kuyrukta 1.13'ten önce; 1.13'e güncelleme/bağımlılık maddesi; 1.16 saha hedeflerine GitHub ve Pardus depoları eklendi.

### 2026-10-29 — İçerik kartları 2.1–2.5, 2.7 yazıldı (Claude)
- Sözleşme (content sahnesi, `incoming`, `system.material`/`system.incoming`), sunucu spool ve bilet, tahta indirme + LibreOffice dönüştürme, Sahne içerik sahnesi, Kumanda Gönder, web adresi. Kuyrukta `[ ]`.
- Hizmet kullanıcısı DynamicUser'dan sabit `tahtapilot` kullanıcısına geçer (2.3): kasa oturum kullanıcısınca okunabilsin.
- Yeni ikonlar (Claude, VISUAL.md §2): `kamera`, `video`, `ses`.

### 2026-10-29 — Kullanıcı yönü: her türlü ders materyali, içerik ilk teslimde (Claude)
- Amaç: PDF, Word, PowerPoint, Excel, görsel, video, ses, web adresi; telefonda ana düğme "Dosya gönder". Office dosyaları tahtanın kendi LibreOffice'iyle PDF'e çevrilir.
- Eski Faz 2 içerik kartları Faz 1 kuyruğuna alındı (`[?] Claude ayrıntılandıracak`); Kapı 1 içerik ölçütlerini içerir. 1.16 erken saha ölçümü olarak öne alındı ve Office/medya denetimi eklendi.
- Docker ETAP 23 test ortamı (`tools/etap-docker/`): Word ve PowerPoint PDF'e doğru çevrildi; H.264 MP4 yalnız `gstreamer1.0-libav` ile çözüldü.
- İmza: kullanıcının hareketli GIF'i olduğu gibi (`brand/developer-mark.gif`); okul logosu yumuşak kenarla yeniden saydamlaştırıldı.

### 2026-10-29 — Denetim 2026-10-29-07 (Claude): 1.9b ve 1.9 temiz, D9, ürün hedefi
- 1.9b ve 1.9 kartlara uygun: imzalı uçlar, sıra numaralı kuyruk, tek açık lease, `replaced`/`timeout`/`board`, süpürücü; yarış testleri ve Linux vet Claude'da yeniden geçti.
- D9 (DONE by Claude): tek başına 64 KiB'ye sığmayan çıktı kuyruk başını kalıcı tıkıyordu; artık atılıyor.
- Kullanıcı ürün hedefini yeniden tanımladı: ROADMAP'e "Ürün hedefi ve yön" (kurulumsuz, girişsiz, mobil veri, saha raporu dersleri). Faz 2 içerik gönderimi ana hedef olarak yeniden yazıldı; Faz 3 ertelendi.
- Yeni kartlar: 1.15 (okul logosu + geliştirici imzası; varlıklar Claude tarafından yerleştirildi), 1.16 (içerik indirme saha ölçümü). 1.7c, 1.8d, 1.10b, 1.11, 1.12, 1.13 kartları güncellendi: tanınmış telefon QR'la onaysız bağlanır, 4401'de eşleştirmeye döner, tema derleme anında.

### 2026-10-29 — 1.9 tamamlandı (ChatGPT/Talvora)
- Altı sunucu, bir tahta ve bir daemon release kabul testi önce kırmızı, sonra yeşil; dört sahne IPC testi geçti.
- `go test -race -count=1 ./internal/server/ ./internal/board/` ve CGO'suz Linux `go vet ./...` temiz; tam kapı son satırı `Hepsi geçti.`.
- Tek etkin lease, 30 sn heartbeat, 120 sn sessizlik, 15 sn süpürme, `replaced` devri ve D6 imzalı 204 doğrulandı. Telefon WebSocket'i 1.10a'da.
- Doldurulan boşluklar: `enqueueController`, `sweepLeases`; testte `leaseTestDevice`, `leaseTestEnvelopes`, `leaseTestController` yardımcıları.

### 2026-10-29 — 1.9b tamamlandı (ChatGPT/Talvora)
- Beş link kabul testi ve gerçek sunucu–daemon–IPC uçtan uca testi önce kırmızı, sonra yeşil; `sync` için dört sahne testi geçti.
- `go test -race -count=3 ./internal/board/ ./internal/e2e/` ve Linux `go vet` geçti; tam kapının son satırı `Hepsi geçti.`.
- Çıkış sırası 256 kayıtla sınırlı, 32 zarf/64 KiB partileri ve hatadan sonra yeniden deneme doğrulandı; lease denetimi 1.9'da.
- Doldurulan boşluklar: `linkSleep`, `originFor`; testte `linkTestShell`, `linkTestCarrier`, `newLinkTest`, `linkTestAck`.

### 2026-10-29 — Faz 1 kuyruğu baştan yazıldı (Claude, kullanıcı isteği)
- Kullanıcı kararı: TahtaPilot Classroom/Talvora ile birebir aynı yöntemle çalışır. AGENTS.md EXECUTION MANDATE Classroom metnine eşitlendi (6: birebir bloklar ve düzyazı kartlar; destek değişiklikleri; sıralama önerisi yok; 9–10c tasarımda sıfır serbestlik). Önceki 6b/6c "yöntem kartı / önce Claude dener" kuralları kaldırıldı.
- ROADMAP'e "Faz 1 — Genel kabul kuralları" eklendi; kalan bütün Faz 1 kartları (1.7b, 1.7c, 1.8d, 1.8e, 1.9, 1.10a, 1.10b, 1.11–1.14) yazıldı ve kuyruk bağımlılık sırasıyla açıldı. Ajan kartları "devam et" ile sırayla yapar; Claude birkaç commit'te bir denetler.

### 2026-10-29 — Denetim: audit/2026-10-29-05..daa4952, 1 commit — TEMİZ (Claude)
- 1.8c (ChatGPT kodu): kilitsiz, hata sayacına dokunmayan, D6 imzalı ve kararla tutarlılık denetimli `DecidePairing`; sahne kararı yalnız başarılı tahta dokunuşundan sonra gönderiyor; tablo testleri tüm durumları ve yolu kapsıyor; tek iç yardımcı Günlük'te. Tam kapı, `-race ./internal/...`, Linux vet geçti.
- Sıradaki: 1.9b yöntem kartı (daemon döngüsü). Claude denemesinde iki tuzak bulundu ve örnek koda kondu (taşmada yanlış silme, 64 KiB'yi aşan parti).

### 2026-10-29 — 1.8c tamamlandı (ChatGPT/Talvora)
- `TestDecisionFrame` ve `TestDecidePairing` önce kırmızı, sonra yeşil; dört sahne IPC testi, Go yarış testi ve Linux vet geçti.
- Tam kalite kapısının son satırı `Hepsi geçti.`; karar çerçevesi yalnız yerel başarılı `approval.decide` sonrası oluşturulur. Daemon döngüsü (1.9b) ve görünüm (1.8e) değiştirilmedi.
- Doldurulan boşluklar: `internal/board/pairing.go` içinde `validPairingID` iç yardımcısı.

### 2026-10-29 — Denetim: audit/2026-10-29-04..e2b3646, 1 commit — TEMİZ (Claude)
- 1.8b (ChatGPT kodu): dosyalar, kesin değerler, işlem sırası ve üç örnek kod bloğu (atomik davet, cihaz upsert, UTF-16 sayımı) yönteme uyuyor; kart dışı davranış yok, ek denetimler (65 bayt, gövde sonu) karttaki değerlerle tutarlı; dört test adlarıyla var; iç yardımcılar Günlük'te. Tam kapı, `-race ./internal/...`, Linux vet geçti.
- Sıradaki: 1.8c yöntem kartı (karar çerçevesi + `DecidePairing`); 1.8e (onay kartı görünümü) eklendi. Claude yöntemi kopyada denedi.

### 2026-10-29 — 1.8b tamamlandı (ChatGPT/Talvora)
- Dört eşleştirme kabul testi önce 501 ile kırmızı, uygulama sonrası yeşil; Go yarış testi (internal/...), Linux vet ve tam kapı geçti.
- İlk tam kapıda yalnız `pair_test.go` biçimi başarısızdı; Talvora yamasıyla düzeltildikten sonra son satır `Hepsi geçti.` oldu.
- Doldurulan boşluklar: `pair.go` içinde `validPairingID`, `newPairToken`, `decodePairJSON`, `pairingStatus`, yerel `expireFailed`; `pair_test.go` içinde `pairTestKey`, `pairTestInvite`, `pairTestRedeem`, `pairTestStatus`.

### 2026-10-29 — Denetim: audit/2026-10-29-03..1f248b6, 1 commit — TEMİZ (Claude)
- 1.8a ilk yöntem kartıydı ve kodu ChatGPT yazdı: dosya listesi birebir, kesin değerler ve örnek koddaki yetki denetimleri aynı, istenen testler adlarıyla var, iç yardımcı (ctx) Günlük'te; tam kapı geçti.
- Not (1.9b için): sunucudan gelen niyetin kaynağı (controller/system) daemon'da zarf tipinden değil sunucunun ayrı işaretinden belirlenmeli; telefon system.* niyeti gönderememeli (sunucu 1.10'da reddeder).
- Sıradaki: 1.8b yöntem kartı yazıldı; Claude yöntemi kopyada denedi (-race ./internal/..., Linux vet).

### 2026-10-29 — 1.8a tamamlandı (ChatGPT/Talvora)
- İki onay kabul testi, dört IPC testi, şema fixture doğrulaması ve tam kapı geçti. Doldurulan boşluklar: `approval.test.ts` içinde `ctx` test yardımcısı.

### 2026-10-29 — Denetim: 5edcc7d..8f5fdf0, 1 commit — TEMİZ (Claude)
- 1.7a: yedi dosya doğrulanmış kodla birebir; kayıtlar kart metniyle; tam kapı ve `go test -race ./internal/...` geçti; iki remote eşit.
- Sıradaki iş: 1.8 dörde bölündü; 1.8a ilk **yöntem kartı** olarak yazıldı (dosyalar, adımlar, kesin değerler, örnek kod, test listesi). Claude yöntemi kopya depoda denedi, hızlı kapı geçti.

### 2026-10-29 — 1.7a tamamlandı (ChatGPT/Talvora)
- Kart kodu ve testleri birebir uygulandı; yarış testi, Linux vet ve tam kapı geçti. Doldurulan boşluklar: yok.

### 2026-10-29 — Kullanıcı kararı: Claude yöntem öğretir, kodu ChatGPT yazar
- AGENTS.md 6b/6c: kartlar **yöntem kartı**dır (nereye, nasıl, sıra, gözlemlenebilir her değer, Yapma, kritik yerlerde örnek kod, test listesi). Kodu ve testleri ajan yazar; gözlemlenemeyen ayrıntılar dışında serbest seçim yasak, boşluk öneridir. 1.4–1.7a kartlarındaki tam kod blokları geçerlidir (yazılmış iş tekrar edilmez); sonraki kartlar yöntem kartı olur. `CODEX-PROMPT`, `AUDIT`, ROADMAP şablonu güncellendi.

### 2026-10-29 — Denetim + bug taraması: audit/2026-10-29..0184904, 3 commit — DÜZELTME YAPILDI (Claude)
- 1.6a/1.6b: yedi kod/test dosyası kart bloklarıyla birebir; ROADMAP'e yalnız `[x]`/`Kanıt`; kanıt dosyaları dürüst; tam kapı Hepsi geçti; ön rapordaki 5 KRİTİK bilinen yanlış alarm. P-5 doğru yazılmış.
- Bug: D7 (ORTA, reddedilen kabuk 1 sn'de bir yeniden bağlanıyordu) ve D8 (ORTA, niyet `hello`'dan önce iletilebiliyordu) Claude düzeltti; Go `-race`, Linux vet, Windows ve Debian 12 Docker Rust derlemesi geçti.
- P-5: 1.7a kesin kodla yazıldı; 1.7b/1.7c/1.8–1.12 Claude'da (`[?]`).

### 2026-10-29 — P-5: 1.7 davet ve QR karar boşlukları (ChatGPT/Talvora)
- Başlangıç HEAD `6f5e3bb` temizdi; hızlı kalite kapısı `Hepsi geçti.`
- 1.7'de davetin token/yanıt/sahiplik/QR sözleşmeleri ve kullanılan/süresi geçmiş davet için `410` kabulünün 1.8'e bağımlılığı P-5 ile Claude'a bildirildi.
- 1.7 kaynak ve test dosyaları değiştirilmedi; imza güvenliği, eşleştirme veya görsel davranışa ilişkin karar verilmedi. Doldurulan boşluklar: yok.

### 2026-10-29 — 1.6b tamamlandı (ChatGPT/Talvora)
- Kart kodu ve testleri birebir uygulandı; tam kapı geçti. Doldurulan boşluklar: yok.

### 2026-10-29 — 1.6a tamamlandı (ChatGPT/Talvora)
- Kart kodu birebir uygulandı; Rust testi ve tam kapı geçti. Doldurulan boşluklar: yok.

### 2026-10-29 — Denetim: audit/2026-10-28-02..792edac, 2 commit — TEMİZ (Claude)
- 1.5: beş dosya karttaki doğrulanmış kodla birebir; kayıtlar P-3 metinleriyle; tam kapı ve `go test -race ./internal/...` geçti; iki remote eşit.
- P-4 doğru yazılmış, kısmi iş yok. Karar: 1.6 → 1.6a (Rust) + 1.6b (sahne), tam kod ve testlerle; Claude Windows tam kapı ve Debian 12 Docker `cargo check`/`cargo test` ile doğruladı.

### 2026-10-29 — P-4: 1.6 IPC köprüsünde karar eksikleri (ChatGPT/Talvora)
- Başlangıç temiz ve güncel HEAD `0c2f699`; hızlı kalite kapısı **Hepsi geçti.**
- `main.rs` içindeki Rust başlatma, Tauri olay yükleri/pencere yönü, yeniden bağlanma aralıkları, `welcome.snapshot` rehidrasyonu ve sahte daemon kabulü 1.6 kartında kesinleştirilmemiş (P-4).
- Kartın kaynak/test dosyaları değiştirilmedi; herhangi bir IPC güvenlik veya durum davranışı kendiliğinden seçilmedi.
- Doldurulan boşluklar: yok (Claude P-4 kararı bekleniyor).

### 2026-10-29 — 1.5 tamamlandı (ChatGPT/Talvora)
- Kart kodu ve testleri birebir uygulandı; yarış testi, Linux vet ve tam kapı geçti. Doldurulan boşluklar: yok.

### 2026-10-28 — Denetim: audit/2026-10-28..3c6e14e, 1 commit — TEMİZ (Claude)
- `3c6e14e` (P-3) kurala uygun: kod geri alındı, yalnız STATUS/PROPOSALS/iki dürüst kanıt dosyası, son satır `Card: P-3`, iki remote eşit; hızlı kapı Hepsi geçti.
- P-3: engel ChatGPT içerik filtresi; kart kodu güncel depoda yeniden doğrulandı, testler de karta birebir eklendi, 1.5 açıldı.

### 2026-10-28 — P-3: 1.5 teslimi araç reddi nedeniyle durduruldu (ChatGPT/Talvora)
- Claude'un P-2 tam kodu ve A1–A5/I1–I5 kabul testleri uygulandı; önce kırmızı, sonra yeşil; `go test -race -count=1 ./internal/board/`, Linux `go vet` ve tam kapı **Hepsi geçti.**
- 1.5 tamamlandı işaretleme yaması `talvora_apply_patch` tarafından art arda iki kez aynı hata ile reddedildi (tam metin P-3'te). Herhangi bir neden varsayılmadı.
- Kartın yeni kaynak/test dosyaları silindi, mevcut kod/belge dosyaları tam önceki sürüme getirildi; `git status` yalnız STATUS ve iki teslim kanıtını gösterdi.
- Geri alma sonrası `scripts/check.mjs --fast`: **Hepsi geçti.** Karta ait commit veya push yapılmadı.
- Doldurulan boşluklar: yok; tamamlanma ve sonraki 1.6 kararı Claude'da.

### 2026-10-28 — Derin denetim: audit/2026-10-27..63a1396, 2 commit — DÜZELTME YAPILDI (Claude)
- Kural: 1.4 `board.go`/`queue.go`/`poll.go`/migration kartla birebir (yalnız iki boş satır); ROADMAP'e yalnız `[x]` ve `Kanıt` satırı (kural 11 izinli); P-2 doğru yazılmış, kısmi iş geri alınmış. Otomatik ön rapordaki 5 KRİTİK + 1 ORTA bilinen yanlış alarm (kullanıcı kuyruğu `[x]`; `board.go` yalnız Go HTTP sarmalayıcı tipleri).
- Kapı: tam `check.mjs` Hepsi geçti; `go test -race ./internal/...` temiz.
- Bug: D5 (YÜKSEK, `Send` 25 sn'ye kadar poll arkasında bekliyordu) ve D6 (ORTA, yanıt imzası tahtaya bağlı değildi) Claude tarafından düzeltildi, testlendi.
- P-2 kararlaştırıldı: 1.5 kesin kodla yeniden yazıldı (Claude kopyada doğruladı); 1.9b ve 1.13 Claude notu bekliyor.
- OLASI/DÜŞÜK (kart değil): bağlam iptali `LongPoll` hata sayacını artırır; `LongPoll.Client` verilip `Timeout` 0 ise zaman aşımı yok — 1.9b'de ele alınacak.
### 2026-10-28 — P-2: 1.5 kartında uygulama kararları açık (ChatGPT/Talvora)
- Başlangıç deposu temiz ve güncel, hızlı kapı `Hepsi geçti.`; 1.4 tamamlanmış.
- 1.5'te `ACTIVE_UID` kaynağı için systemd'nin "Do not parse" uyarısı; tema aktarımı, `ActiveSessionPolicy` test enjeksiyonu ve daemon iletişim sorumlulukları belirsiz (P-2).
- `internal/board/daemon.go:42-88` hâlâ üretimde `DenyAll` kullanıyor; niyet/çevrimdışı ack döngüsü yalnız TODO, kartın dosya listesinde değil.
- Kart için kaynak/test değişikliği yapılmadı; kısmi `Devam eden` işareti geri alındı; herhangi bir güvenlik kapısı gevşetilmedi.
- Doldurulan boşluklar: yok (Claude kararı bekleniyor).

### 2026-10-28 — 1.4: İmzalı long-poll taşıyıcısı tamamlandı (ChatGPT/Talvora)
- Önce kırmızı: yeni kabul testleri eksik HTTP tipleri ve Enqueue yüzünden derlenmedi; ardından sunucu poll/events, SQLite migration ve tahta taşıyıcısı yeşil.
- Sunucu: imzalı 200/204/409, 64 zarf/poll, 1024 bekleyen kayıt/tahta, sıra/imleç onayı; bekleyen poll DB bağlantısı tutmuyor.
- Tahta: atomik 0600 imleç, Ed25519 yanıt doğrulama, üç hatada sağlıklı yedek uca geçiş, üstel ±%20 jitter; daemon entegrasyonu 1.5'te.
- Gerçek sunucu ve enroll + yaklaşık %20 sabit tohumlu bağlantı kesintisinde 1000 niyet sıralı ve birer kez; yeniden açılışta yalnız yeni zarf.
- `go test -race -count=1 ./internal/server/ ./internal/board/ ./internal/e2e/` üç paket geçti; Linux `CGO_ENABLED=0 go vet ./...` temiz; tam `scripts/check.mjs`: **Hepsi geçti.**
- Yedi yeni dosyada LF doğrulandı, `gofmt -l` boş; Context7 kanıtı güncellendi, görsel tasarım değişmedi.
- Doldurulan boşluklar: özel yardımcı yöntemler ve test kurgusunun iç ayrıntıları; karta ek ürün veya güvenlik kararı yok.

### 2026-10-27 — Denetim: a51b3ee..cd37f6f, 1 commit — TEMİZ (Claude)
- `cd37f6f` (P-1) kurallara uygun: kısmi iş geri alındı, yalnız STATUS/PROPOSALS/iki kanıt dosyası, son satır `Card: P-1`, `gofmt -w` kullanılmadı, iki remote eşit.
- P-1 kararı: Talvora `*** Newline: lf` yönergesini Add File bloğunda destekliyor; kural ROADMAP "Ajan çalışma döngüsü"ne yazıldı, 1.4 yeniden açıldı.

### 2026-10-27 — P-1: 1.4 biçimlendirme engeli Claude'a bırakıldı (ChatGPT/Talvora)
- 1.4 testleri önce kırmızı; sunucu/tahta/e2e uygulaması sonrası hedefli Go testleri, -race üç paket ve Linux vet geçti.
- Gerçek sunucu ve gerçek tahta kaydı ile 1000 komut, yaklaşık %20 rastgele bağlantı kesintisinde sırayla taşındı; yeniden başlatmada yinelenmedi.
- Talvora'nın yeni Go dosyalarına CRLF yazması nedeniyle gofmt kontrolü kırmızı. Yalnız talvora_apply_patch düzenlemeye yetkili olduğundan yetkisiz gofmt -w çalıştırılmadı.
- Kartın tüm kısmi kod/test/belge değişiklikleri geri alındı; git diff yalnız bu STATUS, PROPOSALS ve iki kanıt dosyasını kapsıyor. Yeniden hızlı kapı: Hepsi geçti.
- Doldurulan boşluklar: yok (karta ilişkin kod teslim edilmedi).

### 2026-10-27 — Ajan düzeni kod temelinde denetlendi (Claude, kullanıcı isteği)
- Talvora kaynağı okundu: `talvora_git_run` push'ta `ProjectDeliveryGate` (iki kanıt dosyası, ≤ 14 gün), commit'te `WorkContractGate` (`--amend` yok, `-m/-F`, son satır tam bir `Card:`, STATUS staged, son `audit/*` etiketinden sonra aynı kart ikinci kez yok) uygular; `talvora_agent_brief` yalnız yedi İngilizce başlığı çıkarır ve `Get-CodexContext.ps1`'i kullanıcı olarak çalıştırır. TahtaPilot'ta yedisi de var; brief kuralları ve 1.4 kartını döndürüyor.
- Davranış kuralları (yorum yapmama, öneri ile danışma) kodla değil talimatla zorlanır — Classroom'da da böyle; denetim bunu yakalar. Eksikler kapatıldı: EXECUTION MANDATE 6b (kartın düzyazı kısmında yalnız gözlemlenemeyen seçimler serbest, "Doldurulan boşluklar" kaydı), 11 (sahiplik: kart metni, Claude kararları, yönetişim, ADR, AUDIT dokunulmaz; ajan kendi önerisini kapatamaz), 12 (sohbetteki kart dışı istek uygulanmaz, bulguya yazılır). `docs/AUDIT.md` (kullanıcı isteğiyle) öneri yanıtlama, uygulama yetkisi/sahiplik/kanıt dürüstlüğü denetimi ve D-kart devriyle güncellendi.
- **Push sorunu:** Talvora uzak işlemleri yalnız SSH ve github.com için kullanıcı oturumunda çalıştırır; `origin` `http://127.0.0.1:3000` iken ChatGPT'nin Gitea push'u LocalSystem olarak kimliksiz kalır. Talvora-MCP gibi SSH (`ssh://git@127.0.0.1:2222`, `id_ed25519_gitea`) kullanıcı oturumunda okuma ve `push --dry-run` ile doğrulandı. Uzak adresi değiştirme komutu Claude'un güvenlik izniyle engellendi → **Kullanıcı kuyruğu**.

### 2026-10-27 — ChatGPT + Talvora çalışma düzeni ve 1.4 kartı (Claude, kullanıcı kararı)
- Kullanıcı kararı: TahtaPilot, Talvora ve Classroom gibi çalışır — kodu ChatGPT (Talvora bağlantısı) veya Codex yazar; Claude karar verir, kart yazar, denetler. `AGENTS.md`'ye (kullanıcının açık isteğiyle) İngilizce yönetişim bölümleri eklendi: Language policy, PERMANENT USER-APPROVED AGENT PROMPT, WHO MUST FOLLOW THESE RULES (Talvora araç tablosu), EXECUTION MANDATE, DELIVERY EVIDENCE, REPORTING TO CLAUDE, QUEUE ADDITIONS, CONTINUE PROTOCOL, TOKEN ECONOMY. Eski DEVAM PROTOKOLÜ bunun içine taşındı; §6.17 (`talvora_user_run` = masaüstü kullanıcısı), §8 (`Card:` son satır), §10, §11 güncellendi.
- Yeni: `docs/PROPOSALS.md`, `docs/QUEUE-ADDITIONS.md`, `.talvora/work-contract.json`, `scripts/Get-CodexContext.ps1` (`talvora_agent_brief` bunu çalıştırır). `docs/CODEX-PROMPT.md` ChatGPT başlangıç metniyle yeniden yazıldı. Kanıt dosyaları (`.context7/verification.json`, `.talvora/awwwards-verification.json`) ilk kartta ajan tarafından gerçek doğrulamayla oluşturulur; Claude uydurma kanıt yazmadı.
- Doğrulama: `talvora_user_run` ile hızlı kapı `MSI\tayla` olarak geçti; `talvora_agent_brief` yeni başlıkları buluyor; bağlam betiği 1.4 kartını basıyor. `talvora_git_run` Gitea'ya erişiyor; GitHub `ls-remote` LocalSystem altında zaman aşımına uğradı → kural: GitHub yansısı başarısızsa ajan "Claude için bulgular"a yazar, Claude eşitler.
- ROADMAP 1.4 kartı tam uygulama kodlarıyla yeniden yazıldı. Sunucu kodu ve mevcut test değişiklikleri Claude tarafından geçici bir kopyada `go test -race ./internal/...` ile doğrulandı (imza, < 150 ms uyanma, beklerken DB bağlantısı tutulmaması). **Sıradaki ajan işi: 1.4.**

### 2026-10-27 — Kapı 0 geçti, Faz 1 açıldı (Claude, kullanıcı onayı)
- Kullanıcı Kapı 0'ı onayladı. `RESULTS.md` "Karar" işaretlendi, `faz-0-tamam` etiketi atıldı. Ajan kuyruğuna 1.4–1.14 sırayla açıldı; Kapı 1 engeli eklendi.
- ROADMAP 1.4'e D2'den taşınan B-4 notu (long-poll beklerken DB bağlantısı/işlemi tutulmaz) ve saha girdileri (MEB 503'ü geçici hata, sabit yol, yedek uca geçiş) eklendi.
- **Sıradaki ajan işi: 1.4 — Long-poll taşıyıcı.**

### 2026-10-27 — Dokunmatik kararı (ADR 0008) ve Kapı 0 değerlendirmesi (Claude, kullanıcı talimatı)
- Kullanıcı kararı: bu tahtada (Decenta `S24-RPLP-OPSC28-C`, ETAP 23.x) fare olarak gelen dokunuş; `trusted=true` olaylar, üstte/görünür sahne, geçen tutamaç ve `good` gözlemle birlikte kabul edilir. Kullanıcının açık isteğiyle `docs/adr/0008-etap-dokunus-fare-olarak.md` (Kabul edildi) yazıldı; ROADMAP 0.8 "Yapma", saha README'si ve RESULTS buna göre güncellendi. Saha uygulamasının kodu değişmedi.
- ROADMAP 0.4b, 0.6, 0.7b gerçek ETAP raporlarıyla `[x]`. `RESULTS.md`'ye Kapı 0 değerlendirmesi eklendi: ağ (workers.dev ile), pencere (ADR 0008), PDF (65 ms), `pnpm check` karşılandı; Faz 1'e taşınan riskler listelendi. **Kapı kararı kullanıcıya aittir; "Karar" kutusu işaretlenmedi, etiket atılmadı, Faz 1 açılmadı.**

### 2026-10-27 — İkinci ETAP raporu: MEB ağı geçti (Claude)
- Ağ teşhisli paketin okul raporu `tools/etap-spike/RESULTS.md`'ye işlendi. **Ağ testi geçti:** workers.dev üzerinden `/healthz` ve 10/25/55/90 sn long-poll'un tamamı, Tunnel üzerinden `/healthz`, 55/90 sn ve WebSocket geçti. Tunnel'da hold 10/25 ilk denemede MEB "Erişim Engeli" 503'ü aldı; eski `tahta.taylansoylu.tech/healthz` ve yeni hostun `/cdn-cgi/trace` yolu da engelli. Tunnel sayaçlarında 503 yok.
- Çıkarım: MEB filtresi ilk görülen URL'leri geçici olarak engelleyip sonra açıyor; workers.dev önceden açık. Ürün için sabit URL, 503'te geri çekilerek yeniden deneme ve yedek uca geçiş gerekir (RESULTS'ta).
- Teşhis aracı bu oturumu `ok` yazdı; uç bazında kesilme ve hold hatalarının yanıt kaynağı eksik — sonraki paket sürümünde düzeltilecek.
- Kapı 0 için kalan: dokunmatik kabul kuralı kararı (Açık sorular) ve kullanıcının Kapı 0 onayı.

### 2026-10-26 — Adım 0.3: workers.dev yedek girişi yayında (Claude, kullanıcı talimatı)
- Kullanıcı MEB engeline karşı yedek yolların tek saha oturumunda ölçülmesini istedi ve Worker yayınını açıkça onayladı (wrangler OAuth girişini kendisi onayladı; "bunu sen yap"). §6.18'e tek seferlik istisna; kural değişmedi.
- `infra/edge-forwarder` kodu değişmedi (mantıksız yönlendirici, §6.14); yalnız `TP_ORIGIN=https://tahtapilot.taylansoylu.tech`. Yayın: `tahtapilot-edge`, sürüm `dd869411-…`, `https://tahtapilot-edge.taylansoylu.workers.dev`. Not: belgelerdeki `pnpm --filter … deploy` pnpm'in yerleşik `deploy` komutuna gidiyordu; doğru biçim `pnpm --filter @tahtapilot/edge-forwarder run deploy` olarak düzeltildi.
- Doğrulama (geliştirici ağı): `/healthz` → `product=tahtapilot`; hold 10/25/55/90 ve WebSocket hem Tunnel hem workers.dev üzerinden geçti.
- `saha/targets.json` artık iki hedef içerir (ADR 0006 sırası: Tunnel, sonra workers.dev). `diagnose` ikinci hedefi değerlendirir: ana adres engelli + yedek çalışıyorsa `ok_via_fallback` (ana neden `primary` alanında); aksi halde `fallback=passed|failed`. Türkçe rapor satırı ana nedeni de gösterir. Go/TS testleri eklendi.
- Saha `.deb`: **8.385.002 bayt**, SHA-256 `2cf9d70fe73704586a603cd0bf2069c0eb09c6eb15c2f346f2d7df9441ca906b`; `package.test.ts` gerçek Debian 12 kurulum/X11/WebKit ve tam `pnpm check` → **Hepsi geçti.** Kullanıcıya e-postayla gönderildi.

### 2026-10-26 — İlk gerçek ETAP raporu ve ağ teşhisi (Claude, kullanıcı isteği)
- 0.8b'nin ilk iki raporu `tools/etap-spike/RESULTS.md`'ye işlendi. Ortam ve PDF geçti (19 geçiş, en uzun 65 ms). Pencere `physical_confirmation_needed`: dokunuşlar `pointer=mouse` olarak geldi. MEB ağı: DNS/TCP/TLS geçti (MEB `fatihca` TLS incelemesi), `/healthz` **HTTP 503**; tunnel sayaçlarına göre istek sunucuya ulaşmadı.
- Kullanıcı isteğiyle saha uygulamasına ağ teşhisi eklendi (`internal/fieldtests`): sağlık yanıtı 200 değilse yalnız izinli başlıklar (`Server`, `Via`, `Content-Type`, `CF-RAY` varlığı + colo) ve HTML başlığı kaydedilir; `source=cloudflare|intermediary`. Metin tek satır, en çok 80 karakter; IPv4/IPv6 `[ip]` olarak gizlenir, `/cdn-cgi/trace` gövdesinden yalnız `colo` alınır (istemci IP'si rapora girmez). `targets.json` yeni `compare` alanı (en çok 4; yalnız HTTPS `/healthz` veya `/cdn-cgi/trace`) ürün hedefi başarısız olsa da bir kez GET ile ölçülür. Önce kırmızı Go testleri (503 kaynağı, IP sızmaması, compare doğrulaması), sonra kod.
- Kullanıcının "tekrar tekrar test etmek istemiyorum" isteğiyle teşhis tek oturumluk hale getirildi: DNS'in Cloudflare aralığında olup olmadığı (yalnız sınıf), proxy varlığı (ortam değişkeni + Cinnamon/GNOME modu; adres yok), `/healthz` için üç istemci biçimi (Go HTTP/1.1, tarayıcı UA HTTP/1.1, tarayıcı UA HTTP/2) ve 20 sn sonra tek tekrar; geçen ilk biçimle long-poll/WebSocket. Go `diagnose` tek teşhis kodu üretir; Sahne raporu ve test kartı bunu `strings.fieldTests.diagnosis` Türkçe metniyle gösterir. Testler: UA geri dönüşü + hold, tekrar sayısı, Cloudflare aralıkları, 8 teşhis olgusu, rapor satırı. Geliştirici ağında gerçek ölçüm: teşhis `ok`, tüm hold'lar ve WebSocket geçti. Yeni saha `.deb`: **8.383.588 bayt**, SHA-256 `053c0ceb267fa17ed53c2ac5343c68fff9760d94d65050e88030ddc94b16cf3b`; `package.test.ts` gerçek Debian 12 kurulum/X11/WebKit testi ve tam `pnpm check` → **Hepsi geçti.** Kullanıcıya e-postayla gönderildi; 0.8b'nin ağ kısmı bu paketle tek oturumda yeniden ölçülecek.
- workers.dev karşılaştırması eklenmedi: hesapta Worker yok ve 0.3 yayını kullanıcı/ayrı onay işidir.
- **Açık:** dokunmatik kabul kuralının bu donanımda (fare olarak iletilen dokunuş) nasıl değerlendirileceği kullanıcı kararıdır.

### 2026-10-26 — Adım 0.2: sunucu Cloudflare Tunnel arkasında yayında (Claude, kullanıcı istisnası)
- **Kural istisnası:** Kullanıcı sohbette AGENTS §6.18 / ROADMAP 0.2 "Yapma" maddesine **bu seferlik** istisna verdi ("sunucuyu VPS'e kur, tahtapilot.taylansoylu.tech ile Cloudflare Tunnel'a ekle … sahin-sevin servisine dokunma"). Kural değişmedi; sonraki altyapı işleri yine kullanıcıya aittir.
- VPS: `tahtapilot` sistem kullanıcısı, `/usr/local/bin/tahtapilot-server` (CGO'suz linux/amd64, `main@869eac6`), repodaki `tahtapilot-server.service`, `/etc/tahtapilot/server.env` (0640 root:tahtapilot; `TP_PUBLIC_URL=https://tahtapilot.taylansoylu.tech`, `TP_ACTIVATION_CODE` boş → yeni tahta kaydı kapalı). Sunucu yalnız `127.0.0.1:8080`'de dinler; `TP_WEB_DIR` (Kumanda) kurulmadı.
- Cloudflare: ayrı Named Tunnel `tahtapilot` (`326ba946-…`), CNAME `tahtapilot.taylansoylu.tech`, `/etc/cloudflared/tahtapilot/config.yml` (keepAlive 120 sn) ve `tahtapilot-tunnel.service`. `sahin-sevin-*` ve `classroom-*` servis/config dosyalarına dokunulmadı; sonrasında hepsi `active`, `tahta.taylansoylu.tech/healthz` aynı yanıtı veriyor.
- Dışarıdan doğrulama: `/healthz` → `ok:true, product=tahtapilot`; `/v1/probe/hold?s=25` → 200, 25,37 sn; `s=90` → 200, 90,45 sn (geliştirici ağı; MEB ölçümü değildir).
- Sunucu açık anahtarı VPS'te `server_key.json` tohumundan yalnız açık anahtar türetilerek alındı (tohum makineden çıkmadı) ve `packaging/server-pubkey.txt` güncellendi. `saha/targets.json` artık yalnız yeni adresi içerir (`candidateOnly=false`).
- Saha `.deb` yeniden üretildi: **8.257.464 bayt**, SHA-256 `2536d273db2642e57cc7659cde56380ee3d117ca8393fdac76e758db4b8e4dca`. Paket içi `board.env` anahtarı ve `targets.json` kontrol edildi; `package.test.ts` gerçek Debian 12 kurulum/X11/WebKit testi geçti; tam `pnpm check` → **Hepsi geçti.** Not: `board.env` içindeki `TP_SERVER_URLS` hâlâ şablon değeridir (tahta hizmeti bu pakette çalışmaz; 1.12 paketleyicisinde ele alınır).

### 2026-10-17 — D4 tamamlandı: paketle dağıtılan sunucu açık anahtarı (Codex)
- Kullanıcının D4 kararı ve korumalı dosya izni kapsamında kabul edilmiş ADR 0007 yazıldı; ADR 0006 madde 3'e yalnız güven kaynağı açıklaması eklendi. `TP_SERVER_PUBKEY` varsayılanı yoktur; kanonik base64url, padding'siz 32 bayt anahtar zorunludur. `LoadBoard` ve doğrudan `Enroll` eksik/bozuk değerde ağ veya kimlik/kayıt yazımı öncesinde yapılandırma hatası verir; `TP_DEV` istisnası yoktur.
- Yeni ve yerel kayıtların `serverPublicKey` değeri ham baytlarda `subtle.ConstantTimeCompare` ile paket anahtarına eşit olmalıdır. Yanlış anahtarda `server_key.json` oluşturulmaz veya üzerine yazılmaz; aynı kimlik korunur ve otomatik yeniden kayıt/anahtar değiştirme yapılmaz. Sunucu anahtarı kontrolü boardId kontrolünden önce yapılır: iki alan birden yanlış olduğunda da kalıcı anahtar hatası maskelenmez. Doğru kayıtla çevrimdışı açılış/aktivasyon kodunu kullanmadan devam korunur.
- Önce kırmızı testler: eksik/bozuk config, yanlış sunucu anahtarının kabulü ve çevrimdışı kaydın beklenen anahtarı ezmesi; birleşik boardId+anahtar kalıcılığı da önce kırmızıydı. Sonra doğru anahtarla kayıt, yanlış anahtarda dosya yok/değişmez, doğrudan çağrıda ağ/disk yok ve geliştirme modu dahil regresyonlar geçti. `go test -race ./internal/config ./internal/board/ -count=1` temiz. CGO'suz Linux vet/daemon derlemesi, ağsız `debian:12-slim` içinde uid 65534 ile config ve tahta testleri geçti.
- `packaging/server-pubkey.txt` yalnız bir açık geliştirme anahtarı ve **GELİŞTİRME** açıklaması içerir; özel anahtar yazılmadı. `server-key.mjs` bunu doğrular ve şablona otomatik gömer; Tauri `beforeBundleCommand` ve Debian dosya eşlemesi `/etc/tahtapilot/board.env` üretir. Saha derleyicisi daha başta girdiyi doğrular. Eksik/boş/bozuk/çoklu/kanonik olmayan girdi, çift şablon alanı ve gerçek paketleme kancasının başarısız çıkışı dahil **11/11 Node testi PASS**. Son ürünün 1.12 paketleyicisi uygulanmadı.
- Gerçek Debian 12 amd64 Tauri saha `.deb` üretildi. Temiz kurulum testi paket içindeki anahtarı kaynakla karşılaştırdı; gerçek yetkisiz X11/WebKit, 20 PDF sayfası/19 geçiş ve tek otomatik rapor akışı **PASS (13,77 sn)**. Gömülü ortam dosyası `root:root`/0644. İki paket testinin strict TypeScript kontrolü temiz. Güncellenen tek saha paketi **8.257.852 bayt**, SHA-256 `a157b2312244f78b2d6c3804e40f6586cfc94537e206c6dfa0adb37c681a94e1`; kullanıcı çıktısındaki tek `.deb` güncellendi. Bu geliştirme/kurulum kanıtıdır, gerçek ETAP/MEB kabulü değildir.
- SECURITY, PROTOCOL, ARCHITECTURE, paketleme README'si ve ROADMAP güncellendi. Son kodla tam `pnpm check` (cargo dahil) → **Hepsi geçti.** TLS/sistem CA, HTTP alanları/fixture'lar, DB şeması, bağımlılık/lock dosyaları ve glib risk notu değiştirilmedi. Altyapıda yazma/dağıtım yapılmadı.
- **Sıradaki durum: Kapı 0 bekleniyor.** D1–D4 bitti; 1.4 açılmadı. Kullanıcı kuyruğu: bağımsız sunucu/Tunnel/Worker yayını + gerçek açık anahtarın salt okunur doğrulanması (0.2/0.3), tek uygulamanın gerçek 0.8b saha raporu, ardından Kapı 0 kararı. D2'nin ileri tarihli tekrar sınırı Açık sorular'da kalır.

### 2026-10-17 — D3 tamamlandı: denetim aracının exit sahte pozitifi düzeltildi (Codex)
- Denetim raporunun B-5 iznine uygun olarak korumalı `scripts/audit.mjs` dosyasında **yalnız 81. satır** değiştirildi: `xit` ve `xdescribe` desenlerinin başına kelime sınırı `\b` eklendi. Diğer desenler, koruma ve raporlama davranışı değiştirilmedi; diff **1 eklenen / 1 silinen satır**.
- Önce kırmızı test: proje dışında oluşturulan geçici Git deposunda gerçek betik çalıştırıldı; `process.exit(2)` ve önekli tanımlayıcılar yanlışlıkla §6.7 bulgusu üretti. Düzeltmeden sonra **6/6 olgu PASS**: `process.exit(2)` ve `myxit`/`myxdescribe` bulgu üretmez; `xit`, `xdescribe`, `it.skip`, `t.Skip` bulgu üretir. Kaynak örnekleri yürütülmedi; denetim raporları incelendi. Geçici Git deposu, kaynak örnekleri ve raporları testin `finally` temizliğiyle silindi; ana depoda geçici dosya/commit oluşturulmadı.
- `node --check scripts/audit.mjs` temiz. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.** ROADMAP ve STATUS güncellendi. Yeni bağımlılık, runtime davranışı, saha uygulaması veya altyapı değişikliği yok; diğer korumalı dosyalar/Cargo.lock/glib risk notu aynı.
- **Sıradaki ajan işi: D4 — sunucu açık anahtarını pakete sabitleme.** Kapı 0, kullanıcı saha kuyruğu ve D2'nin ileri tarihli imza açık sorusu değişmedi.

### 2026-10-17 — D2: min-heap ve açılış zamanı eşiği tamamlandı (Codex)
- Önce kırmızı: `TestBoardReplayRejectedAfterRestart`, sunucu yeniden açıldıktan sonra daha önce kabul edilmiş aynı imzanın yine 501 ile işleyiciye geçtiğini gösterdi. Test hem 1 sn hem aynı Unix saniyesindeki 500 ms yeniden başlatmayı kapsar. `Server.New` başlangıç anını bir kez alır; `rememberRequest` doğrulanmış imza zamanını bu anla saniye altı hassasiyetinde karşılaştırır. Eski damga 401'dir, `last_seen_at` ve önbellek değişmez; açılışa eşit/yeni geçerli damgayla yeniden imza kabul edilir ve onun tekrarı reddedilir.
- `authcache.go` artık harita + min-heap kullanır: yalnız son kullanma zamanı geçmiş kökler çıkarılır; sıra dışı tamamlanan zaman örnekleri doğru ele alınır. Her yeni kayıt için O(log n), her süre sonu için bir kez O(log n), yinelenen/dolu kontrol için temizlik dışında O(1). Mutex atomikliği, 6 dk **son an dahil**, 16.384 canlı kayıt ve dolulukta 503 korunur; canlı kayıt atılmaz ve tekrar ömrü uzatılmaz. IP hız sınırı değiştirilmedi.
- Testler: doluluk/503/canlı kaydı koruma, eşzamanlı tek kabul, ±180/181 sn, kanonik tekrar anahtarı, sırasız süre sonu, tam 6 dk ve +1 ns sınırı, yeniden başlatma sonrası eski ret/yeni kabul. Ortak auth test ortamı, ±180 sn kuralını açılıştan bağımsız doğrulamak için önce 3 dk çalışmış sunucu olarak kurulur; doluluk testi önbelleği doğrudan harita yazarak değil gerçek ekleme yoluyla doldurur. Mevcut testler kaldırılmadı/atlanmadı.
- Yerel benchmark (HTTP/DB hariç, tek örnek): 16.384 canlı kayıtta yinelenen kontrol **206.701 ns → yaklaşık 36–37 ns**; bir süre sonu + bir ekleme yaklaşık **857 ns**. Bu ölçüm uçtan uca servis süresi/SLA değildir. `go test -race ./internal/server/ -count=1` temiz. CGO'suz Linux vet/gerçek sunucu derlemesi geçti; ağsız temiz `debian:12-slim` içinde uid 65534 ile tüm sunucu testleri PASS. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- SECURITY §3, ROADMAP ve bu durum kaydı güncellendi. İstenen açılış eşiği, önceden kabul edilmiş **ileri tarihli** bir isteğin damgası yeni açılıştan sonraysa onu ayırt edemez; saat geri alma da benzer sınırlamadır. Tam yeniden başlatma koruması iddia edilmedi; kalıcı replay/örnek kimliği seçimi Açık sorular'a kaydedildi. Protokol alanı, DB şeması, bağımlılık, altyapı ve saha uygulaması değişmedi; korumalı dosyalar/Cargo.lock/glib risk notu aynı.
- **Sıradaki ajan işi: D3 — `audit.mjs` test atlama desenindeki sahte pozitif.** D4, Kapı 0 ve kullanıcı saha kuyruğu açık.

### 2026-10-17 — D1 tamamlandı: kayıt kesintisinde hizmet ve IPC açık kalır (Codex)
- İlk kırmızı test kapalı sunucuda `Run`'ın yaklaşık 20 ms içinde hata verip çıktığını gösterdi. `daemon.go` artık IPC dinlemeye başladıktan sonra kayıt dener; ağ/geçici kayıt hatasında süreç kapanmaz. Üstel taban bekleme 1/2/4/8/16/32/60 saniye, jitter ±%20; iptal hem ağda hem beklemede temizdir. systemd `Restart`/`StartLimit*` değiştirilmedi.
- `enroll.go` yapılandırma hatalarını (geçersiz URL/ad/kod, bozuk/uyuşmayan yerel kayıt/kimlik) geçici ağ/disk I/O hatalarından ayırır. Kayıt denemesinde uç noktalar yeniden yoklanır; kalıcı kimlik korunur. Sunucunun yanlış aktivasyon yanıtı HTTP 401 ve istenen HTTP 403 için tek açık hata logu verilir, tekrar denenmeden IPC açık tutularak iptal/yeniden başlatma beklenir. Sunucu yanıt gövdesi/kod loglanmaz.
- D1'deki kayıtsız durum şartı için `ipc.go` dar kapsamda güncellendi: dinleme bildirimi, `welcome.enrollment=unregistered|registered`, tamamlanan kaydın mevcut bağlantıya bildirimi ve iptalde bağlı soketlerin kapatılması. Üretim peer politikası gevşetilmedi; `AllowAnyForDev` yalnız testlerde `TP_DEV` ile kullanıldı. Tema/snapshot/taşıyıcı gibi 1.4–1.6 işleri eklenmedi. ARCHITECTURE, PROTOCOL ve ROADMAP güncellendi.
- Testler: kapalı sunucuda en az üç deneme sonrası sonradan açılan sunucuya kayıt; kayıt öncesi gerçek Unix soketi ve bekleyen ilk sağlık isteğinde IPC; aynı anahtarla yedek uçtan toparlanma; 401/403'te tek deneme/log ve kayıtsız IPC; yapılandırmada ağsız hata; üstel sınır/jitter; ağ/bekleme/açık bağlantıda <1 sn iptal. `go test -race ./internal/board/ -count=1` geçti. CGO'suz Linux vet/gerçek daemon derlemesi temiz; ağsız `debian:12-slim` içinde uid 65534 ile tahta testlerinin tamamı PASS. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- **Sıradaki ajan işi: D2 — replay önbelleği ve yeniden başlatma sonrası replay reddi.** D3/D4 açık; Kapı 0 ve kullanıcı kuyruğu değişmedi. Yeni bağımlılık/port/saha paketi eklenmedi; korumalı dosyalar, Cargo.lock ve kabul edilmiş glib risk notu değiştirilmedi. Altyapıda değişiklik yapılmadı.

### 2026-10-17 — Denetim 2026-10-17-03 (Claude): DÜZELTME GEREKLİ
- Aralık audit/2026-10-17-02..6e6a1be, 8 commit. Kural ihlali yok; 2 açık soru. Bulgular: B-1 YÜKSEK (daemon kayıt hatasında çıkıyor), B-2 YÜKSEK tasarım (TOFU sunucu anahtarı, kullanıcı kararı), B-3 DÜŞÜK (replay önbelleği), B-5 ORTA (audit.mjs sahte pozitif). Düzeltme fazı: D1–D3 Ajan kuyruğunda, D4 kararda. Rapor: `docs/audits/2026-10-17-03.md`.
- Kullanıcı kararları: D4 açıldı (sunucu anahtarı pakette); 0.8 kullanıcı isteği olarak onaylandı → AGENTS §6.19 "saha testleri tek tık"; AGENTS §6.18 "altyapı yalnız okunur" eklendi.

### 2026-10-17 — Adım 1.3 tamamlandı: tahta kayıt istemcisi (Codex)
- `internal/board/enroll.go`: ilk ağ kayıt isteğinden önce `identity.LoadOrCreate` kimliği kalıcı yazar. Mevcut ortak HTTP kayıt tipleriyle POST yapılır; yalnız 200 + JSON + geçerli ve yerel açık anahtarın SHA-256 özetiyle eşleşen `boardId` kabul edilir. `boardId` ve sunucu açık anahtarı `TP_STATE_DIR/server_key.json` içine mevcut atomik dosya yardımcısıyla 0600 yazıldıktan sonra başarı döner. Kod/özel anahtar bu kayıtta yoktur.
- Geçerli kayıt yeniden açılışta, ağ veya aktivasyon kodu olmadan yüklenir ve enroll POST atlanır. Bozuk/uyuşmayan/aşırı büyük kayıt, kayıp/bozuk yerel kimlik ve Linux'ta yanlış izin veya symlink otomatik yenilenmez. Yanıt kaybı ve disk yazma hatası tamamlanmış kayıt sayılmaz; tekrar aynı kalıcı kimlikle yapılır. Sunucu hata gövdesi hata/log metnine alınmaz; kodu geri yansıtan 401 yanıtı da sızmaz.
- `Daemon.Run` kayıt tamamlanınca IPC'yi başlatır; yalnız kısaltılmış kimlik loglanır. Hizmetin ikinci açılışı yeniden enroll etmez. Kayıt sırasında normal iptal temiz çıkıştır; IPC başladıktan sonra kapanışta döngünün bitmesi beklenir. Long-poll/lease/davet/telefon işlevi uygulanmadı.
- Kayıt öncesi adres seçicisindeki HTTP 200 yanlış-pozitifliği testle yakalanıp düzeltildi: artık en çok 4096 bayt sağlık yanıtında `ok:true` + `product=tahtapilot` zorunlu. Başka uygulamaya aktivasyon POST'u gönderilmez. Sağlık/kayıt isteği yönlendirme izlemez; verilen istemci kopyalanır ve çağıranın ayarı değiştirilmez. Userinfo/yol/query/fragment içeren adres ve loopback dışı HTTP reddedilir. Sistem TLS güveni korunur; güvenilmeyen self-signed test sertifikası kabul edilmez. Uç nokta önceliği veya `TP_POLL_HOLD` değişmedi.
- Önce kırmızı testler, sonra kod: ilk kayıt/çevrimdışı yeniden açılış; sunucu kaydı alıp bağlantıyı kapattıktan sonra aynı anahtarla tekrar; yerel yazma hatası; yanlış/bozuk kimlik-kayıt; 401/429/503, bozuk/ek alanlı/büyük/yanlış türde yanıt; deadline; yönlendirme ve kod gizliliği; daemon iki açılış/normal iptal. Sağlık ürünü ve redirect regresyonları da önce kırmızıydı. `pnpm check --fast` geçti; tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` ve gerçek `tahtapilotd` derlemesi temiz. Aynı ayarlarla derlenen tahta test binary'si ağsız temiz `debian:12-slim` container'ında uid 65534 ile **19 ana / 28 alt test PASS**; Linux dosya izinleri/symlink kontrolleri dahil. Bu geliştirici kanıtıdır; ETAP/MEB saha kabulü değildir. Yeni bağımlılık, port veya ayrı saha uygulaması eklenmedi; mevcut HTTP sözleşmesi/fixture'lar ve korumalı dosyalar/Cargo.lock/glib risk notu değişmedi.
- **Sıradaki durum: Kapı 0 bekleniyor.** Kapı öncesinde izinli 1.1–1.3 bitti; 1.4 ve sonrası açılmadı. Kullanıcı kuyruğu: bağımsız sunucu/Tunnel/Worker yayını (0.2/0.3), mevcut tek saha uygulamasının oluşturduğu tek 0.8b raporu, ardından Kapı 0 kararı. Kullanıcıya yeni ayar/komut/test paketi verilmedi.

### 2026-10-17 — Adım 1.2 tamamlandı: tahta kaydı ve imza doğrulama (Codex)
- `POST /v1/board/enroll`: ortak JSON sözleşmesine göre aktivasyon kodu/açık anahtar/ad; kodun SHA-256 özetleri sabit-zaman karşılaştırılır. Kayıt SQLite'a yazıldıktan sonra `boardId` ve sunucu açık anahtarı döner. Aynı açık anahtarla yeniden deneme/yeniden başlatma aynı kimliği ve sunucu anahtarını korur; önceki ad/kayıt zamanı değişmez. Kod veya özel anahtar yanıtlanmaz/loglanmaz. Boş `TP_ACTIVATION_CODE` yeni kaydı kapatır; örnek env dosyası boş bırakıldı.
- `server.New` artık DB ve anahtarı açar, hata döndürür; main başarıdan sonra HTTP'yi başlatır ve kapanışta DB'yi kapatır. Sunucu anahtarı `TP_DB` yanındaki `server_key.json` içinde 0600; fsync edilmiş geçici dosya hard link ile mevcut anahtarın üzerine yazmadan yayımlanır. Eşzamanlı 8 açılış aynı anahtarı aldı. Bozuk anahtar, sembolik bağ ve Linux'ta hatalı izinler reddedilir.
- `invite`, `poll`, `events` uçları `internal/reqsign.Verify` ile korunur. Metot, escape edilmiş yol + ham query ve gövde baytları doğrulanır; sonraki işleyici gövdeyi ve kayıtlı tahta bağlamını alır. İmzasız/yanlış/±181 sn/tekrar 401; ±180 sn kabul edilir. Hatalı istek `last_seen_at` veya replay kaydı oluşturmaz. İşleyiciler geçerli imzadan sonra halen 501; long-poll/davet/telefon özelliği eklenmedi.
- Replay anahtarı `(board, sayısal TIME, ham imza)`; saat yazımı ve base64 padding-bit takma gösterimleri denetimi aşamaz. Mutex ile eşzamanlı 16 aynı isteğin yalnız biri geçti. 6 dakika son an dahil tutulur; 16.384 canlı kayıtta eskisini düşürmek yerine 503. Kayıt denemesi `CF-Connecting-IP` başına 5/dk; IPv4-mapped IPv6 normalize edilir, XFF/RemoteAddr kullanılmaz, eksik/bozuk CF başlığı ortak kova. IP yalnız geçici hash anahtarıdır; 4096 canlı kova sınırı vardır.
- Önce sözleşme ve kırmızı testler, sonra kod: `contracts/schema/enrollment.schema.json`, ortak 10 kabul/ret örneği, Go + TS tipleri/parser'ları. TS ayrıca prototipten devralınan alanları reddeder (regresyon önce kırmızı, sonra yeşil). Mevcut intent/state zarfı ve korumalı invalid fixture'lar değiştirilmedi; ortak HTTP örnekleri iki dilde ayrı test edilir. PROTOCOL/SECURITY/ARCHITECTURE ve sözleşme belgesi güncellendi.
- Windows sunucu testleri **17 ana / 18 alt test**; CGO'suz Linux/amd64 gerçek test binary'si ağsız temiz `debian:12-slim` container'ında uid 65534 ile **18 ana / 20 alt test PASS** (ek Linux izin/symlink kontrolleri dahil). HTTP üzerinden kayıt, yeniden başlatma, gövde/query değişikliği, gövde sınırları, hız sınırı/pencere sıfırlama, cache doluluğu/TTL ve anahtar gizliliği kapsanır. TS protokol paketi **31 test** geçti. `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` ve gerçek sunucu derlemesi temiz. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- Geliştirici testidir; VPS/Cloudflare/ETAP değişikliği yapılmadı. Yeni runtime bağımlılığı, port veya saha paketi eklenmedi. Korumalı dosyalar, Cargo.lock ve kabul edilmiş glib risk notu değişmedi. **Sıradaki ajan işi 1.3 — tahta enroll istemcisi**; Faz 0/Kapı 0 ve tek uygulamanın 0.8b saha raporu halen açık.

### 2026-10-17 — Adım 1.1 tamamlandı: sunucu veri katmanı (Codex)
- `internal/server/store/`: `Open(ctx, path)` kalıcı SQLite dosyasını açar, üst dizin/dosyayı oluşturur, WAL modunu doğrular ve gömülü `0001_init.sql` şemasını kurar. Şema yalnız ROADMAP'teki `boards`, `devices`, `invites`, `pairings`, `leases`, `queue` tablolarıdır. Öğrenci/IP/materyal içeriği kolonu ve ORM yoktur. HTTP uçlarına bağlama sonraki adımdadır.
- Tek bağlantılı havuz; her fiziksel bağlantıda foreign key, 5 sn busy timeout ve `synchronous=FULL`. Lease cihazı aynı tahtaya ait olmak zorundadır, tahta başına tek etkin lease ve tahta başına benzersiz pozitif kuyruk sırası DB tarafından korunur. Biten lease yeni lease'i engellemez.
- Sıralı/boşluksuz migration dosyaları ile `PRAGMA user_version` tek transaction'dadır. Yeniden çalıştırma no-op; bozuk migration veri/şema/sürüm değişikliğini geri alır, yeni sürümlü veritabanını eski kod açmaz. `ARCHITECTURE.md` veri katmanı davranışını ve kullanımını açıklar.
- İzinli `modernc.org/sqlite` **v1.60.1** ve sürücünün kendi `modernc.org/libc` **v1.77.1** bağımlılığı kilitlendi. Sürücünün minimum gereksinimi nedeniyle `go.mod` / README Go **1.26+** oldu; yerel Go 1.27.1 ile doğrulandı. `go.sum` eklendi; başka doğrudan runtime paketi yok.
- Önce test: `Open` yokken kırmızı. `go test -v ./internal/server/store` → **8 ana test / 15 alt test geçti**: boş DB ve tam kolon listesi, yeniden açılışta altı tablonun verileri + aynı şema sürümü, ilişki/tek lease/tahta başına sıra kuralları, yenilenen bağlantı ayarları, hatalı yol/bozuk DB/iptal, migration sırası/no-op/rollback/yeni DB sürümünü reddetme.
- `CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go vet ./...` temiz; aynı ayarlarla derlenen gerçek test binary'si ağsız temiz `debian:12-slim` container'ında **uid 65534** ile çalıştırıldı: aynı **8 ana / 15 alt test PASS**. Geliştirici testidir; ETAP saha kanıtı değildir. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.** Korumalı dosyalar ve Cargo.lock değişmedi.
- **Sıradaki ajan işi 1.2 — tahta kaydı ve imza doğrulama**. Faz 0/Kapı 0 açık; tek uygulamadaki 0.8b saha raporu ve bağımsız sunucu yayını bekleniyor.

### 2026-10-17 — Kullanıcı önceliği 0.8: tek ayarsız saha uygulaması tamamlandı (Codex)
- Kullanıcının talimatı kalıcı standart yapıldı: tek uygulama/kurulum, test düğmeleri, gömülü örnek/hedefler, otomatik ortam ve tek rapor; sonraki saha testleri de aynı merkeze eklenir. STATUS + CONVENTIONS + ROADMAP güncellendi. Eski ayrı paket/terminal/örnek PDF/elle tablo akışları saha belgelerinden kaldırıldı; önceki Günlük kayıtları tarihçe olarak korundu.
- Sahne'nin yalnız saha derlemesinde **TahtaPilot Saha Testleri** merkezi açılır. Ortam ve ağ ölçümü aynı `.deb` içindeki CGO'suz Linux/amd64 `tp-netprobe` yardımcısı ile; pencere/dokunmatik gerçek stage/handle pencereleriyle; PDF paketteki standart 20 sayfalık metin/görsel örnek ve yerel pdf.js worker ile yapılır. Normal üretim derlemesi saha/PDF modüllerini içermez. İş mantığı Go/TS'de; Rust yalnız sabit yardımcı, pencere ve dosya erişimi köprüsüdür. Yeni bağımlılık/port/sürekli hizmet eklenmedi.
- Her sonuç aynı Markdown + yapılandırılmış JSON raporuna girer; yerel kullanıcı yetkisiyle Masaüstü'ne otomatik kaydedilir. XDG Masaüstü ayarı yoksa `home/Desktop` kendiliğinden oluşturulur. Yeniden açılışta yarım test başarı sayılmaz. Fare/eksik pencere boyutu/eksik gözlem dokunmatik kabulü sayılmaz. Fiziksel adımlar uygulama içindeki düğmelerle kaydedilir; kullanıcı belge düzenlemez.
- Talvora ile Hostinger VPS ve mevcut Cloudflare kaydı okundu (VPS'te değişiklik/SSH yapılmadı). `https://tahta.taylansoylu.tech/healthz` canlı yanıtı `service=sahin-sevin-tahta`; yeni Go servisinin `product=tahtapilot` kimliği değil. Gerçek Go ölçümü de HTTP 200 + `wrong_product` verdi. Bu yalnız aday teşhisidir; başka proje backend bağımlılığı yapılmadı, yanlış serviste hold/WS denenmez. Doğrulanmış workers.dev yedeği bulunamadı. Gerçek sunucu yayını ve Kapı 0 ağ kabulü halen açık; öğretmenden ayar istenmez.
- Önce kırmızı testler, sonra uygulama: Sahne **8/8 test**, yeni Go alanı ve TLS/HTTP1 regresyonu temiz. Üç gerçek Vite derlemesi normal/spike/saha ayrımını ve gömülü worker/font/CMap/decoder SHA-256 eşleşmesini doğrular. Gerçek PDF parse testi 20 sayfa ve sayfa numarasını kontrol eder; pencere kanıtı, yarım raporu geri yükleme ve GTK ilk açılış sırası kapsanır. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.** Ek saha özelliği `cargo check --features field-tests` ve paket testinin strict TypeScript kontrolü geçti.
- Gerçek Linux açılışında bulunan iki hata düzeltildi: gizli/henüz gerçekleşmemiş GTK penceresinde input shape değiştirmek Tao panic üretiyordu; pencere önce gösterilip ardından girdi ayarı uygulanır, gizliyken API çağrılmaz. Go DefaultTransport klonu ALPN'de h2 bırakıp HTTP1 parser'ına HTTP2 çerçevesi getiriyordu; sistem güveni korunarak açık HTTP1 ALPN kullanılır. İki davranışın da regresyon testi var.
- `pnpm exec vitest run tools/etap-spike/saha/package.test.ts` → **1/1 gerçek paket entegrasyonu geçti (7,13 sn; önbellekli imaj)**. Temiz Debian 12 tabanında kurulum/`ldd`, uygulama menü kaydı, yetkisiz ve Masaüstü ayarı/klasörü olmayan kullanıcıda gerçek Tauri → Go → WebKit → tek dosya akışı doğrulandı. Üç pencere anlık görüntüsü, 20 sayfa/19 geçiş, rapordaki PDF SHA-256 alanı ve `purpose=developer-selftest` doğrulandı. Son Xvfb örneğinde en uzun geçiş **114 ms**; fiziksel pencere/dokunmatik sonucu bilerek üretilmedi. Bu geliştirici kanıtıdır, ETAP kabulü değildir.
- Tek `.deb`: **8.257.056 bayt**, SHA-256 `b31c14dabccdecab78a5457a1f0999b614214f84fba1ccdbffcab400dbef58b2`. Binary/checksum/derleme bilgisi ve gerçek kurulum/GUI/rapor kanıtları `tools/etap-spike/dist/field-app/` içinde Git dışında. Kullanıcıya tek indirilebilir uygulama olarak teslim edilir. Tarayıcıda dört kart, tek başlatma/rapor akışı, **0 düzenlenebilir ayar alanı** ve temiz konsol doğrulandı.
- **Sıradaki ajan işi 1.1 — sunucu veri katmanı** (Kapı 0 beklerken izinli). Kullanıcı tarafında tek 0.8b oturumu: uygulamayı aç, test düğmelerini kullan, oluşan tek raporu gönder. 0.4b/0.6/0.7b ve Kapı 0 gerçek saha kanıtını bekliyor. Korumalı dosyalar, kabul edilmiş glib risk satırı ve Cargo.lock değiştirilmedi.

### 2026-10-17 — Adım 0.7a tamamlandı (Codex)
- `tools/etap-spike/pdf/`: yerel PDF seçimi, sıralı canvas çizimi, önceki/sonraki, 20 sayfalık toplu ölçüm ve rapor indirme. İlk çizim dışlanır; 1→2 … 19→20 geçişleri sayfa isteğinden canvas render + sonraki boyama fırsatına kadar ölçülür. Her geçiş için sınır kesin olarak `< 300 ms`; başarısız/üst üste çizim ölçüme girmez.
- Sahne geliştirme menüsü mevcut stage penceresini açar; kapatınca önceki sahne/girdi davranışı geri gelir. PDF adaptörü `apps/sahne/src/dev/` içinde; protokole niyet veya ürün içerik özelliği eklenmedi. Faz 0 denemesi için `pdfjs-dist` 6.4.299 yalnız Sahne bağımlılıklarına kilitlendi. Normal üretim çıktısında PDF modülü/worker/kaynaklar yok; `VITE_ETAP_SPIKE=1` deneme paketi üretir.
- Legacy PDF.js ve aynı sürüm worker; CMap, standart font, decoder ve lisanslar yerel pakette. CSP değiştirilmedi; Wasm / OffscreenCanvas kapalı. Türkçe deneme metinleri `packages/theme/src/strings.ts` içinde, 32 px tahta metni ve en az 64 px dokunma hedefleriyle. Rapor PDF adı/içeriğini içermez.
- Önce test: `probe.ts` yokken test kırmızıydı. Sonra Sahne testleri **4/4 geçti**: ilk çizimi dışlama, kesin süre sınırı, hata sonrası yeniden deneme, eşzamanlı çizim kilidi/sayfa sınırları; iki gerçek Vite derlemesinde normal çıktının ayrılması ve tüm yerel kaynakların SHA-256 eşleşmesi. Tam `pnpm check` (cargo dahil) → **Hepsi geçti.**
- Paketlenmiş üretim çıktısı Tauri CSP'siyle Chromium'da doğrulandı: yerel 20 sayfalık hafif fixture, önceki/sonraki, 19 geçiş, rapor indirme, bozuk PDF'den toparlanma, üç sayfalık PDF'de toplu ölçümün kapanması ve çizim sırasında çıkış. Son 1920×1080 ölçümde, yüklü PDF ile tarayıcı bağlantısı kapatılarak 19 geçiş tamamlandı; en uzun/p95 **51,0 ms**. Geçerli PDF akışında konsol hatası yok. Bu masaüstü/önceden yüklenmiş fixture kanıtıdır; gerçek ETAP veya soğuk çevrimdışı açılış kabulü değildir.
- Deneme menüsü açık Debian 12 amd64 `.deb` üretildi: **5.189.294 bayt**, SHA-256 `6581fd5eb87ea4c4c0a60f0c75bd09a17067f235d2ee2ee2a8886ba3ef30e82b` (bağımsız `Get-FileHash` ile eşleşti). Ayrı temiz `debian:12-slim` container'ında checksum, `apt install`, paket durumu, `ldd` ve binary içindeki güncel PDF chunk/worker/font yolları doğrulandı: `PDF_SPIKE_CLEAN_INSTALL_AND_EMBEDDED_ASSETS_OK`. İlk ek font kontrolünde eski `FoxitSans.pfb` adı arandı; v6'nın gerçek `LiberationSans-Regular.ttf` yolu ile bütün kurulum kontrolü yeniden çalıştırılıp geçti.
- Binary, checksum, `build-info.txt`, derleme ve kurulum günlükleri Git dışında `tools/etap-spike/dist/pdf-sahne/` içinde. Saha kartı, yeniden kurulum (`--reinstall`) ve internet kapalı ölçüm adımları `pdf/README.md` ile üst README §C'de. Komutlar masaüstü kullanıcı oturumundan çalıştırıldı; korumalı dosyalar/Cargo.lock değişmedi.
- ROADMAP 0.7 `[~]`, 0.7a `[x]`; **0.7b ve Kapı 0 kullanıcı/saha doğrulaması bekliyor**. Sıradaki ajan işi: **1.1 — sunucu veri katmanı** (Kapı 0 beklerken açıkça izinli ön çalışma).

### 2026-10-17 — Adım 0.5 tamamlandı (Codex)
- `tools/etap-spike/build-sahne.sh`: Windows'tan Docker ile çağrılan Debian 12 amd64 derlemesi. Node 26.11.1, pnpm 12.10.1, Rust 1.99.0; kaynak salt okunur bağlanır, Linux dosya sistemine kopyalanır. Windows bağımlılık klasörleri yeniden kullanılmaz; önbellekler `tahtapilot-sahne-cache` Docker volume'undadır.
- `pnpm install --frozen-lockfile` ve `pnpm --filter @tahtapilot/sahne tauri build --bundles deb -- --locked` ile `TahtaPilot Sahne_0.0.0_amd64.deb` üretildi (2.317.412 bayt). Paket adı `tahta-pilot-sahne`, sürüm `0.0.0`, mimari `amd64`.
- Önce test: betik yokken entegrasyon testi 127 ile kırmızıydı. Sonra `pnpm exec vitest run tools/etap-spike/build-sahne.test.ts` → **1 entegrasyon testi geçti (533,16 sn)**. Gerçek derleme, SHA-256, ayrı temiz `debian:12-slim` container'ında `apt install`, kurulu paket durumu ve `ldd` doğrulandı; `CLEAN_DEBIAN_INSTALL_OK`. Cargo/pnpm kilit dosyalarının SHA-256 değerleri değişmedi.
- Paketin SHA-256 değeri bağımsız `Get-FileHash` ile de doğrulandı: `7d6a0a30901e9e6938847864460a37654e6bf862425beb3cd92862eeed20086f`. Paket, checksum, `build-info.txt`, `build.log` ve `install.log` mevcut `.gitignore` kapsamındaki `dist/sahne/` içinde; binary commit edilmez.
- `bash -n` ve yeni testin strict TypeScript kontrolü geçti. Tam `pnpm check` → guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check temiz; son satır **Hepsi geçti.** Komutlar masaüstü kullanıcı oturumundan çalıştırıldı.
- README §B'ye Windows Docker çağrısı, entegrasyon kapısı, tahta kurulum adımları ve saha kanıtı akışı eklendi. Adım 0.6 gerçek tahta/pencere doğrulaması kullanıcı kuyruğunda bekliyor; Kapı 0 kapanmadı.
- Sıradaki ajan işi: **0.7a — pdf.js deneme sayfası**.

### 2026-10-17 — Adım 0.4a tamamlandı (Codex)
- `build-netprobe.mjs`, çağrıldığı klasörden bağımsız olarak `CGO_ENABLED=0`, `GOOS=linux`, `GOARCH=amd64` ile gerçek Go binary'sini üretir; SHA-256 dosyası ve beş adımlık Türkçe kartla USB paketi `tools/etap-spike/dist/` içinde hazırlanır. Bu klasör mevcut `.gitignore` kuralıyla commit dışında kalır.
- Önce test: derleme betiği yokken entegrasyon testi kırmızıydı. Sonra `pnpm exec vitest run tools/etap-spike/build-netprobe.test.ts` → **2 test geçti**: dış klasörden / ters hedef ortam değişkenleriyle Linux ELF64 amd64 çıktısı, Go build ayarları ve SHA-256; başarısız Go derlemesinin hata kodu ve eski checksum'ı koruması.
- `go version -m` → `GOOS=linux`, `GOARCH=amd64`, `CGO_ENABLED=0`; bağımsız `Get-FileHash` ile SHA-256 eşleşti: `a28b5b6aae2fd8fe26bebd7d9899f215bfb42de54c32930000531f81fda820cc`.
- Tam `pnpm check` → guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check temiz; son satır **Hepsi geçti.** Komutlar masaüstü kullanıcı oturumunda çalıştırıldı.
- ROADMAP 0.4a tamamlandı; Adım 0.4 bütünü `[~]`, 0.4b kullanıcı/saha doğrulaması bekliyor. Gerçek MEB ölçümü yapılmadı; uç nokta sırası ve `TP_POLL_HOLD` değiştirilmedi.
- Sıradaki ajan işi: **0.5 — Tauri deneme paketi**. Kullanıcıdan: Adım 0.2 / 0.3 adresleri hazır olunca kartı tahtada çalıştırıp `rapor.md` getir.

### 2026-10-17 — Denetim 2026-10-17-02 (Claude): TEMİZ
- Aralık `audit/2026-10-17..1db743b` (1 commit). Otomatik tarama 0 bulgu; el ile inceleme: DEVAM PROTOKOLÜ §3'e uygun, kuyruk değişmedi, STATUS güncel, iki remote eşit, noreply kimlik.
- `pnpm check` kullanıcı oturumunda bağımsız olarak doğrulandı: Hepsi geçti.
- Kök neden: ilk `pnpm install` iskeleti kuran tarafından SYSTEM hesabıyla çalıştırılmıştı. Önlem: AGENTS.md §6.17.
- `denetim-kiti` birleştirildi: `scripts/audit.mjs`, `docs/AUDIT.md`, korumalı dosyalar (§6.15–16). Sonraki denetim `audit/2026-10-17-02`'den başlar.

### 2026-10-17 — Başlangıç kontrolü onarıldı (Codex)
- İlk `pnpm check --fast`: Go kontrolleri geçti; contracts, tsc ve vitest `EPERM` / `ERR_INVALID_PACKAGE_CONFIG` ile başarısız oldu. pnpm deposu SYSTEM profilindeydi; hard link dosyalarının izinleri yalnız SYSTEM / Administrators erişimi taşıyordu.
- `pnpm-workspace.yaml` içine `packageImportMethod: copy` eklendi; `docs/CONVENTIONS.md` içine neden ve onarım komutu yazıldı. pnpm 12 bu ayarı workspace YAML dosyasından okuyor (`pnpm config get packageImportMethod` → `copy`).
- Bağımlılıklar ilk kurulumu yapan hizmet hesabından `pnpm install --force --frozen-lockfile` ile yeniden kuruldu. Kilit dosyası ve bağımlılık sürümleri değişmedi.
- Doğrudan `node` ile `node_modules/ajv/package.json` okuma önce `EPERM`, sonra 4405 karakter: normal geliştirme oturumunda erişim doğrulandı. Dosya artık proje klasörünün kullanıcı izinlerini taşıyor.
- Tam `pnpm check`: guards · gofmt · go vet · go test · contracts · tsc · vitest · cargo check geçti; son satır **Hepsi geçti.**
- DEVAM PROTOKOLÜ §3 gereği bu oturum başlangıç kontrolünün onarımına ayrıldı; ajan kuyruğu değiştirilmedi. Sıradaki: **0.4a — tp-netprobe Linux binary'si ve tahtada çalıştırma kartı**.

### 2026-10-17 — Temel atıldı (Claude)
- v0.1 (.NET/Avalonia) `legacy/v0.1` dalında ve `v0.1-legacy` etiketinde korundu.
- `main` sıfırdan kuruldu: belgeler, sözleşmeler, Go iskeleti, TS paketleri, Kumanda/Sahne iskeletleri, varlık paketi. Adım 0.1 tamamlandı.
- Gitea (`origin`) ve GitHub (`github`, private) depoları oluşturuldu ve eşitlendi; commit e-postaları noreply'a çevrildi.
- `pnpm check` tam hali geçti: guards · gofmt · go vet · go test (6 paket) · contracts (ajv) · tsc · vitest 110 test · cargo check. Ek: iki uygulamanın üretim derlemesi ve `tp-netprobe` yerel uçtan uca denemesi başarılı.

## Bilinen riskler (kabul edildi)

- **GHSA-wrw7-89jp-8q8g** (Dependabot #1, orta): `glib` 0.18.5, `apps/sahne/src-tauri/Cargo.lock`. Zincir: tauri 2.12.4 → wry 0.57 → gtk 0.18 → glib 0.18; düzeltme glib ≥ 0.20 ister, Tauri henüz desteklemiyor. Kodumuz `glib::VariantStrIter` kullanmıyor. **Yapma:** glib/gtk sürümünü elle yükseltme, `[patch]` ekleme. **Yap:** her faz kapısında `cargo update -p tauri` sonrası `cargo tree -i glib` ile kontrol et; Tauri gtk ≥ 0.20'ye geçince güncelle ve bu satırı sil. (Denetim 2026-10-17-02)

## Açık sorular

- MEB ağı 503 kaynağı kesinleşti: MEB filtresi ("MEB Erişim Engeli" sayfası). 2026-10-27 raporunda ağ ölçütü workers.dev ile karşılandı; ilk görülen URL engeli tahta hizmetinin yeniden deneme tasarımına girdi olarak RESULTS'ta.

- D2'de istenen açılış eşiği geçmiş damgaları reddeder; ±180 sn içinde ileri damgalanmış, önceki sunucu örneğinde kabul edilmiş bir istek veya saat geri alma için tek başına tam tekrar koruması değildir (SECURITY §3). Yeniden başlatmalar arasında tam koruma için kalıcı replay kaydı ya da imzaya sunucu örneği bağlama seçimi ayrıca çözülmelidir; bu adımda protokol/DB şeması değiştirilmedi.
- Tunnel ucu `https://tahtapilot.taylansoylu.tech` 2026-10-26'da yayımlandı ve dışarıdan doğrulandı; workers.dev yedeği (0.3) henüz yok. Kapı 0 ağ kabulü gerçek MEB ölçümünü (0.8b raporu) bekler.
