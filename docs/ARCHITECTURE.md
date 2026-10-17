# Mimari

## 1. Büyük resim

```
 Öğretmen telefonu            Bulut (okul dışı)                    Tahta (Pardus ETAP 23)
┌──────────────────┐   WSS   ┌──────────────────────────┐  long-poll ┌──────────────────────────┐
│ apps/kumanda     │────────▶│ cmd/tahtapilot-server     │◀───────────│ cmd/tahtapilotd           │
│ React PWA        │         │ Go + SQLite (VPS)         │  (dışa)    │ Go, systemd, yetkisiz     │
│ cihaz anahtarı   │         │ kayıt · davet · lease ·   │            │ kimlik · taşıma · kasa    │
└──────────────────┘         │ kuyruk · yönlendirme      │            └────────────┬─────────────┘
   (mobil veri)              └──────────────────────────┘    (MEB ağı)            │ Unix soket
                                                                                  │ (SO_PEERCRED)
                                                                     ┌────────────┴─────────────┐
                                                                         │ apps/sahne                │
                                                                         │ Tauri 2 + React           │
                                                                         │ reducer · sahneler · pdf  │
                                                                         └──────────────────────────┘
```

### 1.1 Ağ yolu (MEB sertifikalı internet, ADR 0006)

```
Tahta (MEB ağı) ──HTTPS──▶ Cloudflare ──┬── tahta.<alan> ──── Named Tunnel ──▶ VPS 127.0.0.1:8080
                                        └── <ad>.workers.dev ─ edge-forwarder ─┘   (aynı sunucu)
Telefon (yalnız mobil veri) ────────────▶ aynı iki adres
```

- Telefon ile tahta **asla aynı ağda değildir** (AGENTS.md D9); aralarında yerel yol yoktur.
- VPS'in IP'si hiçbir istemcide yok. Sunucu dış dünyaya yalnız Tunnel'dan açılır.
- Tahta `TP_SERVER_URLS`'deki adresleri sırayla dener (ilki Tunnel alan adı, ikincisi workers.dev).
- TLS'e güvenilmez, imzaya güvenilir (`docs/SECURITY.md` §4.1).

## 2. Bileşenler ve sorumluluklar

### `cmd/tahtapilot-server` (bulut)
- **Yapar:** tahta kaydı, imza doğrulama, davet üretimi, cihaz eşleştirme, lease yaşam döngüsü, niyet kuyruğu, ack/state yönlendirme, geçici dosya spool'u (Faz 2), hız sınırı.
- **Yapmaz:** reducer çalıştırmaz, `BoardState`'in anlamını bilmez (state'i opak olarak iletir ve son tam görüntüyü önbellekler), öğrenci verisi saklamaz.
- Dağıtım: tek statik binary, systemd, yalnız `127.0.0.1`'de dinler, önünde Cloudflare Named Tunnel (`infra/vps/`). Docker gerekmez.
- Telefon PWA'sını (`apps/kumanda` build çıktısı) da aynı adresten sunar.

### `infra/edge-forwarder` (Cloudflare Worker, yedek giriş)
- **Yapar:** `workers.dev` adresine gelen isteği (WebSocket dahil) `TP_ORIGIN` adresine olduğu gibi iletir.
- **Yapmaz:** hiçbir şey saklamaz, doğrulamaz, değiştirmez. Mantık eklemek yasaktır (`AGENTS.md` §6.14).

### `cmd/tahtapilotd` (tahta, sistem hizmeti)
- **Yapar:** Ed25519 kimlik, enroll, taşıma merdiveni, lease doğrulama (sunucudan gelen lease listesiyle), niyetleri kabuğa iletme, kabuk çıktısını sunucuya taşıma, durum anlık görüntüsünü diske yazma, kasa (Faz 2).
- **Yapmaz:** UI çizmez, reducer çalıştırmaz, gelen port açmaz.
- Çalışma: `DynamicUser=yes`, `StateDirectory=tahtapilot`, `RuntimeDirectory=tahtapilot`.

### `apps/sahne` (tahta, kullanıcı oturumu)
- **Yapar:** `BoardState`'in **sahibidir**. Reducer'ı çalıştırır, sahneleri çizer, dokunmatik girdiyi niyete çevirir, ack/state üretir.
- **Yapmaz:** ağa çıkmaz (yalnız Unix soket), dosya indirmez, kasadan başka yerden içerik açmaz.
- Rust tarafı yalnız: pencere ayarları (şeffaf, üstte, click-through), Unix soket köprüsü, kasadan dosya okuma izni.

### `apps/kumanda` (telefon)
- **Yapar:** eşleştirme, cihaz anahtarı, WebSocket bağlantısı, niyet gönderme, gelen state'i `packages/scenes` ile önizleme.
- **Yapmaz:** reducer çalıştırmaz (tek istisna: `docs/PROTOCOL.md` §6 iyimser güncellemeleri, yalnız görüntü).

## 3. Paylaşılan TS paketleri

| Paket | İçerik | Kural |
|---|---|---|
| `@tahtapilot/protocol` | Zarf tipleri, `parseEnvelope`, niyet tip listesi | Bağımlılıksız |
| `@tahtapilot/core` | `reduce(state, intent, ctx)`, `diffState`, `IntentLedger`, `initialState` | Saf; DOM/ağ/zaman yok |
| `@tahtapilot/scenes` | `ScenePresenter` ve sahne bileşenleri | Hem tahtada hem telefonda çalışır; boyuttan bağımsız (`vmin`, kapsayıcıya göre) |
| `@tahtapilot/theme` | CSS değişkenleri, tema paketi tipi, Türkçe metinler (`strings.ts`) | Okul adı/renk yalnız burada |

## 4. Durumun sahipliği

| Veri | Sahibi | Nerede saklanır |
|---|---|---|
| `BoardState` | Sahne kabuğu | Bellek + hizmetin anlık görüntüsü (`/var/lib/tahtapilot/state.json`) |
| Tahta kimliği | `tahtapilotd` | `/var/lib/tahtapilot/identity.json` (0600) |
| Lease, davet, cihazlar | Sunucu | SQLite |
| Materyaller (Faz 2) | `tahtapilotd` | `/var/lib/tahtapilot/vault/` |
| Sınıf listesi, puanlar (Faz 3) | Sahne kabuğu | Yalnız tahtada |

## 5. Bir niyetin yolculuğu (Faz 1)

1. Telefon `intent`'i WebSocket ile sunucuya gönderir.
2. Sunucu: zarf geçerli mi, lease bu cihaza mı ait, hız sınırı? → tahtanın kuyruğuna ekler.
3. `tahtapilotd` açık duran long-poll yanıtında niyeti alır, lease'i kendi listesinde doğrular.
4. Hizmet niyeti `{t:"intent", origin:"controller"}` olarak Unix soketten kabuğa yazar.
5. Kabuk: `IntentLedger` (tekrar mı?) → `reduce` → yeni durum → `diffState` → `ack` + `state`.
6. Kabuk `{t:"out"}` çerçeveleriyle hizmete; hizmet `POST /v1/board/events` ile sunucuya.
7. Sunucu ack'i gönderen cihaza, state'i lease sahibine iletir.

## 6. Ortam ve yapılandırma

Tüm yapılandırma ortam değişkeniyle (`internal/config`). Önek `TP_`.

| Değişken | Bileşen | Varsayılan |
|---|---|---|
| `TP_LISTEN` | server | `127.0.0.1:8080` |
| `TP_PUBLIC_URL` | server | `http://127.0.0.1:8080` |
| `TP_DB` | server | `./var/server.db` |
| `TP_SERVER_URLS` | board, netprobe | `http://127.0.0.1:8080` (virgülle ayrılmış, öncelik sırasıyla) |
| `TP_POLL_HOLD` | server | `25s` (Kapı 0 ölçümüne göre ayarlanır) |
| `TP_STATE_DIR` | board | `$STATE_DIRECTORY` veya `./var/board` |
| `TP_IPC_SOCKET` | board, sahne | `/run/tahtapilot/sahne.sock` (Linux), `./var/sahne.sock` (diğer) |
| `TP_ACTIVATION_CODE` | board | — |
| `TP_BOARD_NAME` | board | `Akıllı Tahta` |
