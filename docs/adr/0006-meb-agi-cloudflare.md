# ADR 0006: MEB sertifikalı ağda erişim — yalnız Cloudflare

- Durum: Kabul edildi; madde 1 ADR 0060 ile değişti (2026-12-29)
- Tarih: 2026-10-17

## Bağlam
- Tahtalar MEB sertifikalı internet kullanır. Birçok site engellidir; Cloudflare'e erişim engelli değildir.
- MEB'den veya okul yönetiminden VPS için izin istemek **mümkün değildir**.
- MEB filtresi TLS trafiğini kendi kök sertifikasıyla açıp inceleyebilir (ETAP'ta bu kök sertifika sistem güven deposundadır).
- Uzun süren HTTP istekleri ve WebSocket yükseltmeleri proxy tarafından kesilebilir; bu henüz ölçülmedi.
- Yeni veya sınıflandırılmamış alan adları DNS ya da kategori filtresine takılabilir.

## Karar
1. **Tek çıkış Cloudflare.** Sunucu VPS'te yalnız `127.0.0.1`'de dinler; dışarıya **Cloudflare Named Tunnel** ile açılır. VPS IP'si hiçbir yerde kullanılmaz.
2. **Sıralı uç nokta listesi.** Tahta hizmeti `TP_SERVER_URLS` listesini sırayla dener ve çalışanı hatırlar:
   1. Tunnel'daki özel alan adı (ör. `https://tahta.<alan>`).
   2. `https://<ad>.workers.dev` — `infra/edge-forwarder` Worker'ı; isteği 1. adrese olduğu gibi iletir.
   Her 10 dakikada bir üst sıradaki adres yeniden denenir.
3. **Pinning yok, imza var.** Go hizmeti sistem güven deposunu kullanır. Bütünlük ve kimlik, TLS'e değil uygulama katmanındaki Ed25519 imzalarına (`docs/SECURITY.md` §3) dayanır. Sunucunun tahtaya yanıtları da sunucu anahtarıyla imzalanır (Faz 1).
   Sunucunun güvenilen açık anahtarı paketle gelir (`TP_SERVER_PUBKEY`, ADR 0007); ilk kayıt yanıtından koşulsuz öğrenilmez. Yanıt ve mevcut yerel kayıt paket anahtarıyla sabit zamanlı eşleşmelidir. Bu, TLS sertifika pinning değildir; sistem TLS güveni aynen kalır.
4. **Proxy dostu long-poll.** Bekleme süresi yapılandırılabilir (`TP_POLL_HOLD`, varsayılan 25 sn). Kapı 0'da ölçülen kesme süresinin %80'i üst sınırdır.
5. **Tahtanın Cloudflare dışına çıkması yasak.** Font, pdf.js worker, ikon gibi tüm varlıklar pakete gömülür.
6. **Gizlilik kabulü.** MEB proxy'si TLS'i açabildiği için aktarılan ders materyali proxy tarafından görülebilir. Öğrenci verisi zaten buluta çıkmadığından (`docs/SECURITY.md` §7) bu kabul edilir. Uçtan uca dosya şifrelemesi Faz 4 sonrası ayrı bir ADR konusudur.

## Saha ölçümü (Kapı 0)
`cmd/tp-netprobe` tahtada çalıştırılır ve şunları raporlar:
- Her uç nokta için DNS, TCP, TLS el sıkışması, `/healthz` yanıtı.
- TLS zincirinin vereni (MEB araya giriyor mu?).
- Long-poll dayanımı: `/v1/probe/hold?s=N` için 10, 25, 55, 90 sn.
- WebSocket yükseltmesi mümkün mü (`/v1/probe/ws`).

## Sonuçlar
- Özel alan adı engellenirse ürün `workers.dev` üzerinden çalışmaya devam eder; kod değişmez, yalnız liste sırası.
- Worker yalnız taşıyıcıdır; ADR 0001'in "iş mantığı tek Go sunucusunda" kararı korunur.

## Değerlendirilen seçenekler
- Doğrudan VPS IP/alan adı — MEB filtresine takılır.
- Cloudflare Worker + Durable Object'te iş mantığı (v0.1) — ikinci çalışma ortamı; yalnız erişim sorunu için gereksiz.
- Tahtada `cloudflared` çalıştırmak — tahta zaten yalnız dışa bağlanıyor; ek bir şey kazandırmaz.

## Ek (2026-12-17): üçüncü uç Fly.io, ölçümler

Sınıftaki tahtadan (MEB ağı, `tp-lab root`) ölçüldü:
- MEB bütün HTTPS trafiğini açıyor (sertifikayı veren `MEB-CERT-DSL`). `taylansoylu.tech` alan adının tamamı engelli: kök, `tahtapilot` ve yeni bir alt ad "MEB Erişim Engeli" (503) veriyor. Tahta yalnız `workers.dev` üzerinden çalışıyor.
- SSH (22 ve 443) bağlantıdan sonra kesiliyor; Cloudflare tünel uçlarına (7844) TLS kurulamıyor; ngrok, Tailscale, GitHub Pages, `pages.dev` ve `deno.net` engelli.
- Açık: `workers.dev`, Fly.io, AWS, Azure App Service, `deno.dev`, Cloud Run, Render, Railway, Koyeb. WebSocket MEB'den geçiyor (101); bağlantı 300 saniye boşta kaldıktan sonra açıktı, 600 saniye boşta kalınca düştü.

Karar: madde 1'deki "tek çıkış Cloudflare" genişler. `TP_SERVER_URLS` listesine üçüncü uç olarak `https://tahtapilot-edge.fly.dev` eklenir: `infra/fly-edge`, Worker gibi mantıksız bir Rust yönlendiricisidir; her isteği, WebSocket dahil, Tunnel adresine yalnız `Host` başlığını değiştirerek iletir. Farklı bir şirkette durduğu için Cloudflare'in `workers.dev` alanı engellenirse tahta Fly.io üzerinden çalışmayı sürdürür. Kimlik ve bütünlük yine uçtan uca Ed25519 imzalarındadır. Fly.io'dan gelen bütün istekler, Worker'dakiler gibi, sunucuda ortak bir `CF-Connecting-IP` paylaşır; hız sınırları bu yolda tahta başına değil uç başınadır. Tahta yalnız Fly.io üzerinden 3 dakika çalıştırıldı: ekran görüntüsü 5 saniyede geldi, uzun bekletmelerde hata yok.
