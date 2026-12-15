# Protokol: Niyet → Durum

Sözleşmenin tek kaynağı `contracts/` dizinidir. Bu belge onun açıklamasıdır; çelişki olursa `contracts/schema/*.json` geçerlidir ve bu belge düzeltilir.

Protokol sürümü: **1** (`"v": 1`). Geriye uyumsuz her değişiklik sürümü artırır ve bir ADR gerektirir.

---

## 1. Temel fikir

- Telefon **niyet** (`intent`) gönderir: "sayacı 5 dakikaya kur".
- Tahtadaki Sahne kabuğu niyeti `packages/core` reducer'ından geçirir.
- Kabuk `ack` (kabul/ret) ve sürüm numaralı `state` (yama veya tam görüntü) yayınlar.
- Telefon UI'ı **yalnız** gelen `state` ile değişir. Kendi başına durum uydurmaz (istisna §6).
- Tahtadaki dokunmatik etkileşimler de niyet üretir ve **aynı reducer'dan** geçer (`origin: "board"`).

## 2. Zarf türleri

Her mesaj bir JSON nesnesidir, en çok **8 KiB**. Ortak alanlar: `v` (sayı, 1), `kind` (dize).

### 2.1 `intent` — telefon/tahta → kabuk

```json
{ "v": 1, "kind": "intent", "id": "01JB7Q3M9Z8K2N4P6R8T0V2X4Y", "lease": "L_6f3b…", "baseRev": 41,
  "type": "timer.start", "args": { "durationMs": 300000 } }
```

| Alan | Kural |
|---|---|
| `id` | 16–64 karakter, `[A-Za-z0-9_-]`. Gönderen üretir (ULID önerilir). Tekrar gönderimde aynı kalır. |
| `lease` | Telefondan gelen niyette zorunlu. Tahta kaynaklı niyette yoktur. |
| `baseRev` | Gönderenin gördüğü son `rev`. Bilmiyorsa `0`. |
| `type` | `alan.eylem` biçiminde, 3–64 karakter. Bilinen tipler §4'te. |
| `args` | Nesne. Tipe göre doğrulamayı **reducer** yapar. |

### 2.2 `ack` — kabuk → gönderen

```json
{ "v": 1, "kind": "ack", "id": "01JB7Q…", "ok": true, "rev": 42 }
{ "v": 1, "kind": "ack", "id": "01JB7Q…", "ok": false, "code": "bad_args", "message": "durationMs out of range" }
```

`ok: true` ise `rev` zorunlu; `ok: false` ise `code` zorunlu.

### 2.3 `state` — kabuk → tüm izleyenler

Ya tam görüntü (`snapshot`) ya yama (`patch`) taşır; ikisi birden **asla**.

```json
{ "v": 1, "kind": "state", "rev": 42, "patch": [ { "op": "replace", "path": "/overlays/timer", "value": { … } } ] }
{ "v": 1, "kind": "state", "rev": 42, "snapshot": { …BoardState… } }
```

- `patch`, RFC 6902'nin alt kümesidir: yalnız `add`, `replace`, `remove`.
- Alıcı `rev` atlaması görürse (`rev != son+1`) tam görüntü ister: `{ "v":1, "kind":"sync" }`.

### 2.4 `sync` — alıcı → kabuk

Tam görüntü isteği. Kabuk bir `state` + `snapshot` ile yanıtlar.

### 2.5 `pointer` — yüksek frekans şeridi (Faz 3)

`{ "v":1, "kind":"pointer", "x":0.42, "y":0.61 }` — kimliksiz, ack'siz, kayıplı; `rev` artırmaz. Telefon saniyede en çok 15 gönderir; sunucu tahta başına yalnız **son** konumu tutar. Long-poll basamağında tahta konumları toplu alır ve aradaki hareketi yumuşatarak (interpolasyon) çizer.

## 3. Durum modeli (`BoardState`)

```ts
type BoardState = {
  rev: number
  scene: { kind: 'idle' } | { kind: 'attention'; message: string }
    | { kind: 'content'; materialId: string; media: 'pdf'|'image'|'video'|'audio';
        page: number; pageCount: number; zoom: 1|1.5|2|3; playing: boolean }
  overlays: { timer: TimerState | null; screen?: ScreenOverlay | null }
  controller: { name: string; since: string } | null                 // lease sahibi (rozet)
  approval: { pairingId: string; deviceName: string } | null        // tahtada bekleyen eşleştirme onayı
  incoming: { materialId: string; status: 'downloading'|'converting' } |
    { materialId: string; status: 'failed'; reason: 'download'|'checksum'|'convert'|'unsupported' } | null
}
type TimerState =
  | { status: 'running'; durationMs: number; endsAt: number }        // epoch ms, tahta saati
  | { status: 'paused'; durationMs: number; remainingMs: number }
  | { status: 'done'; durationMs: number }
type ScreenOverlay = { mode: 'blank' } | { mode: 'freeze'; scene: BoardState['scene'] }
```

Kalan süreyi alıcı kendi hesaplar (`endsAt - now`). Tahta her saniye durum yayınlamaz.

İçerik sahnesinde `materialId` 22 karakterlik base64url'dir (16 bayt). `page` en az 1, `pageCount` 0…2000 (0: henüz bilinmiyor), `zoom` 1/1.5/2/3. `incoming` yalnız indirme/hazırlama/hata durumlarını gösterir; hata için `reason` zorunludur ve diğer durumlarda bulunmaz. Dosya adı, dosya yolu ve içerik hiçbir zaman durum modelinde bulunmaz. Sayaç içeriğin üzerinde çalışmaya devam eder.

## 4. Niyet tipleri

| Tip | args | Kimden | Faz |
|---|---|---|---|
| `scene.idle` | `{}` | herkes | 1 |
| `screen.blank` / `screen.freeze` / `screen.show` | `{}` | telefon/tahta | 3 |
| `attention.show` | `{ message?: string ≤ 120 }` (varsayılan tema metni) | herkes | 1 |
| `attention.hide` | `{}` | herkes | 1 |
| `timer.start` | `{ durationMs: 1000…7200000 }` | herkes | 1 |
| `timer.pause` / `timer.resume` / `timer.clear` | `{}` | herkes | 1 |
| `timer.adjust` | `{ deltaMs: -600000…600000, ≠ 0 }` | herkes | 1 |
| `lease.end` | `{}` | herkes | 1 |
| `approval.decide` | `{ pairingId: string; accept: boolean }` | yalnız `board` | 1 |
| `system.controller` | `{ name: string ≤ 40, since: ISO-8601 } \| { name: null }` | yalnız `system` | 1 |
| `system.approval` | `{ pairingId: string; deviceName: string ≤ 40 } \| { pairingId: null }` | yalnız `system` | 1 |
| `content.open` | `{materialId,media}` (medya: pdf/image/video/audio) | telefon/tahta | 2 |
| `content.page` | `{delta:-1\|1}` veya `{to:1…pageCount}`; yalnız PDF, sayfa sayısı bilinmeli | telefon/tahta | 2 |
| `content.zoom` | `{level:1\|1.5\|2\|3}`; PDF ve resim | telefon/tahta | 2 |
| `content.play` / `content.pause` | `{}`; video ve ses, yinelenebilir | telefon/tahta | 2 |
| `content.close` | `{}`; yalnız açık içerikte | telefon/tahta | 2 |
| `content.pages` | `{materialId, count}`; ignored unless it names the open file | yalnız `board` | 2 |
| `content.link` | `{url:1…2048 karakter}`; yalnız HTTP/HTTPS, sahneyi boşaltır | telefon/tahta | 2 |
| `system.material` | `{materialId,status:'downloading'\|'converting'}`, `{materialId,status:'failed',reason}` veya `{materialId,status:'ready',media}` | yalnız `system` | 2 |
| `system.incoming` | `{materialId,ext,size:1…94371840,sha256:64 küçük hex}` | yalnız sunucu → daemon; reducer her kaynaktan reddeder | 2 |
| `bag.next` | | | 2 |
| `picker.draw`, `teams.score`, `board.blank` | | | 3 |

Yeni tip eklemek: önce `contracts/schema/intents.schema.json`, sonra fixture, sonra `packages/protocol`, sonra reducer + test, sonra `internal/protocol` sabit listesi.

Telefon kendi onayını veremez; `approval.decide` yalnız tahtadaki dokunuştur. `content.pages` yalnız tahtadan gelir; `system.material` yalnız daemon'un sistem kaynağından gelir. `system.incoming` yalnız daemon'a bildirimdir; kabuğa niyet olarak gönderilmez. `system.material` `ready` olduğunda içerik sahnesi kendiliğinden açılır ve `incoming` sıfırlanır. `content.link` dış tarayıcı açma yan etkisini 2.7 adımında kazanır.

`screen.blank` ekranı karartır, `screen.freeze` sahnenin bir kopyasını (içerikte oynatma kapalı) saklar; ikinci dondurma ilk kopyayı korur. Telefon canlı sahneyi izlemeye devam eder. `screen.show`, `lease.end` ve `system.controller {name:null}` ekran katmanını temizler. Eski durum kayıtlarında `screen` bulunmayabilir; geri yüklemede varsayılanı null olur.

## 5. Hata kodları

| Kod | Anlam |
|---|---|
| `bad_request` | Zarf geçersiz |
| `unknown_type` | Tip tanınmıyor (bağlantı kapanmaz) |
| `bad_args` | Tip biliniyor, args geçersiz |
| `forbidden` | Bu kaynak bu tipi gönderemez |
| `invalid_state` | Mevcut durumda anlamsız (ör. çalışmayan sayacı duraklatmak) |
| `lease_invalid` | Lease yok, süresi dolmuş veya başkasına ait |
| `shell_offline` | Tahtada kabuk çalışmıyor |
| `rate_limited` | Hız sınırı |
| `internal` | Beklenmeyen hata |

## 6. Tekrar ve iyimser güncelleme

- Kabuk son **256** niyet kimliğini ve ack'lerini tutar. Aynı `id` tekrar gelirse niyet **uygulanmaz**, eski ack aynen döner.
- İyimser güncelleme yalnız `content.page` ve `timer.adjust` için serbesttir; telefon ack gelmezse 3 sn sonra geri alır.

## 7. Taşıyıcılar

Zarf her taşıyıcıda aynıdır.

Telefon mobil veridedir, tahta MEB ağındadır; **ikisi asla aynı ağda değildir** (AGENTS.md D9). Tüm trafik buluttan geçer.

| Taraf | Yol | Faz |
|---|---|---|
| Tahta (taban) | `GET /v1/board/poll` (long-poll, `TP_POLL_HOLD`) + `POST /v1/board/events` | 1 |
| Tahta (hızlandırıcı) | Sunucuya WSS — yalnız `tp-netprobe` MEB ağında WebSocket'in geçtiğini gösterirse | 3 |
| Telefon | `GET /v1/controller/ws` (WebSocket, mobil veri, kısıtsız) | 1 |

Tahta hizmeti çalışan en iyi taşıyıcıyı seçer; WSS koparsa long-poll'a düşer, 10 dk'da bir WSS'yi yeniden dener.

### 7.1 Tahta HTTPS long-poll sözleşmesi (Adım 1.4)

- **Poll isteği:** Kayıtlı tahta, Ed25519 ile imzaladığı `GET /v1/board/poll?cursor=N` isteğini yollar. `N` teslim alınan son sıra numarasıdır; 0–9007199254740991 aralığında, tek ve başında sıfır bulunmayan ondalık sayıdır. Geçersiz değer 400 `{"error":"bad_cursor"}` üretir.
- **Onay ve sıralama:** Sunucu her poll başında `seq ≤ N` kayıtlarını siler. Kalan zarflardan en çok 64 tanesini sıra ile 200 `{"cursor":sonSeq,"envelopes":[...]}` olarak gönderir. 60 saniyeden eski `kind:sync` zarfları ve `type` değeri `system.` ile başlamayan `kind:intent` zarfları gönderilmez; yanıt imleci bunların sıra numarasını da geçer ve kayıtlar sonraki poll onayında silinir. `system.*` niyetleri yaş nedeniyle atlanmaz. Boş kuyruk `TP_POLL_HOLD` boyunca veya yeni kayıt gelene dek bekler, ardından 200 `{"cursor":N,"envelopes":[]}` döner. `queue_seq` sayacı kuyruk boşalsa veya sunucu yeniden başlasa da ilerler.
- **İmleç uyuşmazlığı:** `N > queue_seq` ise sunucu imzalı 409 `{"error":"cursor_ahead","cursor":queue_seq}` verir. Tahta imlecini hemen 0'a indirip `poll_cursor.json` dosyasına yazar.
- **Tahta yanıtları:** `POST /v1/board/events` gövdesi `{"envelopes":[...]}` biçiminde 1–32 geçerli `ack`/`state` zarfından oluşur (en çok 64 KiB); geçersiz istek 400 `bad_envelope`, başarılı iletim imzalı ve gövdesiz 204 üretir. Sunucu kuyruğuna yalnız `intent`/`sync` girer; tahta başına sınır 1024'tür.
- **İmza:** 200, 204 ve 409 için tek bir `X-TP-Server-Sig` zorunludur (SECURITY §3); imza isteğin yolu, tahta kimliği, zamanı ve istek imzasına bağlıdır.
- **Eşzamanlılık:** `Receive` çağrıları sıralıdır; `Send` bekleyen bir poll'u beklemez (denetim 2026-10-28, D5), yani kabuk çıktısı sunucu bekletme süresi kadar gecikmez. Tahta yanıtı paketle gelen sunucu Ed25519 açık anahtarıyla doğrulamadan kullanmaz. Diğer 4xx/5xx hata gövdelerine güvenmez. Tüm yanıtlar `Cache-Control: no-store` taşır.
- **Dayanıklılık:** Tahta imleci `<StateDir>/poll_cursor.json` içinde atomik ve 0600 izinli tutar; teslim edilen parti sonraki `Receive` öncesinde kalıcılaştırılır. Bozuk/negatif imleç 0'a çekilir ve tek uyarı yazılır. MEB 503 yanıtı kalıcı hata sayılmaz: çağıran 1–30 sn üstel ±%20 jitter gecikmesi uygular; üç ardışık hatadan sonra `EndpointSelector.Skip` sıradaki sağlıklı adrese geçer. Yol sabittir; ek rasgele yol veya query kullanılmaz.

### 7.1a Signed release wake-up (1.17b)

- GitHub sends `POST /v1/update/hook`. The endpoint is disabled with HTTP 404 unless `TP_UPDATE_HOOK_SECRET` is configured (minimum 32 characters). The raw body is limited to 1 MiB. `X-Hub-Signature-256` must be `sha256=` followed by exactly 64 lowercase hex digits and contain the HMAC-SHA256 of the unmodified body; mismatches return 401 `{"error":"bad_signature"}`. The per-IP limit is 30 requests per minute (429 after the limit).
- A verified `X-GitHub-Event: ping` returns 204 without waking boards. For `release`, only actions `published`, `released` or `edited` with a `release.tag_name` matching `^v\d+\.\d{3}$` trigger a wake-up. All other events, actions and tags return 204 without a signal. Unrecognized JSON fields are ignored. The log contains event, action and tag only, never the secret, raw body or signature.
- Each valid release advances an in-memory atomic `updateSignal` to `max(previous + 1, current Unix milliseconds)` and wakes every held board long-poll. The signal is never written to the database. The signed 200 poll response remains `{"cursor":N,"envelopes":[],"update":<int64>}` (field omitted while zero); signature verification covers `update` along with the rest of the response.
- After verifying the server's response signature, the daemon compares a nonzero `update` value with `/run/tahtapilot/update-now`. Only a changed decimal value is atomically written (0644). Write errors are logged at most once per value and do not interrupt long-poll. The systemd `tahtapilot-update.path` starts the signed updater (1.17). No URL, command, package or manifest from the webhook is trusted; the updater checks the signed manifest independently. The 1.17 two-minute timer remains the fallback.

### 7.1b Public signed-release mirror (1.18)

- `GET /v1/update/{file}` is unsigned and read-only. The only allowed names are `manifest.json`, `manifest.json.sig`, and `tahtapilot_A.BBB_amd64.deb` with a numeric major version and exactly three digits after the dot. All other names return 404.
- The server reads raw manifest and signature bytes from `https://github.com/<TP_UPDATE_REPO>/releases/latest/download/`. Both are cached in memory for 30 seconds; a valid signed GitHub release webhook invalidates the cache by advancing the existing update signal.
- A Debian package is fetched from `https://github.com/<TP_UPDATE_REPO>/releases/download/vA.BBB/tahtapilot_A.BBB_amd64.deb` and cached as-is in the `update-cache` directory beside the server's `TP_DB` file. At most three packages remain cached. `http.ServeContent` handles byte ranges, including 206 responses.
- This mirror does not verify or alter signatures, manifests or packages: the board's 1.17 updater always verifies the Ed25519 signature and SHA-256. A separate per-IP limit allows 600 requests per minute (all boards of a school share one address); subsequent requests receive 429 and `Retry-After: 60`.

### 7.1c Signed board self-test report (1.19)

- After each new installed build version, the daemon reads `/usr/share/tahtapilot/build.json` and runs nine checks in order: `version`, `server`, `clock`, `shell`, `office`, `media`, `vault`, `stage`, `system`. A matching `<StateDir>/selftest.json` version suppresses a repeated run. The marker is written atomically with mode 0600 only after a report receives a verified response.
- The `system` check reads `/var/lib/tahtapilot-update/system.json` with result `upgraded`, `paused-in-use`, `failed`, or `low-disk`. `upgraded` and `paused-in-use` pass; the detail includes `remaining` (number of packages not yet installed) and the pending restart flag when present.
- `POST /v1/board/report` uses the existing board Ed25519 request headers and anti-replay checks. The JSON body is at most 16 KiB: `{"version":"0.023","commit":"<40 lowercase hex characters>","checks":[{"name":"version","state":"passed","detail":"matched"}],"at":<Unix seconds>}`. Only the nine named checks, `passed` or `failed`, 1–9 checks and detail lengths at most 120 characters are valid. Unknown JSON fields and invalid version/commit formats return 400 `{"error":"bad_request"}`.
- Successful storage returns bodyless, D6-signed 204. The board verifies the response signature and retries failed delivery at most ten times using `PollRetryDelay`. The server retains only the last 50 reports per board in `board_reports`; insert and retention share a transaction. No report includes student, teacher, network, secret or lesson-file information.
- A server configured with `TP_GITHUB_STATUS_TOKEN` publishes one asynchronous GitHub status for the report's commit in `TP_GITHUB_STATUS_REPO` (default `bingoweb/TahtaPilot`), under context `tahta/<board name>`. The token is never sent to a board; GitHub status failures do not change the signed 204.

### 7.2 İçerik indirme saha ölçümü (Adım 1.16)

- `GET /v1/probe/blob/{name}` yalnız `1m.pdf` (1 MiB), `10m.pdf` (10 MiB), `50m.pdf` (50 MiB) ve `3m.jpg` (3 MiB) adlarını kabul eder; diğerleri 404 `not_found` döner. Bunlar ders dosyaları değil, belirlenimli ağ ölçüm gövdeleridir.
- Gövde 32 baytlık `SHA-256(name + "\n" + uint64be(blokSırası))` bloklarından oluşur ve istenen boyuta kesilir. PDF başında `%PDF-1.7\n`, JPEG başında `FF D8 FF E0` bulunur. Türler sırasıyla `application/pdf` ve `image/jpeg` olarak bildirilir; tür gizlenmez.
- `Cache-Control: no-store`, tam gövdenin SHA-256 değerini taşıyan `X-TP-SHA256`, byte-range için `206 Content-Range` ve doğru içerik uzunluğu kullanılır. Hız sınırı kayıt işleminden ayrıdır: `CF-Connecting-IP` başına dakikada 12, aşımda 429 `rate_limited` ve `Retry-After: 60`.
- Saha raporunda kontroller sırasıyla `blob1m`, `jpg3m`, `blob10m`, `blob50m` ve `range` (10 MiB dosyanın 5 MiB sonrası) olarak görünür. İndirme başına 180 sn sınır; 503'te 2 sn arayla en çok üç deneme; SHA uyuşmazlığı `sha_mismatch`, zaman aşımı `timeout`. Hız MB/s cinsinden iki ondalıkla kaydedilir. Mevcut `diagnosis` hesabı değişmez.
- Aynı saha uygulamasının `system.content` alanı çevrimdışı LibreOffice Word/PowerPoint → PDF ve GStreamer video/ses ölçümlerini; `system.media` alanı WebKit codec desteğini raporlar. Bu ölçüm erişim engelini aşmak veya içerik gönderme yöntemi seçmek için kullanılmaz.

### 7.3 Telefon WebSocket sözleşmesi (Adım 1.10a)

1. **Bağlantı:** Telefon mobil veriden `GET /v1/controller/ws` WebSocket yükseltmesi yapar. Sunucu `websocket.Accept` varsayılan köken doğrulamasını kullanır; `InsecureSkipVerify` yoktur. Her çerçeve tek JSON nesnesidir ve yalnız metin olarak en çok 16 KiB kabul edilir. Yükseltmesiz istek 426 `{"error":"websocket upgrade required"}` döner. Kabul sonrası sunucu `{"t":"challenge","nonce":"<32 rastgele bayt base64url>","serverTime":<Unix ms>}` gönderir.
2. **Kimlik:** Telefon 10 saniye içinde `{"t":"auth","devicePublicKey":"<65 bayt P-256 base64url>","signature":"<64 bayt r‖s base64url>"}` yollar. `"tahtapilot-controller-v1\n" + nonce` metninin SHA-256 özeti ECDSA P-256 ile doğrulanır; imza DER değil 32+32 bayttır. Açık anahtar `ecdh.P256().NewPublicKey` ile denetlenir. Yanlış imza, bilinmeyen, iptal edilmiş veya süresi içinde yanıt vermeyen cihaz 4401 `unauthorized` ile kapatılır.
3. **Lease:** `devices.public_key` eşleşir ve `revoked_at IS NULL`; birden fazla eşleşmede en yeni `approved_at` alınır. Tahtanın tanıdığı bir telefon o tahtanın kodunu yeniden okuttuğunda `approved_at` o anla güncellenir; böylece telefon en son kodunu okuttuğu tahtaya bağlanır (kullanıcı kararı 2026-10-31, D68). Sunucu `AcquireLease` sonrası `{"t":"ready","boardName":"<boards.name>","deviceName":"<devices.name>"}` gönderir, `{"v":1,"kind":"sync"}` zarfını tahtanın kuyruğuna ekler.
4. **Niyetler:** `{"t":"intent","env":<zarf>}` yalnız `protocol.Decode` ile geçerli `kind:intent` ise işlenir. `system.*` ve `approval.decide` → `{"t":"out","env":<ack ok:false code:"forbidden">}` ve kuyruğa eklenmez. Lease kapanmışsa §7.3 madde 5'teki neden kontrolü uygulanır; yalnız `timeout` durumunda başka açık lease yoksa aynı cihaz yeni lease alır ve niyet normal işlenir. Kuyruk doluysa `shell_offline` kodu döner. Tahta çevrimdışıysa (`last_seen_at` 60 saniyeden eskiyse) veya durum sorgusu hata verirse `shell_offline` ACK döner ve niyet kuyruğa eklenmez. Tek istisna `lease.end`: çevrimdışı olsa da `EndLease(…, "phone")` çalışır; zarf kuyruğa eklenmez, onun yerine tahta geri geldiğinde rozeti ve ekran katmanını temizlesin diye `system.controller {name:null}` kuyruğa eklenir (D138). Çevrimiçi tahtada diğer niyetlerin `env.lease` alanı sunucudaki lease kimliğiyle yazılır ve `Enqueue` edilir; `lease.end` önce `EndLease(…, "phone")`, sonra kuyruk. Niyet kimliği ACK yönlendirmesi için 2 dakika bağlantısına bağlı kalır.
5. **Yenileme ve kalp atışı:** `{"t":"sync"}` tam durum istemek için `kind:sync` zarfını kuyruğa ekler. `{"t":"ping"}` → `Heartbeat`; geçerliyse `{"t":"pong"}`. Kalp atışı geçersizse veya niyet sırasında lease kapanmışsa `ended_at` ve `end_reason` okunur: `timeout` ve tahtada başka açık lease yoksa aynı cihaz `AcquireLease` ile yeni lease alır, bağlantı sürer, `system.controller` kuyruğa eklenir ve ping `pong` döner. `replaced` veya başka açık lease bulunan `timeout` → `{"t":"replaced"}` ve 4409 `replaced`; `board` → `{"t":"ended"}` ve 4410 `ended by board`; `phone` → 1000 normal kapanış. 70 saniye boyunca veri alınmazsa okuma süresi dolar. Bilinmeyen `t` yok sayılır.
6. **Tahta çevrimiçi:** `ready` sonrasında hemen ve bağlantı boyunca her 10 saniyede `boards.last_seen_at` kontrol edilir. `now - last_seen_at ≤ 60` çevrimiçidir; ilk bildirimde ve sonuç değişince `{"t":"board","online":true|false}` gönderilir.
7. **Yönlendirme:** Tahtanın `ack` zarfı yalnız o niyetin kimliğini gönderen telefon bağlantısına, `state` zarfı yalnız tahtanın mevcut lease sahibine `{"t":"out","env":<zarf>}` ile yönlendirilir. Hedef bağlantı yoksa atılır; sunucuda reducer veya telefon durumu tutulmaz.
8. **Devir:** Aynı tahtadaki yeni sahip bağlantısı lease alınca önceki bağlantı `{"t":"replaced"}` ile bilgilendirilir ve 4409 `replaced` ile kapatılır. Telefonun bağlantısı kesildiğinde lease otomatik kapatılmaz; iki dakikalık süpürme veya yenileme durumu belirler.
9. **Web arayüzü:** `TP_WEB_DIR` boş değilse `GET /` ve tanınmayan `GET` yollarında önce temizlenmiş yoldaki doğrudan dosya `http.FileServer` ile sunulur; dosya yoksa `index.html` döner. `/v1/` ve `/healthz` SPA kapsamı dışındadır. `TP_WEB_DIR` boşken SPA sunumu yoktur.
10. **Dosya yükleme bileti (2.2):** Etkin lease sahibi telefon `{"t":"upload","ext":"pdf","size":1234,"sha256":"<64 küçük hex>"}` gönderir. Yanıt `{"t":"upload-ticket","url":"/v1/transfer/<ticket>","materialId":"<22 base64url>"}` veya aynı tahta için aynı SHA-256 ve uzantı önceden yüklüyse `{"t":"upload-dedup","materialId":"<22 base64url>"}` olur. Etkin lease yoksa `upload-error/lease_invalid`; geçersiz uzantı, boyut veya SHA için `upload-error/bad_request` döner. Tekrar bulunan içerik için tahta kuyruğuna yeni bir `system.incoming` gönderilir.

## 8. IPC: `tahtapilotd` ↔ Sahne kabuğu

- Unix soket: `/run/tahtapilot/sahne.sock` (geliştirmede `TP_IPC_SOCKET`).
- Satır sonlu JSON (NDJSON), satır başına en çok 64 KiB.
- Çerçeve: `{ "t": "<tür>", ... }`

| `t` | Yön | İçerik |
|---|---|---|
| `hello` | kabuk → hizmet | `{ shellVersion, screen? }` (optional `screen` is `"<w>x<h>@<dpr>"` in device pixels, e.g. `"1920x1080@1"`, when the shell can report it; D136) |
| `welcome` | hizmet → kabuk | `{ boardName, enrollment, snapshot?, paired?, clockOffsetMs? }` (son kayıtlı durum; `paired` yalnız durum dizini varsa `true` veya `false`; `clockOffsetMs` D46 ile, sunucu saati biliniyorsa) |
| `clock` | hizmet → kabuk | `{ clockOffsetMs }` (D46: sunucu saati − tahta saati, ms; en az 1 sn değişince) |
| `invite-request` | kabuk → hizmet | `{}` (QR daveti isteği) |
| `invite` | hizmet → kabuk | `{ url, expiresAt }` (imzalı sunucu yanıtından alınan HTTPS davet adresi) |
| `invite-error` | hizmet → kabuk | `{}` (kayıt yok veya davet alınamadı) |
| `forget-devices` | kabuk → hizmet | `{}` (tahtanın bütün telefonları unutma isteği) |
| `forget-error` | hizmet → kabuk | `{}` (kayıt yok veya unutma çağrısı başarısız) |
| `intent` | hizmet → kabuk | `{ origin: "controller"\|"system", env: <intent> }` |
| `sync` | hizmet → kabuk | `{}` (izleyici `rev` boşluğu gördü; kabuk tam `state` gönderir) |
| `out` | kabuk → hizmet | `{ env: <ack\|state> }` |
| `persist` | kabuk → hizmet | `{ snapshot }` (en çok 5 sn'de bir) |
| `decision` | kabuk → hizmet | `{ pairingId, accept }` (yalnız tahtadaki başarılı `approval.decide` sonrası) |
| `release` | kabuk → hizmet | `{}` (yalnız tahtadaki başarılı `lease.end` sonrası; sunucuya imzalı bitirme çağrısı) |
| `lab` | daemon → shell | `{ id, kind: "shot"\|"frame"\|"press"\|"reload", args }`; capture uses the X11 root window without displaying an overlay |
| `lab-shot` | shell → daemon | `{ id, seq, last, b64 }`; consecutive zero-based chunks, each standard Base64 payload at most 48 KiB |
| `lab-result` | shell → daemon | `{ id, ok, error, data }`; successful capture returns `{ width, height, bytes }`; a failed capture reports only an error code |
| `lab-console` | shell → daemon | `{ level: "error"\|"warn", msg }`; message at most 500 characters; at most 20 frames per second |

`theme` Adım 1.13'te eklenir. `persist.snapshot` en çok 60 KiB'lik tek JSON nesnesidir; `/var/lib/tahtapilot/state.json`'a (0600, atomik) yazılır, geçersizi yok sayılır. Hizmet bir çerçeveyi 2 sn'de yazamazsa kabuk bağlantısını kapatır.

Tahtadaki dokunmatik niyetler kabuğun içinde kalır (`origin: "board"`); yalnız sonuçları (`state`) dışarı çıkar.
Sunucu kuyruğundan gelen `system.` önekli niyetler `origin: "system"`, diğer niyetler `origin: "controller"` olarak kabuğa iletilir. Kaynak ataması yalnız sunucudan alınan niyetlerde yapılır.

IPC, bulut kaydı beklenmeden dinlemeye başlar. `welcome.enrollment` yerel kaydın hazır olup olmadığını bildirir; kayıt henüz tamamlanmadıysa `unregistered` olur. Kayıt diske kalıcı yazıldığında mevcut kabuk bağlantısına da `registered` içeren yeni bir `welcome` gönderilir. Bu alan aktivasyon kodunu veya anahtarı içermez; HTTP intent/state zarf sözleşmesini değiştirmez.

QR isteği için daemon, sunucunun `POST /v1/board/invite` ucuna tek bir gövdesiz, imzalı istek gönderir. Yalnızca doğrulanmış 200 yanıtı, 22 karakterlik davet kimliği ve eşleşen HTTPS adresi `invite` çerçevesine dönüşür; hata durumunda veya kayıt öncesinde `invite-error` gönderilir. Davet adresi diske yazılmaz ve günlüğe kaydedilmez. Tahtadan gelen onay `approved` olunca `owner.json` dosyasına tam olarak `{"paired":true}` ve satır sonu, atomik ve 0600 izinleriyle yazılır; bağlı kabuğa yeni `welcome.paired=true` iletilir. Daha sonraki bağlantılarda bu dosyanın varlığı `paired` alanını belirler.

Tahtadan `forget-devices` çerçevesi gelince daemon kayıtlıysa `POST /v1/board/devices/forget` çağrısını bir kez yapar. Doğrulanmış, gövdesiz 204 yanıtında `owner.json` silinir ve bağlı kabuğa `welcome.paired=false` yeniden gönderilir; kayıt yoksa veya çağrı başarısızsa `forget-error` bildirilir.

Kabukta Rust yalnız aktarıcıdır: daemon satırlarını `tp://ipc-in` olayıyla (yük: satırın kendisi, JSON dizesi) `stage` penceresine verir, `tp://ipc-out` olayındaki dizeyi tek satır olarak yazar, bağlantı durumunu `tp://ipc-status` (`true`/`false`) ile bildirir. Yeniden bağlanma 1 sn'den 30 sn'ye iki katına çıkar ve yalnız daemon'dan ilk satır alındığında sıfırlanır; böylece reddedilen bir kabuk saniyede bir yeniden denemez (denetim 2026-10-29, D7). Hizmet bir niyeti ancak o bağlantı `hello` gönderdikten sonra iletir; öncesinde `ForwardIntent` `ErrShellOffline` döner (D8). `hello` gönderimi ve çerçeve ayrıştırması sahnededir.

Sahne açılışta ve her yeniden bağlanmada `hello` gönderir. `welcome.snapshot` sahnedeki durumdan yeniyse benimsenir; ardından sahne tam `state` anlık görüntüsünü `out` ile yollar. Yerel niyetlerin `ack`'ı dışarı çıkmaz, `state` yamaları çıkar. `persist` yalnız `rev` değiştiyse ve en çok 5 sn'de bir gönderilir.

## 9. Tahta kaydı (HTTP, Adım 1.2)

Sözleşme: `contracts/schema/enrollment.schema.json`; Go ve TS ortak örnekleri `contracts/fixtures/enrollment.json`. Bu HTTP mesajları intent/state zarfı değildir.

- `POST /v1/board/enroll`, `Content-Type: application/json`; gövde `{ activationCode, publicKey, name }`. Açık anahtar Ed25519'un 32 baytlık ham anahtarı, base64url (padding yok, kanonik gösterim). Kod 1–256, ad 1–128 Unicode karakteridir; boşluklardan oluşan ad reddedilir. Gövde sınırı 4096 bayttır; bilinmeyen/eksik alan kabul edilmez.
- HTTP 200 yanıtı `{ boardId, serverPublicKey }`. `boardId`, ham tahta açık anahtarının SHA-256 özetinin 64 karakterlik küçük harfli hex gösterimidir. Sunucu açık anahtarı aynı base64url biçimindedir. Özel anahtar yanıtlanmaz.
- D4 / ADR 0007: güvenilen sunucu anahtarı `TP_SERVER_PUBKEY` ile paketle gelir. Eksik/geçersiz anahtar yapılandırma hatasıdır; kayıt isteği gönderilmez. Yanıttaki `serverPublicKey` ham 32 baytta sabit zamanlı karşılaştırılır; eşit değilse `server_key.json` yazılmaz. Yeniden açılışta yerel kayıt da bu değerle eşleşmelidir; otomatik anahtar benimseme veya yeniden kayıt yoktur. `.deb` üretimi anahtarı otomatik gömer; öğretmene anahtar girişi yaptırılmaz.
- Kayıt DB'ye yazıldıktan sonra yanıtlanır. Aynı açık anahtarla yeniden kayıt aynı kimliği döndürür; görünen ad ve ilk kayıt zamanı değiştirilmez. Ağ/çökme sonrası aynı kimlikle güvenle denenebilir.
- ADR 0011: Sunucuda `TP_ENROLLMENT_MODE=code` (varsayılan) ise `TP_ACTIVATION_CODE` boşken 503 `enrollment_disabled`; yanlış kod 401 `unauthorized`. `TP_ENROLLMENT_MODE=open` ise kod karşılaştırılmaz ancak yukarıdaki 1–256 karakterlik alan zorunludur; yeni anahtar yalnız `TP_MAX_BOARDS` (varsayılan 200, 1–100000) sınırının altındayken kaydedilir, doluysa 503 `enrollment_full` döner; kayıtlı anahtar aynı `boardId` ile yeniden kaydolabilir. Tahta `TP_ACTIVATION_CODE=open` gizli olmayan değerini gönderir. Yanlış gövde 400, fazla büyük gövde 413, yanlış içerik türü 415; iki kipte de hız sınırı 429 `rate_limited` ve `Retry-After: 60`.
- Enroll dışındaki tahta uçlarında `docs/SECURITY.md` §3 imzası gerekir. İmzalanan `PATH`, escape edilmiş yol **ve ham query string**dir (`URL.RequestURI()`); örneğin `/v1/board/poll?cursor=7`. HTTP metodu da imzaya girer. Gövdenin birebir baytları doğrulanır, sonra işleyiciye geri verilir.
- Adım 1.4'te `poll` ve `events` geçerli imzadan sonra §7.1'i uygular; `invite` Adım 1.7a'dan beri gövdesiz imzalı istekle 60 sn'lik tek kullanımlık davet üretir (200, imzalı `{invite,url,expiresAt}`); gövdeli istek 400'dür. İmzasız/geçersiz/tekrar istek 401'dir.
- Adım 1.9: `POST /v1/board/lease/end` yalnız tahtadan imzalı, gövdesiz istektir; mevcut kontrol hakkını düşürür. Açık lease yoksa da 204 (D6 imzalı, gövdesiz) döner. İstek gövdesi varsa 400 `{"error":"bad_request"}`, imza yoksa/geçersizse 401 döner.
- D35: `POST /v1/board/devices/forget` yalnız `withBoardAuth` ile doğrulanmış tahtadan, gövdesiz POST kabul eder. Tek işlemde bu tahtanın etkin cihazları `revoked_at` ile iptal edilir, açık lease `board` nedeniyle sonlandırılır, bekleyen onaylar reddedilir, kullanılmamış davetler silinir. Bağlı telefon 4401 ile kapatılır, `system.controller` `name:null` kuyruğa eklenir. Başarıda D6 imzalı, gövdesiz 204; gövdeli istekte 400 `bad_request`, imzasız istekte 401 döner.

Adım 1.8b eşleştirme HTTP uçları:

| Uç | İstek ve doğrulama | Başarı | Hata |
|---|---|---|---|
| `POST /v1/pair/redeem` | Telefon; `{invite,devicePublicKey,deviceName}`, en çok 4096 bayt; 22 karakterlik davet, padding'siz 65 bayt P-256 anahtar, 1–40 UTF-16 birimi ad; IP başına dakikada 5 (kayıttan ayrı) | 200 `{pairingId,status}` (`pending_approval` veya kayıtlı etkin cihaz için `approved`) | 400 `bad_request`; bilinmeyen/kullanılmış/süresi geçmiş davet 410 `invite_gone`; hız sınırı 429 `rate_limited`; kuyruk hatası 503 `board_unavailable` |
| `GET /v1/pair/status/{pairingId}` | Telefon; 22 karakterlik eşleştirme kimliği | 200 `{status}`: `pending_approval`, `approved`, `rejected` veya 300 sn sonrası `expired` | Geçersiz/bilinmeyen kimlik 404 `not_found` |
| `POST /v1/board/pairing/decide` | Tahta; imzalı `{pairingId,accept}`; yalnız eşleştirmenin ait olduğu tahta karar verir | 200, D6 imzalı `{status}` (`approved` veya `rejected`) | 400 `bad_request`; yabancı/bilinmeyen eşleştirme 404 `not_found`; zaman aşımı 409 `expired`; tekrar karar 409 `already_decided` |

İlk eşleştirmede sunucu `system.approval` niyetini tahta kuyruğuna yazar; cihaz yalnız tahtadaki karar sonrasında kaydedilir.
- Adım 1.3 istemcisi başarı yanıtını aynı iki alanla `TP_STATE_DIR/server_key.json` içine atomik kaydeder. Dosya yerel `identity.json` ile eşleşiyorsa ikinci açılışta POST atlanır. Yanıt kaybolur veya yerel yazma başarısız olursa kayıt tamamlanmış sayılmaz; sonraki deneme aynı diskteki tahta anahtarıyla yapılır.
- Daemon ağ/geçici kayıt hatalarında aynı kimlikle içeriden yeniden dener: 1 saniyeden başlayan ve 60 saniyede sınırlanan üstel taban aralığına ±%20 jitter uygulanır. Her denemede uç nokta seçimi yenilenir. HTTP 401/403 kalıcı aktivasyon reddidir; tek hata logundan sonra IPC açık tutulur ve yeniden kayıt denenmeden iptal/yeniden başlatma beklenir. Bozuk/uyuşmayan yerel durum ve geçersiz yapılandırma süreç hatasıdır.
- İstemci yalnız HTTP 200 + `application/json` + geçerli ve kendisine ait kayıt yanıtını kabul eder. 401/429/5xx, yanlış içerik türü, farklı boardId, bozuk/ek alanlı/4096 baytı aşan yanıt kayıt dosyası oluşturmaz. Sözleşme alanları değişmedi; mevcut Go/TS kayıt tipleri kullanılır.

## 10. Dosya aktarımı (Adım 2.2)

- **Geçici saklama:** `TP_SPOOL_DIR` boşsa `TP_DB` dosyasının yanındaki `spool/` kullanılır (0700). Her içerik tahta kimliğinin ilk 16 hex hanesinin altına `<materialId>.<ext>` olarak kaydedilir; `materialId` 16 rastgele baytın 22 karakterlik base64url karşılığıdır. Veritabanında dosya tablosu tutulmaz; sunucu açılışında dizin ve dosya zamanları taranır. Sekiz saatlik saklama süresi ve beş dakikalık süpürme vardır.
- **Alan sınırları:** Dosya başına en çok 90 MiB (94371840 bayt), bir tahta için en çok 300 MiB, toplamda en çok 1 GiB. Alan gerekli olduğunda önce süresi dolan, ardından en eski dosyalar temizlenir; yer açılamazsa `spool_full` (HTTP 507) döner.
- **Yükleme:** Geçerli telefon lease'i olan WebSocket istemcisi bilet alır; `PUT /v1/transfer/{ticket}` için bilet beş dakika ve bir kullanım geçerlidir. Tek cihaz aynı anda bir dosya gönderebilir (429 `busy`). Kaybolmuş bilet 410 `ticket_gone`, yanlış `Content-Length` 400, ilk 512 bayt dosya imzası yanlışsa 415 `unsupported_type`, gövde boyu veya SHA-256 uyuşmazlığı 422 `checksum` döner. Akış önce `.part` dosyasına yazılır; hatalarda silinir. Başarı 201 `{materialId}` ve tahta kuyruğuna yeni ID, `baseRev:0`, `type:system.incoming`, `args:{materialId,ext,size,sha256}` niyeti üretir.
- **Tekrarsız gönderim:** Aynı tahtaya aynı SHA-256 ve uzantılı dosya yeniden gönderilirse `upload-dedup` mevcut `materialId` ile döner; yeni dosya yazılmaz ama `system.incoming` tahtaya yeniden iletilir. Yalnız `contracts/README.md` dosyasındaki PDF, Office, resim, video ve ses uzantıları geçerlidir. Sunucu dosyayı açmaz veya dönüştürmez; dosya adını kaydetmez ya da loglamaz.
- **Tahtadan indirme:** `GET /v1/board/material/{materialId}` yalnız var olan `withBoardAuth` imzasıyla kabul edilir; yolun sorgu dizgesi yoktur. Dosya yalnız imzanın ait olduğu tahtaya sunulur. Yabancı dosya 404 `not_found`, imzasız istek 401'dir. `http.ServeContent` tam indirme ve `Range` için 206 döndürür (`Content-Length`, `Content-Range`, `Accept-Ranges`). Başlıklar `Content-Type: application/octet-stream` ve `Cache-Control: no-store` olur. İndirilen gövde **D6 imzasıyla ayrıca imzalanmaz**; tahta SHA-256 bütünlüğünü zaten imzalı long-poll'dan gelen `system.incoming.sha256` ile denetler.

## 11. Uzaktan laboratuvar (ADR 0014, Adım 1.31)

Laboratuvar yeni bir bağlantı açmaz; tahtanın imzalı long-poll'unu kullanır.

- **Poll:** `lab=1` sorgu parametresiyle gelen poll yanıtına `lab` alanı eklenir: tahtanın teslim edilmemiş ya da yeniden gönderilecek komutları, en eskiden başlayarak en çok 8 tane, her biri `{"id","kind","args","at"}`. Bekleyen bir laboratuvar komutu varken poll bekletilmez; yeni komut bekleyen poll'u uyandırır. Sonuç gelmeyen komut 120 sn sonra yeniden gönderilir, en çok 3 kez; sonra `expired`. Hiç teslim edilmeyen komut 10 dakika sonra `expired` olur.
- **Türler:** `shot`, `live` (`seconds` 0–600), `info`, `logs` (`lines` 1–500), `selftest`, `press` (yalnız `LAB_TARGETS`), `reload`, `intent`. `intent` poll'un `lab` alanına girmez: telefon niyetiyle aynı zarf olarak (`id` = komut kimliği) tahta kuyruğuna eklenir; tahtanın `ack`'i komutu bitirir ve telefona gönderilmez.
- **Tahta → sunucu (imzalı):** `POST /v1/board/lab/result` gövde `{"id","ok","error","data"}` (≤ 64 KiB, `error` `^[a-z_]{1,32}$`) → 204. `POST /v1/board/lab/shot?id=<id>&part=full|live` gövde JPEG (`FF D8 FF` ile başlar; tam görüntü ≤ 4 MiB, canlı kare ≤ 200 KiB) → 204. Yalnız bu yol 4 MiB gövde kabul eder; diğer imzalı yollar 64 KiB'de kalır.
- **Geliştirici API'si:** `/v1/lab/…` yolları yalnız `Authorization: Bearer <TP_LAB_TOKEN>` ile açılır; değişken boşsa hepsi 404 döner.
- **Durum:** `GET /v1/lab/boards/{board}/state` tek bir `BoardState` JSON belgesi döndürür (`200`, `X-TP-Rev`, `Cache-Control: no-store`). Sunucu, son `snapshot` üzerine ardışık `patch` yamalarını uygular. Durum bilinmiyorsa, revizyon atlanmışsa veya yama geçersizse `404 {"error":"no_state"}` döner ve en sık 10 saniyede bir tahta kuyruğuna `sync` ekler. Laboratuvar `intent` için `baseRev` geçersiz durumda 0 olur.
- **Komut bekleyicileri:** `GET /v1/lab/commands/{id}?wait=<seconds>` sırasında açılan bekleyici, komut tamamlandığında, bulunamadığında veya bekleme süresi dolduğunda serbest bırakılır.

## 12. Durum modeli 2: Pardus yönetimi (ADR 0020, Faz 5)

Rust tahta hizmeti zarfı değiştirmez (`"v": 1`); niyet tipleri ve durum gövdesi değişir. Şema `contracts/schema/v2/`, örnekler `contracts/fixtures/v2/` altındadır. ajv (`scripts/validate-contracts.mjs`), Rust (`board/crates/tp-protocol/src/v2.rs`) ve TypeScript (`packages/protocol/src/v2.ts`) aynı örneklerle sınanır. Bölüm 3, 4 ve 8 eski Go/Tauri tahtası için geçerlidir ve 5.9'da kalkar.

**Durum** (her alan her zaman bulunur, yoksa `null`): `model: 2`, `rev`, `controller`, `incoming` (`downloading` ya da `failed` + `reason`: download/checksum/unsupported/open), `open` (`materialId`, `kind`), `focus` (`window`, `kind`, `fullscreen`), `windows` (en çok 30: `id`, `kind`, `app`, `minimized`), `media` (`status`, isteğe bağlı `positionMs`, `lengthMs`), `audio` (`volume` 0–150, `muted`), `screen` (`seq` ≥ 1, `at` ms, `live`), `power` (`canPowerOff`, `canReboot`, `pending: {action: off|reboot, at}`). Program türü (`kind`): pdf, slides, document, sheet, image, media, browser, other. Pencere kimliği 1–8 küçük hex hanedir. Pencere başlığı, dosya adı ve yolu durumda hiç bulunmaz.

| Tip | args | Kimden |
|---|---|---|
| `file.open` | `{materialId}` | telefon |
| `link.open` | `{url}` yalnız HTTP/HTTPS, en çok 2048 karakter | telefon |
| `program.act` | `{action}`: next, prev, first, last, zoomIn, zoomOut, zoomFit, fullscreen, play, pause, toggle, seekBack, seekForward, close | telefon |
| `window.focus` / `window.minimize` / `window.close` | `{id}` | telefon |
| `desktop.show` / `screen.lock` | `{}` | telefon |
| `audio.set` | `{volume?: 0…100, muted?: boolean}`, en az biri | telefon |
| `app.launch` | `{app}` yalnız şemadaki 20 programdan biri, tahtada kuruluysa | telefon |
| `power.off` / `power.reboot` / `power.cancel` | `{}`; tahta 30 sn geri sayımlı bildirim gösterir | telefon |
| `screen.view` | `{live: boolean}` | telefon |
| `lease.end` | `{}` | telefon |
| `system.controller` | model 1 ile aynı | yalnız sunucu |
| `system.incoming` | model 1 ile aynı | yalnız sunucu |
| `system.approval` | `{pairingId, deviceName ≤ 40, code: 4 rakam}` bildirimi açar; `{pairingId, outcome: approved\|rejected}` yalnız o bildirimi kapatır; tahta bildirimi 5 dk sonra kendisi de kapatır | yalnız sunucu |

Tahta model 1 tiplerini (`content.*`, `timer.*` …) `unknown_type` ile reddeder. Bir tam sayı Rust tarafında `35.0` gibi kesirli yazılırsa reddedilir.

**Sunucu** (Go, iki modeli birlikte taşır):
- **Model bayrağı:** Rust hizmeti poll isteğine `model=2` ekler (imzalı URI'nin parçası). Sunucu tahtanın modelini `boards.state_model`'e yazar; bayraksız poll modeli 1'e döndürür (Go hizmetine geri dönen tahta). `model` için başka değer ya da iki kez yazılması `400 bad_cursor`'dır.
- **Kodla eşleşme:** Model 2 tahtada `POST /v1/pair/redeem` yanıtı `{"pairingId","status":"pending_approval","confirm":"code"}` olur ve `system.approval` args'ına 4 haneli rastgele `code` eklenir. Kod veritabanında yalnız eşleşmeye bağlı SHA-256 özeti olarak durur. `POST /v1/pair/confirm {pairingId, code}` (en çok 4096 bayt, bilinmeyen alan yok, kod tam 4 rakam; adres başına dakikada 5 istek, ayrı kova): doğru kod `200 {"status":"approved"}` ve cihaz kaydı; yanlış kod `403 {"error":"wrong_code","left":n}`, üçüncü yanlışta eşleşme `rejected` olur. Kapanmış eşleşme `409 {"error":"already_decided","status"}`, süresi dolmuş `409 expired`, kodsuz (model 1) eşleşme `409 no_code`, bilinmeyen `404`. Onayda ve retde tahta kuyruğuna `system.approval {pairingId, outcome}` eklenir (telefon bağlantıyı kopardıysa da). Tahtanın `POST /v1/board/pairing/decide` çağrısı kodlu eşleşmede yalnız reddedebilir: `accept:true` imzalı `409 {"error":"code_required"}`.
- **Ekran karesi:** `POST /v1/board/frame?seq=<1…2^53-1>` (imzalı, gövde JPEG `FF D8 FF` ile başlar, en çok 200 KiB; başka sorgu parametresi yok). Sunucu kareyi saklamaz; etkin lease sahibinin telefon WebSocket'ine ikili ileti olarak gönderir: 8 bayt büyük sonlu `seq`, ardından JPEG. Her bağlantının tek kare yazıcısı yalnız en yeni kareyi tutar (yazma süresi en çok 4 sn; durum iletisi yazıcıyı 8 sn bekler). Yanıt imzalı `204`; bağlı lease sahibi yoksa imzalı `409 {"error":"no_viewer"}`. Tahta başına 60 karelik kova 2 sn'de bir dolar; boşsa (reddedilen kareler de sayılır) imzalı `429 {"error":"rate_limited"}` ve `Retry-After` saniyesi. Tekrar önbelleğinin sınırı `max(16384, TP_MAX_BOARDS × (60 + 180 + 64))`, en çok 2^20 (yaklaşık 3000 tahta tam hızda); dolarsa imzalı istekler `503 busy` olur.


## 13. Ajan soketi, model 2: `tahtapilotd` ↔ masaüstü ajanı (Faz 5)

Rust hizmeti ile öğretmen oturumundaki masaüstü ajanı (`tahtapilot-masaustu`, Adım 5.5) `TP_IPC_SOCKET` Unix soketinden konuşur. Soket dosyası 0666'dır; asıl kapı eş kimliğidir: bağlanan sürecin `SO_PEERCRED` kullanıcısı seat0'daki etkin, yerel X11 oturumunun kullanıcısı olmalıdır (`loginctl`, `LC_ALL=C`, 2 sn; `TP_DEV=1` yalnız geliştirmede her yerel kullanıcıya izin verir). Her bağlantı kendi görevinde denetlenir ve `loginctl` cevabı 2 sn boyunca bütün bağlantılar için geçerlidir; soketi bağlantıyla boğan yerel bir kullanıcı gerçek ajanı bekletemez. Soket kurulamazsa hizmet durur ve systemd onu yeniden başlatır. Aynı anda tek ajan bağlıdır; yenisi gelince eskisinin işleri `shell_offline` ile düşer ve bağlantısı kapanır.

Satır sonlu JSON, her satır bir nesne ve `t` alanı türünü söyler. Ajan satırı en çok 320 KiB (ekran karesi için), hizmet satırı en çok 64 KiB. Hizmet bir satırı 2 sn'de yazamazsa bağlantıyı kapatır; hizmet ajanı hiç beklemez (kuyruğu dolarsa ileti düşer). İlk satır `hello` değilse, satır bozuksa ya da bilinmeyen alan taşıyorsa bağlantı kapanır.

| `t` | Yön | İçerik |
|---|---|---|
| `hello` | ajan → hizmet | `{version}` (1–64 karakter) |
| `welcome` | hizmet → ajan | `{version, boardName, enrolled}` |
| `do` | hizmet → ajan | `{id, type, args, path?}`: model 2 niyeti; `file.open`'da `path` kasadaki dosyanın mutlak yoludur. `system.controller` ve `system.approval` da bildirim için `do` ile gelir, bunlar `done` beklemez |
| `done` | ajan → hizmet | `{id, ok, error?, kind?}`: `error` `bad_args`, `invalid_state` ya da başka bir şey (`internal` sayılır); `kind` başarılı `file.open`'da dosyayı açan programın türü |
| `facts` | ajan → hizmet | `{facts: {focus?, windows?, media?, audio?, power?, open?}}`: bulunan her anahtar durumun o parçasını değiştirir, `null` temizler; `open` yalnız `null` olabilir (program kapandı). Kuralı bozan rapor bütünüyle yok sayılır |
| `frame` | ajan → hizmet | `{jpeg}`: standart Base64, en çok 200 KiB JPEG; sıra numarasını hizmet verir, aynı anda tek kare yolda olur ve bekleyen yalnız en yenisidir |
| `live-stop` | hizmet → ajan | `{}`: izleyen telefon yok (409) ya da kare kovası boş (429); canlı gönderim durur |
| `pair-reject` | ajan → hizmet | `{pairingId}`: bildirimdeki "Reddet"; hizmet `POST /v1/board/pairing/decide` ile `accept:false` gönderir |
| `invite-request` | ajan → hizmet | `{}`: "Telefonla bağlan"; cevap `invite {url, expiresAt}` ya da `invite-error {}` |
| `forget-request` | ajan → hizmet | `{}`: "Telefonları unut"; hizmet `POST /v1/board/devices/forget` gönderir, cevap `forget-done {}` ya da `forget-error {}` |
| `release-request` | ajan → hizmet | `{}`: "Denetimi bitir"; hizmet `POST /v1/board/lease/end` gönderir (üç deneme); yeni denetçi `system.controller` ile gelir. `pair-reject`, `invite-request`, `forget-request` ve `release-request` türlerinin her birinden aynı anda tek sunucu çağrısı yürür; o sürede gelen aynı istek düşer |
| `lab` | hizmet → ajan | `{id, kind}`: laboratuvar işi; `kind` `shot` (tam ekran, en çok 4 MiB), `frame` (canlı kare, en çok 200 KiB) ya da `probe` (masaüstü bilgileri). Canlı karenin `id`'si komut kimliğine `.<sıra>` eklenmiş hâlidir; ajan `lab-shot` ve `lab-result`'ta bu `id`'yi aynen döndürür |
| `lab-shot` | ajan → hizmet | `{id, seq, last, b64}`: ekran görüntüsünün sıradaki parçası; `seq` 0'dan ardışık, her parça en çok 48 KiB standart Base64 |
| `lab-result` | ajan → hizmet | `{id, ok, error?, data?}`: işin sonu; `error` `^[a-z_]{1,32}$` (değilse `capture_failed`), görüntü işinde son parça gelmeden başarı `bad_shot` sayılır |

**Niyetler.** Hizmet her telefon niyetini `tp_protocol::v2::parse_intent` ile denetler: bilinmeyen tür (model 1 türleri dahil) `unknown_type`, bozuk argüman `bad_args` ack'ı alır. Son 256 niyet kimliği saklanır; tekrar gelen niyet uygulanmaz, ack'ı aynen tekrarlanır. `lease.end` hizmette biter (`ok`). `file.open` kasada dosya yoksa `invalid_state` alır. Diğerleri `do` ile ajana gider: ajan yoksa `shell_offline`, 15 sn'de `done` gelmezse `internal`. Başarılı `done` önce durumu yayınlar, sonra aynı `rev` ile `ok` ack'ını yollar. Sunucunun `system.*` niyetlerine ack gönderilmez.

**Durum.** Hizmet durum modeli 2'nin sahibidir ve yalnız tam görüntü (`snapshot`) yayınlar; her değişiklikte `rev` bir artar ve yayından önce `State::check` çalışır. `rev` ve kare sırası açılışta saatten (Unix ms) başlar, böylece yeniden başlatma onları geri götürmez. `sync` gelince o anki görüntü yeniden gönderilir. Ajan kopunca ajanın parçaları (`focus`, `windows`, `media`, `audio`, `power`) boşalır ve `screen.live` `false` olur. Olaylar sırayla, en çok 32 zarf ve 64 KiB'lık partilerle gider. Sunucu yokken ya da yavaşken gönderici yeni olayları almayı sürdürür, hizmet hiç beklemez: kuyrukta yalnız en yeni durum kalır ve ilk durumun yerine geçer (hiçbir ack izlediği durumdan önce gitmez); kuyruk 256 olayı aşarsa en eski ack'lar düşer.

**Dosya.** `system.incoming` gelince hizmet dosyayı imzalı `GET /v1/board/material/{id}` ile `.part/` içine indirir (kesilirse `Range` ile kaldığı yerden, en çok altı deneme), boyutu ve SHA-256'yı denetler ve `<id>.<ext>` olarak (0644) kasaya taşır. Bu sürede `incoming` `downloading` olur; hata `failed` + `download` ya da `checksum` verir. Dosya hazır olunca hizmet kendiliğinden `file.open`'ı ajana gönderir: başarıda `incoming` boşalır ve `open` dolar, başarısızlıkta `failed` + `open` olur; ajan yoksa `incoming` boşalır ve telefon dosyayı sonra açabilir. Kasa yedi gün ve 2 GiB ile sınırlıdır; yarım indirmeler bu sınıra sayılır ve bir gün dokunulmazsa silinir. Süpürme indirmeden sonra çalışır, hatası yalnız günlüğe yazılır. Dönüştürme yoktur, her dosya kendi programında açılır.

**Laboratuvar, öz sınama, durum.** Laboratuvar komutları (§11) hizmette çalışır: `info`, `logs` (hizmetin son 1000 günlük satırı), `journal`, `selftest`, `live`; `shot`, `probe` ve canlı kareler yukarıdaki `lab` işiyle ajana gider (20 sn; ajan bu sürede koparsa iş hemen `shell_offline` olur); model 2'de sahne olmadığından `press` ve `reload` `unsupported` döner. `logs` ve `journal` en eski satırdan kesilerek 48 KiB'a sığdırılır (`truncated: true`); 64 KiB'ı aşan her cevap yerine `too_large` hatası gider. Aynı komut kimliği bir kez çalışır, tekrarında saklı cevap yeniden gönderilir (son 64). Öz sınama her sürümde bir kez, sunucu yeni bir istek numarası (poll'daki `selftest`, Unix sn) verdiğinde ve laboratuvar istediğinde çalışır; sunucu istekleri `selftest-request.json`'daki son numaradan büyükse ve rapor ulaştıysa işlenmiş sayılır, laboratuvar çalıştırmaları bu numaraya dokunmaz. Rapor 4xx alırsa bırakılır, öteki hatalarda on denemeye kadar yinelenir; denetimleri `version`, `server`, `clock`, `shell` (ajan bağlı mı), `vault`, `system`'dir, sonuç `POST /v1/board/report` ile gider. Hizmet 30 sn'de bir ve telefon denetimi değiştiğinde `/run/tahtapilot/status.json` (`{version, at, inUse}`) yazar ve denetçiyi `controller.json`'a saklar; yeniden başlayan hizmet sunucu cevap verene dek bu denetçiyle başlar, güncelleyiciler ders ortasında çalışmaz; poll'daki güncelleme sinyali değişince `/run/tahtapilot/update-now` dosyasına yazılır.

**Masaüstü ajanı.** `tahtapilot-masaustu` öğretmenin X11 oturumunda çalışır ve soket kapanınca 1 sn'den 30 sn'ye büyüyen aralıklarla yeniden bağlanır; X oturumu bitince kendisi de biter. İleti türleri iki uçta da `tp_protocol::agent` içindedir. Pencereleri yalnız EWMH istemci iletileriyle, tuşları XTEST ile sürer; `xdotool` ve `wmctrl` kullanılmaz. Durumdaki pencereler `_NET_CLIENT_LIST` içinden türü normal (ya da iletişim kutusu) olan ve görev çubuğundan gizlenmemiş istemcilerdir; telefon yalnız bu pencerelere dokunabilir, listede olmayan kimlik `invalid_state` alır. Program türü `WM_CLASS` değerinden çıkar; `program.act` etkin pencerenin türüne göre tuşa çevrilir (Evince, ONLYOFFICE ve Impress, Writer, Calc, Ristretto, tarayıcı; yakınlaştırma klavye düzeninden bağımsız olsun diye sayısal tuş takımının `+` ve `-` tuşlarıyla; Writer ve Calc'ta bu tuşlar belgeyi değiştirdiğinden yakınlaştırma yoktur), `close` her türde `_NET_CLOSE_WINDOW`'dur, programın yapamadığı eylem `invalid_state` alır. Etkin pencere tanınan bir program değilse (tahtada her şeyin üstünde duran Pardus Kalem gibi) eylem en yeni görünür tanınan programa gider; ajan önce onu etkinleştirir. Masaüstü gösteriliyorsa `invalid_state`. `file.open` dosyayı `gio open` ile açar (başlatılan program çıktıyı tutmasın diye çıktı alınmaz, yalnız çıkış kodu beklenir), türü `xdg-mime`'ın varsayılan programından (yoksa uzantıdan) bulur; o türden pencere 15 sn içinde görünmez ya da sonra kapanırsa ajan `open: null` bildirir. `app.launch` programın `.desktop` dosyasını XDG dizinlerinde arar ve `gio launch` ile başlatır; kurulu değilse `invalid_state`. Ses `pactl` ile okunur ve ayarlanır, `pactl subscribe` her değişikliği bildirir; kilit `cinnamon-screensaver-command --lock`'tır. Olgular yalnız değişen parçalarıyla gider ve en geç 10 sn'de bir yeniden okunur. Her başarılı eylemden 0,6 sn sonra bir kare, `screen.view {live: true}` ile 60 sn boyunca saniyede bir kare gider; kareler 960 px genişliğinde JPEG'dir ve sığmazsa kalite düşürülür, aynı anda tek kare çekilir. Laboratuvar görüntüsü 1920 px'tir. Ajan bağlantısı koparsa hizmet açık dosya bilgisini de siler: yeni ajan o programın ne zaman kapandığını bilemez. Ajan bağlantı kopunca açtığı bütün bildirimleri kapatır.

**Masaüstü ajanı: D-Bus.** Bildirimler `org.freedesktop.Notifications` ile gider (gönderen "TahtaPilot", metindeki `<`, `>`, `&` kaçırılır; telefonun verdiği adlardan denetim ve yön değiştirme karakterleri atılır); düğmelere basılması ve kapanma sinyalleri ajana döner, başka bir bağlantının bildirimine basmak bir şey yapmaz. Hizmete bağlı değilken menü kısayolu "TahtaPilot hizmetine ulaşılamıyor" bildirimini gösterir, öteki olaylar atılır; dolu kuyrukta olay düşer, veriyolu bağlantısı beklemez.
- `system.approval {pairingId, deviceName, code}`: acil bildirim "‘<cihaz>’ bağlanmak istiyor. Telefona şu kodu yaz: <kod>", "Reddet" düğmesiyle (`pair-reject`). Aynı eşleşme için gelen yeni istek bildirimi değiştirir; `{pairingId, outcome}` bildirimi kapatır, onayda "Telefon bağlandı" bildirimi çıkar; 5 dakikada kendiliğinden kapanır.
- `system.controller {name}`: "‘<ad>’ bu tahtayı yönetiyor." ve "Denetimi bitir" (`release-request`); `null` bildirimi kapatır. `system.incoming` bildirim göstermez.
- Ajanın oturumdaki ilk kayıtlı `welcome`'ı "TahtaPilot hazır" bildirimini "QR’ı göster" düğmesiyle açar.
- "Telefonla bağlan" (menü ya da "QR’ı göster") `invite-request` gönderir; gelen davet QR olarak (PNG, beyaz zemin üstüne siyah, en az 8 px modül, 4 modül boşluk) `$XDG_RUNTIME_DIR/tahtapilot/baglan.png` dosyasına (dizin 0700, dosya 0600, yeni dosya yerine taşınarak) yazılır ve ilk kez varsayılan resim görüntüleyicide açılır. Davetler 60 sn geçerli olduğundan ajan 3 dakika boyunca 50 sn'de bir yeni davet ister ve dosyayı yeniler. Bu sırada yeniden basmak yeni pencere açmaz, açık QR penceresini öne getirip süreyi uzatır. Süre dolunca, eşleşme onaylanınca ya da `invite-error` gelince ajan açtığı görüntüleyici penceresini (açılıştan sonra beliren yeni resim penceresi) kapatır; süre dolduysa "Bağlantı kodunun süresi doldu" bildirimi çıkar. Görüntüleyicinin değişen dosyayı yeniden okuyup okumadığı tahtada ölçülecek.
- "Telefonları unut" önce "Telefonlar unutulsun mu?" bildirimini "Unut" ve "Vazgeç" düğmeleriyle gösterir; "Unut" `forget-request` gönderir, `forget-done` ve `forget-error` birer bildirimle söylenir. "Denetimi bitir" doğrudan `release-request` gönderir.
- Menü kısayolları `tahtapilot-masaustu baglan|unut|birak` komutlarıdır (`board/tahtapilot-masaustu/menu/`): ajanın oturum veriyolundaki `tr.org.tahtapilot.Masaustu` adına, `/tr/org/tahtapilot/Masaustu` nesnesinin `tr.org.tahtapilot.Masaustu1` arayüzünde `Connect`, `Forget`, `Release` çağrısı yaparlar; ajan çalışmıyorsa "TahtaPilot çalışmıyor" bildirimi çıkar. Ad başka bir ajandaysa ajan kısayolsuz çalışır.
- Güç: `canPowerOff` ve `canReboot` logind'in `CanPowerOff`/`CanReboot` cevabı yalnız `yes` iken doğrudur. `power.off`/`power.reboot` izin yoksa ya da bir geri sayım sürüyorsa `invalid_state` alır; bildirim gösterilemezse hiçbir şey yapılmaz (`notify_failed`). Aksi hâlde kalıcı acil bildirim "Tahta kapanıyor" ya da "Tahta yeniden başlıyor", "İptal" düğmesiyle açılır, `pending {action, at}` bildirilir ve 30 sn sonra logind `PowerOff(false)`/`Reboot(false)` çağrılır. Bildirim 5 sn'de bir kalan saniyeyi gösterecek biçimde yenilenir; kapatılmış ya da kaybolmuşsa yeniden açılır. "İptal" ya da `power.cancel` geri sayımı durdurur (`power.cancel` geri sayım yokken de başarılıdır); bildirimi kapatmak durdurmaz. Hizmet bağlantısı koparsa geri sayım durur ve bildirim kapanır. Çağrı başarısız olursa "Tahta kapatılamadı" ya da "Tahta yeniden başlatılamadı" bildirimi çıkar.
- Medya: medya penceresinin (eylemin hedefi, yoksa en yeni görünür medya penceresi) `_NET_WM_PID` süreciyle aynı süreçteki MPRIS oynatıcısını (`GetConnectionUnixProcessID`) `media {status, positionMs, lengthMs}` olarak bildirir, başka sekmede çalan bir tarayıcıyı değil; medya penceresi yoksa `media: null`; bir oynatıcı gelince, gidince ya da özelliği değişince ve en geç 10 sn'de bir yeniden okunur. Medya türündeki `play`, `pause`, `toggle`, `next`, `prev` MPRIS ile yapılır; MPRIS oynatıcısı yoksa `toggle` boşluk tuşuna düşer, ötekiler `invalid_state` alır. İleri ve geri sarma ok tuşlarıyladır.
- `probe` laboratuvar işi adım 5.1'in ölçümünü (eski kabuktan taşındı) 15 sn içinde, en çok 48 KiB olarak döndürür; aynı anda tek ölçüm çalışır, ikincisi `busy` alır.
