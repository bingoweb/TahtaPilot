# Mimari

## 1. Büyük resim

```
 Öğretmen telefonu            Bulut (okul dışı)                    Tahta (Pardus ETAP 23)
┌──────────────────┐   WSS   ┌──────────────────────────┐  long-poll ┌──────────────────────────┐
│ apps/kumanda     │────────▶│ server/tahtapilot-sunucu  │◀───────────│ board/tahtapilotd         │
│ Preact PWA       │         │ Rust + SQLite (VPS)       │  (dışa)    │ Rust, systemd, yetkisiz   │
│ cihaz anahtarı   │         │ kayıt · davet · lease ·   │            │ kimlik · taşıma · kasa    │
└──────────────────┘         │ kuyruk · yönlendirme      │            └────────────┬─────────────┘
   (mobil veri)              └──────────────────────────┘    (MEB ağı)            │ Unix soket
                                                                                  │ (SO_PEERCRED)
                                                                     ┌────────────┴─────────────┐
                                                                         │ board/tahtapilot-masaustu │
                                                                         │ Rust, öğretmen oturumu    │
                                                                         │ pencere · tuş · bildirim  │
                                                                         └──────────────────────────┘
```

### 1.1 Ağ yolu (MEB sertifikalı internet, ADR 0006)

```
Tahta (MEB ağı) ──HTTPS──┬── tahta.<alan> ───────────────────▶ VPS nginx ──▶ 127.0.0.1:8080
                         └── <ad>.workers.dev ─ edge-forwarder ─┘   (yedek, aynı sunucu)
Telefon (yalnız mobil veri) ────────────▶ aynı iki adres
```

- Telefon ile tahta **asla aynı ağda değildir** (AGENTS.md D9); aralarında yerel yol yoktur.
- VPS'in IP'si hiçbir istemcide yok; istemciler adı bilir. Ad sunucuyu doğrudan gösterir, önünde nginx durur (ADR 0060). Cloudflare Tunnel geri dönüş için boşta çalışır.
- Tahta `TP_SERVER_URLS`'deki adresleri sırayla dener (ilki sunucunun kendi adı, ikincisi workers.dev, üçüncüsü Fly.io'daki `infra/fly-edge`; ADR 0006 Ek).
- TLS'e güvenilmez, imzaya güvenilir (`docs/SECURITY.md` §4.1).
- Tahta tüneli (`/v2/tunnel/…`) bilgisayardan `ssh tahta` ile tahtanın yalnız kendi içinde dinleyen SSH sunucusuna ulaşmayı sağlar (ADR 0023).

## 2. Bileşenler ve sorumluluklar

### `server/tahtapilot-sunucu` (bulut)
- **Yapar:** tahta kaydı, imza doğrulama, davet üretimi, cihaz eşleştirme, lease yaşam döngüsü, niyet kuyruğu, ack/state yönlendirme, geçici dosya spool'u (Faz 2), hız sınırı.
- **Yapmaz:** tahta durumunun anlamını bilmez (state'i opak olarak iletir ve son tam görüntüyü önbellekler), öğrenci verisi saklamaz.
- Dağıtım: tek ikili dosya, systemd, yalnız `127.0.0.1`'de dinler, önünde nginx (`infra/vps/`). Docker gerekmez.
- Telefon PWA'sını (`apps/kumanda` build çıktısı) da aynı adresten sunar.

#### Veri katmanı (Adım 1.1)

`src/store.rs` içindeki `open(path)`, `TP_DB` için dosya yolunu alır; üst dizini ve veritabanını oluşturur, WAL modunu doğrular ve programa gömülü `migrations/` dosyalarıyla şemayı kurar.

- Sürücü `rusqlite`; SQLite programın içine derlenir. ORM yoktur.
- Tek bağlantı yazmaları sıraya koyar (`App::db`); istek yarıda kalsa da başlayan iş sonuna kadar gider. Bağlantıda foreign key kontrolü, 5 sn busy timeout ve `synchronous=FULL` açıktır; SQLite varsayılanına güvenilmez ([SQLite foreign_keys](https://sqlite.org/pragma.html#pragma_foreign_keys)).
- Migration dosyaları `0001_…sql`, `0002_…sql` sırasıyla ve boşluksuz numaralanır. Bekleyen migration'lar ile `PRAGMA user_version` tek transaction'da kaydedilir; hata halinde tamamı geri alınır. Aynı sürümde yeniden açılış şemayı/veriyi değiştirmez; daha yeni bir DB sürümü reddedilir. Eski migration değiştirilmez, yeni dosya eklenir.
- Tablolar yalnız tahta/cihaz açık anahtarları, görünen adlar, davet/eşleştirme/lease kayıtları ve opak zarf kuyruğunu tutar. Zaman alanları UTC Unix saniyesidir; henüz gerçekleşmemiş alanlar `NULL` olur. Öğrenci bilgisi, IP veya materyal içeriği kolonu yoktur.
- Foreign key'ler kayıt ilişkilerini korur; lease'in cihazı aynı tahtaya ait olmalıdır. `ended_at IS NULL` için tahta başına tek lease vardır; biten kayıt yeni lease'i engellemez. Kuyruk anahtarı `(board_id, seq)` olup sıra numarası pozitiftir.
- WAL dosyaları DB ile aynı yerel disktedir. Canlı yedek için SQLite'a uygun yedekleme gerekir; yalnız `.db` dosyasını kopyalamak yeterli değildir ([SQLite WAL](https://sqlite.org/wal.html)).

### `infra/edge-forwarder` (Cloudflare Worker, yedek giriş)
- **Yapar:** `workers.dev` adresine gelen isteği (WebSocket dahil) `TP_ORIGIN` adresine olduğu gibi iletir.
- **Yapmaz:** hiçbir şey saklamaz, doğrulamaz, değiştirmez. Mantık eklemek yasaktır (`AGENTS.md` §6.14).

### `board/tahtapilotd` (tahta, sistem hizmeti, Rust; Faz 5.4)
- **Yapar:** Ed25519 kimlik, enroll, taşıma merdiveni, lease doğrulama (sunucudan gelen lease listesiyle), tahta durumunun sahipliği (model 2, ADR 0020), niyetleri masaüstü ajanına iletme, kasa, laboratuvar, öz sınama, `status.json`.
- **Yapmaz:** UI çizmez, gelen port açmaz.
- Çalışma: `User=tahtapilot`, `Group=tahtapilot`, `StateDirectory=tahtapilot` (0755), `RuntimeDirectory=tahtapilot`.

Adım 1.3'te açılış `Enroll` üzerinden geçer. D4/ADR 0007 ile `TP_SERVER_PUBKEY` her açılışta zorunludur; paket girdisinden otomatik gelir ve yok/geçersizse ağ/disk öncesinde hata verilir. İlk HTTP kayıt isteğinden önce `identity.json` kalıcıdır; başarılı yanıtın `boardId` ve `serverPublicKey` alanları aynı dizindeki `server_key.json` dosyasına 0600 ve atomik yazılır. Yanıttaki ve önceden kaydedilmiş sunucu anahtarı paket anahtarıyla ham baytlarda sabit zamanlı eşleşmelidir. Geçerli yerel kayıt varsa yeniden enroll yapılmaz; aktivasyon kodu veya ağ gerekmez. Kayıt yerel kimliğin açık anahtar özetiyle de eşleşmelidir; bozuk/uyuşmayan kayıt sessizce yenilenmez. Ağ/disk hatası sonrası aynı kimlikle yeniden denenir. Long-poll, davet ve lease sonraki adımlardadır.

Denetim D1 düzeltmesiyle daemon ilk ağ isteğinden önce IPC'yi dinler. Kayıt tamamlanana kadar `welcome.enrollment=unregistered`, kalıcı kayıt sonrası `registered` gönderir; açık bağlantı da yeni `welcome` alır. Ağ/kayıt yazma hatalarında süreç çıkmaz: taban bekleme 1 → 2 → 4 → 8 → 16 → 32 → 60 saniye, her bekleme ±%20 jitter içerir. Her kayıt denemesinde uç noktalar yeniden yoklanır. Bozuk/uyuşmayan yerel kayıt veya kimlik ve geçersiz URL/ad/kod yapılandırma hatasıdır; geçerli yerel kayıtta aktivasyon kodu aranmaz. HTTP 401 (sunucunun yanlış kod yanıtı) veya 403 kalıcı ret sayılır: tek hata logu, IPC açık, yeniden deneme yok; yapılandırma düzeltildikten sonra hizmet yeniden başlatılır. İptal hem ağ isteğini hem beklemeyi ve açık IPC bağlantılarını kapatır; daemon IPC dinleme döngüsünün bitmesini bekler. systemd yeniden başlatma/sınır ayarları değiştirilmez.

Uç nokta seçimi HTTP 200 yanında `ok:true` ve `product:"tahtapilot"` ister; 4096 bayttan büyük/bozuk yanıtı veya başka uygulamayı kabul etmez. Yalnız yapılandırılmış kök adresler kullanılır; kayıt ve sağlık istekleri HTTP yönlendirmelerini izlemez. Sistem TLS güveni korunur. Kaydedilmiş kimlikle yeniden açılışta yeniden kayıt yapılmadan normal uç nokta yoklaması sürebilir.

### `board/tahtapilot-update` (board, root systemd oneshot; Rust since Faz 5.8)
- It replaced the Go `cmd/tahtapilot-update` in Step 5.8; Step 5.9b removed the Go fallback and its `OnFailure=` units. A round takes a lock in `/run/lock` and skips without failing while another holds it. The manifest checks are in `board/crates/tp-update`, shared with the server updater (`server/tahtapilot-server-update`) and the signing tool (`server/tp-release`).
- A separate root oneshot retrieves the latest signed manifest from public GitHub Releases, then the configured `TP_SERVER_URLS` mirrors. Each invocation checks the network; the fallback timer runs every two minutes and `tahtapilot-update.path` watches the future `update-now` signal (1.17b).
- The requests run in a child process (`--fetch`) as the service's account `tahtapilot`, not as root (D170): root needs no network, and a firewall that lets only that account out does not stop updates.
- The updater verifies the raw manifest with the packaged Ed25519 public key before parsing JSON, validates release version, package name, SHA-256 and length, and downloads into a root-owned 0700 cache. Interrupted transfers resume using HTTP Range. No tokens, GitHub API calls or manifest-supplied commands are used.
- A verified newer package is immediately installed by `apt-get` with a 600-second dpkg lock wait. The daemon writes `/run/tahtapilot/status.json` atomically on startup and every 30 seconds; the updater accepts the installation only if the daemon reports the new version and the service is active within 90 seconds after installation. Otherwise it marks the release failed and invokes `apt-get --allow-downgrades` on the cached previous package when available.
- Before upgrading, the updater caches the installed release's signed package when available so even the first automatic upgrade can roll back.
- System packages are upgraded by the separate `--system` round, one package at a time and only while the board is not in use.

### `board/tahtapilot-masaustu` (tahta, öğretmen oturumu, Rust; Faz 5.5)
- **Yapar:** gönderilen dosyayı Pardus'un varsayılan programında açar, programı türüne göre tuşlarla sürer, pencereleri, sesi, kilidi ve kapatmayı yönetir, ekran görüntüsünü telefona gönderir, eşleştirme kodunu ve onayları Pardus bildirimiyle gösterir.
- **Yapmaz:** ağa çıkmaz (yalnız `/run/tahtapilot/sahne.sock` Unix soketi), tahtada kendi ekranını çizmez.

### `apps/kumanda` (telefon)
- **Yapar:** eşleştirme, cihaz anahtarı, WebSocket bağlantısı, niyet gönderme, gelen durumu ve yamaları `checkStateV2` ile doğrulayıp gösterme, tahtanın gerçek ekranı.
- **Yapmaz:** tahtanın durumunu kendisi üretmez.

## 3. Paylaşılan TS paketleri

| Paket | İçerik | Kural |
|---|---|---|
| `@tahtapilot/protocol` | Zarf tipleri, `parseEnvelope`, niyet tip listesi | Bağımlılıksız |
| `@tahtapilot/scenes` | Okul işareti ve geliştirici imzası bileşenleri | Telefonda kullanılır; ağ yok |
| `@tahtapilot/theme` | CSS değişkenleri, tema paketi tipi, Türkçe metinler (`strings.ts`) | Okul adı/renk yalnız burada |

## 4. Durumun sahipliği

| Veri | Sahibi | Nerede saklanır |
|---|---|---|
| Tahtanın durumu (model 2) | `tahtapilotd` | Yalnız bellekte; hizmet yeniden başlayınca masaüstünden yeniden okunur |
| Tahta kimliği | `tahtapilotd` | `/var/lib/tahtapilot/identity.json` (0600) |
| Lease, davet, cihazlar | Sunucu | SQLite |
| Materyaller (Faz 2) | `tahtapilotd` | `/var/lib/tahtapilot/vault/` |

## 5. Bir niyetin yolculuğu (Faz 1)

1. Telefon `intent`'i WebSocket ile sunucuya gönderir.
2. Sunucu: zarf geçerli mi, lease bu cihaza mı ait, hız sınırı? → tahtanın kuyruğuna ekler.
3. `tahtapilotd` açık duran long-poll yanıtında niyeti alır, lease'i kendi listesinde doğrular.
4. Hizmet tekrarı eler, niyeti denetler ve Unix soketten masaüstü ajanına yaptırır.
5. Ajan programı, pencereyi ya da sesi sürer; sonucu ve masaüstünde değişen olguları hizmete bildirir.
6. Hizmet `ack` ve `state` zarflarını `POST /v1/board/events` ile sunucuya yollar.
7. Sunucu ack'i gönderen cihaza, state'i lease sahibine iletir.

## 6. Ortam ve yapılandırma

Tüm yapılandırma ortam değişkeniyle (her programın kendi `config.rs` dosyası). Önek `TP_`.

| Değişken | Bileşen | Varsayılan |
|---|---|---|
| `TP_LISTEN` | server | `127.0.0.1:8080` |
| `TP_PUBLIC_URL` | server | `http://127.0.0.1:8080` |
| `TP_DB` | server | `./var/server.db` |
| `TP_SERVER_URLS` | board | `http://127.0.0.1:8080` (virgülle ayrılmış, öncelik sırasıyla) |
| `TP_POLL_HOLD` | server | `25s` (Kapı 0 ölçümüne göre ayarlanır) |
| `TP_STATE_DIR` | board | `$STATE_DIRECTORY` veya `./var/board` |
| `TP_IPC_SOCKET` | board, masaüstü ajanı | `/run/tahtapilot/sahne.sock` (Linux), `./var/sahne.sock` (diğer) |
| `TP_ACTIVATION_CODE` | server, board | Boş: sunucuda yeni kayıt kapalı; geliştirici tarafından sağlanır |
| `TP_SERVER_PUBKEY` | board | Zorunlu kanonik base64url 32 bayt; `packaging/server-pubkey.txt` → paket içinde `board.env` (ADR 0007) |
| `TP_BOARD_NAME` | board | `Akıllı Tahta` |
