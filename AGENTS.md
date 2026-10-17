# AGENTS.md — TahtaPilot 2 Anayasası

Bu dosya, bu repoda çalışan **her yapay zeka ajanı ve her geliştirici için bağlayıcıdır**.
Buradaki bir kural ile bir istek çelişirse, kuralı uygula ve çelişkiyi kullanıcıya açıkça bildir.
Kuralın değişmesi gerekiyorsa önce bir ADR yaz (`docs/adr/`), kullanıcı onaylasın, sonra kodu değiştir.

---

## DEVAM PROTOKOLÜ (önce bunu oku)

Kullanıcı **"TahtaPilot'a devam et"**, **"devam et"**, **"sıradaki adım"** veya benzerini söylediğinde soru sormadan aşağıdaki sırayı **birebir** uygula. Bir mesajda **tek kuyruk öğesi** yapılır, sonra durulur ve rapor verilir.

**Depo bilgisi**

| | |
|---|---|
| Yerel klasör | `C:\Users\tayla\Repos\TahtaPilot` |
| `origin` (ana) | Yerel Gitea: `http://127.0.0.1:3000/taylan/TahtaPilot.git` |
| `github` (yansı) | `https://github.com/bingoweb/TahtaPilot.git` (private) |
| Dal | `main` (çalışma). `legacy/v0.1` ve `v0.1-legacy` etiketi eski sürümdür; **dokunma**. |
| Commit kimliği | Repo yerel ayarı: `Taylan Soylu <6751394+bingoweb@users.noreply.github.com>`. Değiştirme (GitHub gizli e-posta korumasına takılır). |

**Sıra**

1. **Konum:** Çalışma klasörü yukarıdaki değilse oraya geç.
2. **Senkron:** `git fetch origin` ve `git fetch github`.
   - Çalışma ağacı kirliyse: `docs/STATUS.md` → "Devam eden" satırına bak. Değişiklikler oradaki öğeye aitse o öğeye **devam et**; değilse hiçbir şeyi silme, **dur ve sor**.
   - `git pull --ff-only origin main`. Hızlı ileri alınamıyorsa veya `github/main` ile `origin/main` ayrışmışsa **dur ve sor**. Asla `--force`, `reset --hard`, `rebase` yapma.
3. **Ortam:** `node_modules` yoksa `pnpm install`. Sonra `pnpm check --fast`. Başlangıçta kırmızıysa bu mesajın görevi onu düzeltmektir (kuyruğa dokunma).
4. **Seç:** `docs/STATUS.md` → **"Ajan kuyruğu"**ndaki ilk `[ ]` öğe. Önce STATUS'ta "Devam eden: <öğe>" satırını yaz.
5. **Uygula:** `docs/ROADMAP.md`'de o adımın **Dosyalar / Yap / Yapma / Varlıklar / Kabul** maddelerine birebir uy. Önce test, sonra kod.
6. **Doğrula:** tam `pnpm check` → son satır "Hepsi geçti." olmalı.
7. **Kaydet:** STATUS'ta öğeyi `[x]` (sahada kanıt gerekiyorsa `[~]` + "Kullanıcı kuyruğu"na iş ekle), kanıtı Günlük'e yaz, "Devam eden" satırını temizle. ROADMAP'te adımın kutusunu işaretle.
8. **Commit:** tek commit, §8 biçimiyle.
9. **Push:** `git push origin main`, ardından `git push github main`. (Kullanıcının kalıcı onayı var: her tamamlanan öğeden sonra iki remote'a push.) Asla zorla push. Hata olursa bir kez dene, olmazsa raporda yaz.
10. **Rapor (Türkçe, kısa):** yapılan öğe · değişen dosyalar · `pnpm check` sonucu · push durumu · sıradaki kuyruk öğesi · kullanıcıdan beklenen (varsa).

**Durma koşulları** (raporla ve bekle):
- Ajan kuyruğu boş: kalan her şey kullanıcı işi veya kapı onayı. Raporda kullanıcı kuyruğunu madde madde ver.
- Bir sonraki iş yeni faza geçiyor ve kapı kullanıcı tarafından onaylanmadı.
- Bir değişmez kararı (§2) etkileyen bir durum çıktı.

---

## 0. Her oturumun başında (zorunlu okuma sırası)

1. `AGENTS.md` (bu dosya) — tamamı.
2. `docs/STATUS.md` — şu an hangi fazdayız, son yapılan, sıradaki iş.
3. `docs/ROADMAP.md` — yalnız **aktif fazın** bölümü ve kapı ölçütleri.
4. Dokunacağın alanın belgesi: `docs/ARCHITECTURE.md`, `docs/PROTOCOL.md`, `docs/SECURITY.md`, `docs/UX.md`, `docs/VISUAL.md`, `docs/CONVENTIONS.md`.
5. İlgili ADR'ler (`docs/adr/`).

Bunları okumadan kod yazma. Okuduğunu varsayma; oku.

---

## 1. Ürün tek cümlede

TahtaPilot, Pardus ETAP 23 akıllı tahtayı bir **sahne**, öğretmenin telefonunu o sahnenin **kumandası** yapar.
Telefon niyet gönderir; durumun tek sahibi tahtadır; telefon tahtadan gelen durumu çizer.

Pilot okul: Şahin Sevin İlkokulu. Bu bir **tema**dır, iş kuralı değildir.

---

## 2. Değişmez kararlar (ADR olmadan değiştirilemez)

| # | Karar | ADR |
|---|---|---|
| D1 | Bulut tarafı bu repodaki **bağımsız Go sunucusudur** (`cmd/tahtapilot-server`). Başka bir projenin (ör. sahin-sevin-ogretmen-aktarim) sunucusuna bağımlılık yoktur, oradan kod kopyalanmaz; yalnız desen referans alınır. | 0001 |
| D2 | Tahta tarafında iki süreç vardır: **`tahtapilotd`** (Go, systemd sistem hizmeti, yetkisiz kullanıcı) ve **Sahne kabuğu** (`apps/sahne`, Tauri 2 + React, kullanıcı oturumunda). | 0002 |
| D3 | Protokol **Niyet → Durum**dur. Telefon `intent` gönderir, tahta `ack` + sürüm numaralı `state` yaması yayınlar. Komut dizesi (`"blue:+1"` gibi) yasaktır. | 0003 |
| D4 | Tahta **yalnız dışarı** bağlanır. Taban taşıyıcı **HTTPS long-poll**'dur. Tahta→sunucu WSS yalnız sahada ölçüldükten sonra eklenen bir hızlandırıcıdır; hiçbir özellik ona bağımlı olamaz. | 0004 |
| D5 | **Bir tahta = bir sahip öğretmen.** Tahta, sahibinin cihazını bir kez fiziksel onayla tanır; sonra telefon QR'sız bağlanır. Davet (QR) yalnız ilk eşleştirme ve yeni cihaz içindir (60 sn). Kontrol hakkı **lease** ile verilir; aynı anda tek lease. | 0005 |
| D9 | **Telefon ve tahta asla aynı ağda değildir.** Öğretmen telefonu kendi **mobil verisini** kullanır (MEB ağına bağlanmaz). Tahta MEB ağındadır. Aralarındaki tek yol buluttur. Yerel ağ (LAN) bağlantısı, mDNS, Wi-Fi Direct, Bluetooth gibi yollar **tasarlanmaz**. | 0004 |
| D10 | **Görseller ve animasyonlar hazırdır.** Tüm ikon, illüstrasyon ve animasyonlar `packages/assets` içindedir. Yeni görsel çizmek, ikon kütüphanesi (lucide, heroicons vb.) eklemek, Lottie/GSAP/Framer Motion kullanmak yasaktır. Eksik bir görsel gerekiyorsa `docs/VISUAL.md` kurallarıyla, kullanıcı onayıyla eklenir. | — |
| D8 | **MEB sertifikalı ağ.** Tahtanın internete tek çıkışı **Cloudflare**'dir. Sunucu yalnız Cloudflare Named Tunnel arkasında yayımlanır; doğrudan VPS IP'si veya Cloudflare dışı bir alan adı kullanılmaz. Tahta, sıralı bir **uç nokta listesi** dener: (1) Tunnel'daki özel alan adı, (2) `*.workers.dev` üzerindeki mantıksız yönlendirici Worker. TLS **pinning yapılmaz** (MEB kök sertifikası araya girebilir); bütünlük uygulama katmanındaki Ed25519 imzalarıyla sağlanır. MEB'den izin istemek bir seçenek değildir. | 0006 |
| D6 | Sözleşmenin tek kaynağı `contracts/`'tır. Go ve TS tipleri buna uyar; `contracts/fixtures/` her iki dilde testle doğrulanır. | 0003 |
| D7 | Hedef platform: Pardus ETAP 23 (Debian 12 tabanlı, Cinnamon, **X11**). Wayland desteği hedef değildir. | 0002 |

---

## 3. Teknoloji yığını (izin listesi)

Bu listede olmayan bir dil, çatı veya runtime bağımlılığı ekleme. Gerekiyorsa ADR yaz.

**Go** (`go.mod` kökte, tek modül)
- Standart kütüphane öncelikli.
- İzinli bağımlılıklar: `modernc.org/sqlite` (CGO'suz SQLite), `github.com/coder/websocket` (telefon WebSocket'i ve Faz 3 tahta WSS'i için). Başka bir şey için ADR.
- `CGO_ENABLED=0` ile derlenebilir kalmalı.

**TypeScript** (pnpm workspace)
- Paket yöneticisi **yalnız pnpm**. `npm`, `npx`, `yarn` kullanma; `package-lock.json` üretme.
- React + Vite + TypeScript `strict`. Test: Vitest.
- UI kütüphanesi (MUI, Chakra, Tailwind vb.) **yok**. Stil: CSS dosyaları + `packages/theme` CSS değişkenleri.
- Durum yönetimi kütüphanesi (Redux, Zustand vb.) **yok**. Durum `packages/core` reducer'ındadır.
- İzinli çalışma zamanı paketleri: `react`, `react-dom`, `@tauri-apps/api` (yalnız `apps/sahne`), `pdfjs-dist` (Faz 2, yalnız `apps/sahne`), `uqr` (QR üretimi, Faz 1, yalnız `apps/sahne`), `@fontsource-variable/inter` (font gömme).
- İzinli geliştirme paketleri: `typescript`, `vite`, `@vitejs/plugin-react`, `vitest`, `@types/*`, `@tauri-apps/cli`, `ajv` (yalnız `scripts/validate-contracts.mjs`), `wrangler` (yalnız `infra/edge-forwarder`).
- Animasyon ve ikon kütüphanesi **yok** (D10).

**Rust**
- Yalnız `apps/sahne/src-tauri` içinde, ince yapıştırıcı olarak. İş mantığı Rust'a yazılmaz; TS veya Go'ya yazılır.

**Cloudflare**
- Named Tunnel (`cloudflared`) VPS'te, sunucunun önünde.
- Tek Worker: `infra/edge-forwarder` — gelen isteği Tunnel alan adına **olduğu gibi** iletir. Durum, depolama, doğrulama, iş mantığı **yok**. Durable Object, KV, R2, D1 kullanılmaz (ADR olmadan).

**Sistem**
- systemd, XDG autostart, `.deb`. Snap/Flatpak/AppImage yok.

---

## 4. Repo haritası ve sahiplik

```
cmd/tahtapilot-server/   Bulut kontrol sunucusu (main)
cmd/tahtapilotd/         Tahta hizmeti (main)
cmd/tp-netprobe/         MEB ağı ölçüm aracı (Faz 0, tahtada elle çalıştırılır)
infra/edge-forwarder/    workers.dev yedek yönlendiricisi (mantıksız)
infra/vps/               cloudflared ve sunucu systemd birimleri
internal/protocol/       Go zarf, niyet ve durum tipleri (contracts/ ile birebir)
internal/server/         Sunucu: HTTP, kayıt, davet, lease, kuyruk, yönlendirme
internal/board/          Tahta hizmeti: taşıma merdiveni, IPC, kasa, durum anlık görüntüsü
internal/identity/       Ed25519 kimlik üretimi ve atomik saklama
internal/config/         Ortam değişkeninden yapılandırma
internal/version/        Sürüm bilgisi
contracts/               JSON Schema + fixtures (TEK KAYNAK)
packages/protocol/       TS zarf, niyet ve durum tipleri
packages/core/           Saf reducer: (durum, niyet) -> (yeni durum, yama). Yan etkisiz.
packages/scenes/         Sahne React bileşenleri (tahta VE telefon önizlemesi kullanır)
packages/theme/          Tema belirteçleri ve okul tema paketleri
packages/assets/         HAZIR ikonlar, illüstrasyonlar, animasyonlar (D10) — galeri: packages/assets/gallery.html
apps/kumanda/            Telefon PWA
apps/sahne/              Tahta kabuğu (Tauri 2 + React)
packaging/debian/        systemd birimleri, desktop dosyaları, paket betikleri
tools/etap-spike/        Faz 0 saha denemesi
scripts/                 check, build, codegen betikleri
docs/                    Mimari, protokol, güvenlik, UX, yol haritası, durum, ADR
```

**Bağımlılık yönü (ihlal yasak):**
- `packages/core` → yalnız `packages/protocol`. React, DOM, ağ, zaman (`Date.now`) yok; zaman niyetle birlikte gelir.
- `packages/scenes` → `protocol`, `theme`, `assets`. `core`'u import edebilir (seçiciler için), ağ katmanını import edemez.
- `packages/assets` → hiçbir pakete bağımlı değildir (React yalnız `./react` girişinde).
- `apps/*` → tüm `packages/*`. Bir uygulama diğer uygulamayı import edemez.
- `internal/board` ↛ `internal/server` ve tersi. Ortak olan şey `internal/protocol`'dedir.

---

## 5. Faz disiplini

- Yalnız `docs/STATUS.md`'deki **aktif fazın** işlerini yap.
- Sonraki fazın özelliğine "hazırlık" adıyla kod yazma. Kodda `// TODO(faz-N): ...` bırakmak serbest, uygulamak değil.
- Bir faz, `docs/ROADMAP.md`'deki **kapı ölçütlerinin hepsi** karşılanıp kullanıcı onaylamadan kapanmaz.
- Kapı ölçütü saha (gerçek ETAP tahtası) gerektiriyorsa, sen "geçti" diyemezsin. Kanıt kullanıcıdan gelir; sen `docs/STATUS.md`'ye "kullanıcı doğrulaması bekliyor" yazarsın.

---

## 6. Kesin yasaklar

1. Tahtada gelen port açan hiçbir şey yapma. Telefon ile tahta arasında yerel ağ yolu yoktur ve olmayacaktır (D9).
2. `127.0.0.1` üzerinde kimliksiz HTTP API açma. Hizmet ↔ kabuk iletişimi **Unix soket + SO_PEERCRED**'dir.
3. Öğrenci verisini (ad listesi, puan) tahta dışına gönderme. Soyad, numara, fotoğraf, not hiç saklanmaz.
4. Okul adı, öğretmen adı, renk veya logo koda gömme. Hepsi `packages/theme` tema paketinden gelir.
5. PDF'i veya görseli sistem görüntüleyicisine devretme (`xdg-open`). İçerik Sahne kabuğunda (pdf.js) açılır. Tek istisna: http/https link, kullanıcı onayıyla tarayıcıda.
6. Bir niyeti iki kez uygulama. Her niyetin `id`'si vardır; tahta son 256 kimliği hatırlar.
7. Testi silerek veya atlayarak (`.skip`, `t.Skip`) kırmızıyı yeşile çevirme.
8. Başarısız komutu "başarılı" gösterme. Telefon UI'ı yalnız `ack.ok=true` ve gelen `state` ile güncellenir (iyimser güncelleme yalnız `docs/PROTOCOL.md` §6'daki niyetlerde).
9. `legacy/v0.1` dalındaki .NET/Avalonia koduna geri dönme veya ondan kopyalama. Kural ve test fikirleri `docs/` içinde zaten taşındı.
10. Gizli anahtar, token, `.env` dosyası commit etme. Örnek yapılandırma `*.example` adıyla.
11. Force push, tarih yeniden yazma, `reset --hard`, dal silme yapma. Normal push yalnız DEVAM PROTOKOLÜ madde 9'daki gibi.
12. Tahtanın Cloudflare dışında bir hosta (GitHub, npm, CDN, Google Fonts, harita, analitik) bağlanmasını gerektiren bir şey ekleme. Tahta tarafındaki tüm varlıklar (font, pdf.js worker, ikon) pakete gömülür.
13. TLS sertifika pinning veya özel CA doğrulaması ekleme; sistem güven deposunu kullan (MEB kök sertifikası orada).
14. Edge Worker'a mantık ekleme (bkz. §3 Cloudflare).
15. **Koruma altındaki dosyalar**ı kullanıcı açıkça istemedikçe değiştirme: `AGENTS.md`, `docs/adr/*`, `docs/AUDIT.md`, `scripts/guards.mjs`, `scripts/check.mjs`, `scripts/audit.mjs`, `scripts/validate-contracts.mjs`, `packages/assets/{icons,illustrations,brand,animations}/*`, `packages/assets/src/assets.test.ts`, `contracts/fixtures/invalid/*`. Bir kural seni engelliyorsa kuralı gevşetme; dur ve `docs/STATUS.md` → "Açık sorular"a yaz.
16. `audit/*` git etiketlerini oluşturma, taşıma, silme. Bunlar dış denetçinin işaretleridir (`docs/AUDIT.md`).
17. Repo içindeki komutları (pnpm, git, go, cargo, node) **yalnız kendi masaüstü kullanıcı oturumunda** çalıştır. SYSTEM veya bir hizmet hesabıyla çalışan araçlar (ör. Talvora MCP'nin komut çalıştırma araçları, zamanlanmış görevler) üzerinden çalıştırma: dosya sahipliği ve izinler bozulur (denetim 2026-10-17-02).
18. **Altyapı yalnız okunur.** VPS, Cloudflare (Tunnel, DNS, Worker), Hostinger, Gitea/GitHub ayarları gibi altyapıyı Talvora veya başka araçla **okuyabilirsin**; **değiştiremezsin**: servis başlatma/durdurma, dosya yazma, DNS/Tunnel/Worker değişikliği, dağıtım (deploy), kullanıcı/anahtar oluşturma yok. Değişiklik gerekiyorsa hazırlık dosyasını repoya yaz ve `docs/STATUS.md` → "Kullanıcı kuyruğu"na tek satır ekle (kullanıcı kararı, denetim 2026-10-17-03).
19. **Saha testleri tek tık.** Kullanıcıya verilen her saha testi tek uygulamada, tek düğmeyle çalışır ve sonucu otomatik tek rapora yazar. Terminal komutu, ayar/URL/token girişi, örnek dosya hazırlatma veya elle doldurulacak belge isteme; yeni testler mevcut saha merkezine eklenir (kullanıcı kararı, ROADMAP Adım 0.8).

---

## 7. "Bitti" tanımı (her iş için)

Bir iş ancak şunların hepsi doğruysa bitmiştir:

- [ ] `pnpm check` (`scripts/check.mjs`, Windows ve Linux'ta aynı) **sıfır hata** ile geçer: gofmt, go vet, go test, tsc, vitest, cargo check. Hızlı döngü için `pnpm check --fast` (cargo check'i atlar); "bitti" demeden önce tam hali çalıştır.
- [ ] Yeni davranışın testi var. Protokolde değişiklik varsa `contracts/fixtures/` güncellendi ve iki dildeki fixture testi geçiyor.
- [ ] İlgili belge (`docs/*.md`) koddaki gerçeği anlatıyor.
- [ ] `docs/STATUS.md` güncellendi (ne yapıldı, nasıl doğrulandı, sıradaki).
- [ ] Kullanıcıya görünen her metin Türkçe ve `packages/theme/src/strings.ts` (tahta/telefon) içinde.

---

## 8. Commit kuralları

- Conventional Commits: `feat(scope): ...`, `fix(scope): ...`, `docs: ...`, `test: ...`, `chore: ...`.
- Scope: `server`, `board`, `protocol`, `core`, `scenes`, `theme`, `kumanda`, `sahne`, `packaging`, `docs`.
- Bir commit tek mantıksal değişiklik. Biçim + davranış değişikliğini karıştırma.
- Faz kapısı geçildiğinde: `git tag faz-N-tamam`.

---

## 9. Dil kuralları

- Kullanıcıya görünen metin: **Türkçe**.
- Belgeler (`docs/`): Türkçe; teknik terimler İngilizce kalabilir (lease, intent, reducer).
- Kod: tanımlayıcılar, yorumlar, log mesajları, hata kodları **İngilizce**.

---

## 10. Emin değilsen

1. İlgili `docs/` belgesine bak.
2. Hâlâ belirsizse en küçük, geri alınabilir seçimi yap ve `docs/STATUS.md` → "Açık sorular" altına yaz.
3. Bir değişmez kararı (§2) etkiliyorsa **dur ve kullanıcıya sor**.

---

## 11. Codex ile çalışma

Bu repo **OpenAI Codex** ile geliştirilir. Codex bu dosyayı otomatik okur; aşağıdakiler ona özeldir.

1. **Bir görev = bir yol haritası adımı.** Görev metni "Adım 1.4" gibi bir adım adı vermiyorsa `docs/STATUS.md` → "Sıradaki adım"ı al. İki adımı tek görevde birleştirme.
2. **Görev başında** yalnız şunları oku: bu dosya, `docs/STATUS.md`, `docs/ROADMAP.md`'de o adımın bölümü ve adımın "Oku" listesi. Bütün `docs/` klasörünü okumaya çalışma.
3. **Döngü içinde** `pnpm check --fast`; görevi bitirmeden önce tam `pnpm check`. Çıktının son satırı "Hepsi geçti." değilse görev bitmemiştir.
4. **Ağ kısıtı:** Codex ortamında ağ kapalı olabilir. Bağımlılık eklemek gerekiyorsa ve ağ yoksa dur, `docs/STATUS.md` → "Açık sorular"a hangi paketin neden gerektiğini yaz; uydurma sürüm numarası yazma.
5. **Platform:** Geliştirme makinesi Windows'tur, hedef Pardus (Linux). Linux'a özel kod `_linux.go` dosyalarında; `GOOS=linux go vet ./...` ile de derlendiğini doğrula.
6. **Saha işleri:** VPS, Cloudflare, gerçek tahta gerektiren her **değişiklik** kullanıcıya aittir (okuma serbest, §6.18). Hazırlık dosyalarını yaz, kullanıcıya tek tıklık iş bırak (§6.19), adımı `[~]` işaretle.
7. **Bitirirken yanıtın:** hangi adım, değişen dosyalar, `pnpm check` sonucu, `docs/STATUS.md`'de yazdığın sıradaki adım. Kısa.
8. **Git:** adım başına tek commit (§8); push DEVAM PROTOKOLÜ madde 9'a göre.
