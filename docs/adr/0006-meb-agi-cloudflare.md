# ADR 0006: MEB sertifikalı ağda erişim — yalnız Cloudflare

- Durum: Kabul edildi (Kapı 0'da sahada doğrulanacak)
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
