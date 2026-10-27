# Faz 0 saha sonuçları

Kullanıcı boş tablo veya yapılandırma doldurmaz. **TahtaPilot Saha Testleri** uygulamasının oluşturduğu tek `TahtaPilot-Saha-Raporu-….md` dosyası gönderilir. Ajan bu rapordaki tarih, otomatik ortam bilgileri, ağ, PDF ve pencere kanıtlarını buraya işler.

- Geliştirici/tarayıcı/Xvfb doğrulaması gerçek tahta kabulü değildir.
- Sunucu, testin beklediği `product=tahtapilot` kimliğiyle doğrulanmalıdır; başka uygulamanın sağlık yanıtı geçmez.
- Eksik, başarısız veya yalnız fareyle doğrulanmış dokunmatik sonuçlar tamamlanmış sayılmaz. İstisna: ADR 0008 (Decenta S24 ETAP, dokunuş fare olarak iletiliyor).

## 0.8b — İlk gerçek ETAP oturumu (2026-10-26, Şahin Sevin İlkokulu)

Raporlar: `27c1f9a7-…` (11:17Z, tüm testler) ve `d2743e67-…` (11:32Z, yalnız ağ tekrarı). Paket SHA-256 `2536d273…4dca`, suite `0.8-v1`.

**Ortam (geçti):** Decenta `S24-RPLP-OPSC28-C`, Pardus ETAP 23.4 (etap-yirmiuc), X11, Cinnamon 5.6.8, WebKitGTK `2.50.4-1~deb12u1`. Tek ekran HDMI-1 3840×2160@60, ölçek 2.

**PDF (geçti):** 20 sayfa, 19 geçiş; tümü 64–65 ms, en uzun/p95 **65 ms** (< 300 ms). pdf.js 6.4.299, Wasm kapalı, çizim alanı 1864×758 CSS px, DPR 2.

**Pencere (uyarı — `physical_confirmation_needed`):**
- Sahne açılınca `alwaysOnTop=true`, 3840×2040 konumunda görünür; tutamaç 400×400 sağ kenarda.
- Sahneye ve alttaki pencereye ulaşan olaylar `trusted=true`, ancak `pointer=mouse`. Parmakla yapıldığı varsayılan dokunuşlar WebKit'e **fare olayı** olarak geliyor; kural gereği dokunmatik kabulü sayılmadı.
- Görsel gözlem: `good`. Tutamaç menüsü **5009 ms**'de kapandı (geçti).
- **Karar (2026-10-27, ADR 0008):** Kullanıcı bu tahtada fare olarak gelen dokunuşu, güvenilir olay + `good` gözlemle birlikte kabul etti.

**MEB ağı (başarısız — `requirements_not_met`), iki oturumda aynı:**

| Adım | Sonuç |
|---|---|
| DNS | geçti, 153–214 ms |
| TCP 443 | geçti, 76–80 ms |
| TLS | geçti; zincir kökü `CN=fatihca, DC=mebca, DC=gov, DC=tr` → MEB TLS incelemesi (beklenen; pinning yok) |
| `/healthz` | **HTTP 503**, 236–258 ms; long-poll ve WebSocket bu yüzden çalışmadı |

- Sunucu tarafı: `tahtapilot-tunnel` cloudflared sayaçları yayından beri **hiç 503 vermedi** (`200×15, 400×2, 404×4, 426×1`, hata 0); test saatinde tunnel'a okuldan istek ulaşmadı. 503 Tunnel/sunucu dışından geliyor: büyük olasılıkla MEB filtresi (yeni oluşturulmuş alt alan adı), daha düşük olasılıkla Cloudflare kenarı.
- Bu sürüm 503 yanıtının başlıklarını kaydetmediği için kaynak kesinleşmedi. Sonraki paket (`0.8-v1` + ağ teşhisi) 503'te `Server`/`CF-RAY`/`Via`/sayfa başlığını kaydeder, üç istemci biçimini (Go, tarayıcı UA, HTTP/2) dener, DNS ve proxy durumunu sınıflar ve üç Cloudflare adresini karşılaştırır: yeni alan adının yalnız kenar yanıtı (`/cdn-cgi/trace`), eski `tahta.taylansoylu.tech/healthz` ve `www.cloudflare.com/cdn-cgi/trace`. Rapor otomatik "Ağ teşhisi" satırıyla gelir.

## 0.8b — İkinci ETAP oturumu, ağ teşhisli paket (2026-10-27 10:43–10:59Z)

Rapor: `d2743e67-…` (önceki oturumun kimliği geri yüklenip testler yeniden çalıştırıldı). Paket SHA-256 `2cf9d70f…906b`. Aynı tahta (Decenta S24, ETAP 23.4).

**Ağ: GEÇTİ** — Kapı 0 ağ ölçütü (en az bir uçta `/healthz` + 25 sn long-poll) karşılandı.

| | `tahtapilot.taylansoylu.tech` (Tunnel) | `tahtapilot-edge.taylansoylu.workers.dev` |
|---|---|---|
| DNS / TCP | geçti (~2,0 sn / ~2,1 sn, yavaş) | geçti (~2,1 sn / ~2,1 sn) |
| TLS kökü | MEB `fatihca` (inceleme) | MEB `fatihca` |
| `/healthz` | **200** (dün 503), 4,7 sn | **200**, 2,5 sn |
| saat farkı | 915 ms | 800 ms |
| hold 10 / 25 | **503** (10 ms / 2,3 sn) | 200 / 200 |
| hold 55 / 90 | 200 (59,8 sn) / 200 (92,4 sn) | 200 / 200 |
| WebSocket | geçti | **ws_failed** (10 sn zaman aşımı) |

Karşılaştırma (yalnız GET): `tahtapilot…/cdn-cgi/trace` → **503 "MEB Erişim Engeli"** (CF-RAY yok, aradaki cihaz); `tahta.taylansoylu.tech/healthz` → **503 "MEB Erişim Engeli"**; `www.cloudflare.com/cdn-cgi/trace` → 200 (Cloudflare, IST). Proxy yok (`env=false`, masaüstü `none`), DNS Cloudflare aralığında. Tunnel sayaçlarında hiç 503 yok: tüm 503'ler MEB filtresinden.

**Yorum (çıkarım, kanıt değil):** Engel alan adı düzeyinde değil, **ilk kez görülen URL** düzeyinde görünüyor: dün 503 veren `/healthz` bugün açık; bugün ilk kez istenen `/cdn-cgi/trace` ve eski hostun `/healthz`'i engelli; `/v1/probe/hold` ilk iki istekte (s=10, s=25) engelli, birkaç saniye sonra (s=55, s=90) açık. Sorgu dizesi yok sayılıp yol sınıflandırılmış olabilir. `workers.dev` alan adı önceden sınıflandırıldığı için ilk istekten itibaren açık.

**Ürün sonuçları:**
- Tahta hizmeti tek bir 503'ü kalıcı hata saymamalı; kısa geri çekilmeyle yeniden denemeli ve yedek uca geçmeli (D1'deki üstel yeniden deneme bu davranışla uyumlu).
- İstek URL'leri sabit kalmalı (yol başına önbellek kırıcı/rastgele yol yok); her yeni yol ilk görüldüğünde engellenebilir.
- WebSocket workers.dev üzerinden okulda geçmedi, Tunnel üzerinden geçti; D4 gereği long-poll taban taşıyıcıdır, WSS yalnız hızlandırıcı.

**Teşhis aracında eksik:** `diagnose` uzun bağlantı kesilmesini uç bazında değil genel durumdan okuduğu için bu oturumu `ok` yazdı; Tunnel'daki hold 10/25 503'leri satıra yansımadı. Hold hatalarında yanıt kaynağı da kaydedilmiyor. Sonraki paket sürümünde düzeltilecek (sahayı tekrar gerektirmez).

**PDF:** yine geçti, 19 geçiş en uzun 65 ms. **Pencere:** dünkü gibi `physical_confirmation_needed` (dokunuş `pointer=mouse`); tutamaç 4999 ms, gözlem `good`.

## Kapı 0 değerlendirmesi (ajan, 2026-10-27)

Kanıt: pilot okuldaki gerçek ETAP tahtasında uygulamanın kendiliğinden ürettiği iki rapor (`27c1f9a7-…` 2026-10-26, `d2743e67-…` 2026-10-27). Ajan karar vermez; aşağısı kullanıcı onayı için hazırlanmış değerlendirmedir.

| # | Ölçüt (ROADMAP) | Kanıt | Değerlendirme |
|---|---|---|---|
| 1 | **Ağ** — 0.4: en az bir uçta `/healthz` + 25 sn long-poll kesilmiyor | 2026-10-27: workers.dev'de `/healthz` 200, hold 10/25/55/90 sn hepsi 200 (25,15 sn). Tunnel'da `/healthz` 200, 55/90 sn 200; 10/25 sn ilk denemede MEB 503 | **Karşılandı** (workers.dev ile) |
| 2 | **Pencere** — 0.6 | Sahne üstte/görünür, alttaki pencereye geçiş, `trusted=true`, tutamaç 4999–5009 ms, gözlem `good`; dokunuş `pointer=mouse` | **Karşılandı** (ADR 0008 ile) |
| 3 | **PDF** — 0.7: 20 sayfada geçiş < 300 ms | İki oturumda 19/19 geçiş, en uzun **65 ms**; gömülü pdf.js/worker/font, CSP yalnız yerel, Wasm kapalı | **Karşılandı** |
| 4 | `pnpm check` temiz | 2026-10-27 tam `pnpm check` → Hepsi geçti | **Karşılandı** |

**Ajan önerisi: Kapı 0 geçebilir.** Kullanıcı onayıyla Faz 1 (1.4 → 1.14) açılır.

Onaydan önce bilinmesi gerekenler (Faz 1'e taşınan riskler):
- **MEB filtresi ilk görülen URL'leri geçici engelliyor** (gözlem, kanıtlanmış mekanizma değil). Tahta hizmeti 503'te geri çekilip yeniden denemeli, yedek uca geçmeli, sabit URL kullanmalı. Ana adres (Tunnel) okulda henüz tam açık değil; ürün ilk etapta workers.dev'e dayanabilir.
- **WebSocket workers.dev üzerinden okulda geçmedi** (Tunnel'da geçti). D4 gereği taban long-poll'dur; Faz 3 WSS kararı ayrı ölçülmeli.
- **Tek tahta, iki oturum.** Ölçümler bir model (Decenta S24) ve bir okul ağında; başka tahta modelleri ayrı doğrulama ister (ADR 0008 kapsamı).
- **PDF ölçümü ağ açıkken yapıldı**; uygulama yalnız gömülü kaynak kullandığı (CSP self-only) için ağ kapatmak gerekmedi. 0.7b'nin "ağ kapalı" ifadesi bu kanıtla karşılanmış sayılır.
- **Teşhis aracı** ikinci oturumu `ok` yazdı; uç bazında kesilme eksik. Kapı kararını etkilemez (ham veri raporda), sonraki sürümde düzeltilecek.
- **Sunucu tarafı:** yeni tahta kaydı kapalı (`TP_ACTIVATION_CODE` boş); Faz 1'de tahta kaydı için özel kod sağlanmalı. Altyapı (VPS servisi, Tunnel, Worker) 2026-10-26'da kullanıcı istisnasıyla kuruldu.

## Karar

- [x] Kapı 0 geçti — 2026-10-27, kullanıcı onayı ("Kapı 0'ı onaylıyorum"); yukarıdaki değerlendirme ve riskler kabul edildi. Etiket: `faz-0-tamam`.
