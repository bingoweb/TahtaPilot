# TahtaPilot handoff

## 2026-09-26 CURRENT — yerel fotoğraf/PDF/link paylaşımı GREEN

### Kanonik ürün kararları

- Pilot marka: **TahtaPilot | Şahin Sevin**
- Alt ifade: **Şahin Sevin İlkokulu Akıllı Sınıf Sistemi**
- Pilot sırası: önce Taylan'ın tahtası, stabil olunca yaklaşık 5 öğretmen.
- Hedef: Pardus ETAP akıllı tahta + öğretmen telefonu (mobil veri dahil).
- Masaüstü davranışı: tray + kayan araç çubuğu + tam ekran panel.
- Karakter: profesyonel öğretmen aracı + gerektiğinde etkileyici sınıf deneyimi.
- JS/TS paket yöneticisi: pnpm.

### Teknik temel

- .NET SDK 10.0.401
- Avalonia.Templates / Avalonia 12.1.3
- ASP.NET Core SignalR
- React 19 + TypeScript + Vite 8
- Linux'ta X11 ilk hedef; native Wayland daha sonra opsiyonel.

### Tamamlanan

- Repo ve çözüm oluşturuldu.
- Desktop/Core/Gateway projeleri oluşturuldu.
- Mobil Vite/React uygulaması oluşturuldu.
- Mimari ve geliştirme kuralları eklendi.
- Şahin Sevin markalı tam ekran kontrol paneli oluşturuldu.
- Desktop, localhost gateway oturumuna ve SignalR grubuna bağlanıyor.
- Gateway `/health`, `/api/session` ve `/hubs/board` uçlarını sunuyor.
- 10 dakikalık, 6 haneli eşleştirme kodu üretiliyor.
- Mobil kumanda gateway'e bağlanıp SignalR ile komut gönderebiliyor.
- Desktop uzak komutları alıp durum/aktif sahne bilgisini güncelliyor.
- Avalonia `TrayIcon` menüsü eklendi: panel, kayan araç çubuğu, çıkış.
- Kayan ve topmost hızlı araç çubuğu eklendi.
- Pencere kapatma davranışı tray'e gizlenme şeklinde ayarlandı.
- Geçici Avalonia ikonu kaldırıldı; TahtaPilot/SS tray ve pencere ikonları eklendi.
- QRCoder 1.8.0 ile platform bağımsız PNG QR eşleştirme ekranı eklendi.
- Mobil build Gateway `wwwroot` içine paketleniyor; ayrı Vite sunucusu üretimde gerekmiyor.
- QR session token ile otomatik bağlanma ve 6 haneli kodla manuel bağlanma eklendi.
- `/api/board/session` yalnız loopback erişimine açıldı; LAN üzerinden 403 doğrulandı.
- SignalR join/command çağrıları aktif ve süresi dolmamış session gerektiriyor.
- CORS yalnız yerel Vite geliştirme originleriyle sınırlandı; üretim aynı-origin çalışıyor.
- Pardus/Debian paketleme ağacı eklendi: systemd Gateway, XDG autostart, desktop entry, icon, launcher ve maintainer scriptleri.
- `linux-x64 --self-contained` Desktop ve Gateway publish'i Windows geliştirme makinesinde gerçek olarak üretildi.
- Linux staging ağacı 599 dosyayla başarıyla hazırlandı.
- `.gitattributes` ile Linux paket/betik dosyalarında LF zorlandı.
- Cloudflare Worker/Durable Object relay `infra/relay` altında eklendi.
- Wrangler 4.141.0 + Workers types 5.20260926.1 + TypeScript 7.0.2 kullanılıyor.
- Durable Object yeni 2026 `exports` yapılandırması ve WebSocket Hibernation API ile çalışıyor.
- Worker aynı deploy içinde mobil PWA'yı Static Assets olarak yayınlıyor.
- Relay board/controller rollerini ayırıyor; mesaj ve komut boyutlarını doğruluyor.
- Gateway `RelayBridgeService` outbound WebSocket ile relay odasına bağlanıyor ve komutları yerel SignalR'a köprüleyip ACK dönüyor.
- Mobil UI `?relay=` parametresini algılayıp SignalR yerine WebSocket relay moduna otomatik geçiyor.
- Desktop relay aktifse QR URL'sini public relay base URL ile üretiyor; değilse LAN URL'ye geri dönüyor.
- Linux paketine `/etc/tahtapilot/relay.env` eklendi; relay URL paket sonrası yapılandırılabilir.
- Yerel paylaşım backend'i eklendi: JPEG/PNG/PDF allowlist, 15 MiB limit, 30 dakika ömür ve otomatik temizlik.
- Gateway `StateDirectory=tahtapilot` ile paylaşım dosyalarını systemd yönetimli state alanında tutuyor.
- Mobil arayüze `Tahtaya gönder` paneli eklendi: link + fotoğraf/PDF seçimi.
- Link paylaşımı hem local hem relay modunda çalışıyor; relay dosya aktarımı R2 fazını bekliyor.
- Desktop `share-content` komutunu doğrulayıp görselleri kendi tam ekran sunum penceresinde açıyor.
- PDF ve http/https linkler güvenli URL kontrolünden sonra sistem görüntüleyicisine devrediliyor.
- Relay bridge shutdown sırasında gereksiz WebSocket uyarısı üretmemesi için stop-token kapanışı temizlendi.

### Doğrulamalar

- Core build: 0 hata / 0 uyarı.
- Gateway build: 0 hata / 0 uyarı.
- Desktop build: 0 hata / 0 uyarı.
- Mobile production build: başarılı.
- Gateway health/session canlı HTTP smoke: başarılı.
- Gerçek Chrome + Playwright mobil smoke: başarılı.
- Smoke sırasında `Dikkat modu` SignalR komutu gönderildi ve desktop süreci ayakta kaldı.
- QR otomatik eşleşme smoke: başarılı.
- 6 haneli manuel kod eşleşme smoke: başarılı.
- Board-only endpoint LAN IP üzerinden: HTTP 403 doğrulandı.
- Linux self-contained publish: başarılı.
- `scripts/build-deb.sh`: `bash -n` sözdizimi doğrulaması başarılı.
- Relay typecheck: başarılı.
- Durable Object local smoke: controller -> board command + ping/pong başarılı.
- Gateway bridge smoke: relay -> Gateway -> local SignalR + ACK başarılı.
- Cloudflare static asset üzerinden gerçek Chrome mobil relay smoke: başarılı (`Komut tahtaya ulaştı ✓`).
- Yerel share backend smoke: PNG upload + geri download + SignalR `share-content` başarılı.
- Link share smoke: SignalR `share-link` başarılı.
- İzin dışı `.exe` upload: HTTP 400 ile reddedildi.
- Gerçek Chrome share UI smoke: dosya ve link gönderimi başarılı.
- Desktop gerçek süreç smoke: upload sonrası `TahtaPilot · Paylaşılan içerik` penceresi oluştu ve ana panel ayakta kaldı.

### Sonraki checkpoint

1. Relay üzerinden uzaktaki dosya paylaşımı için R2 kısa ömürlü transfer hattını kur ve Miniflare ile test et.
2. Uzak R2 dosyasını Gateway'in relay bridge'i üzerinden güvenli local share'e indirme/tahtada açma akışına bağla.
3. Cloudflare Worker'ı gerçek hesaba deploy edip özel domain bağla; `Relay__BaseUrl` ile Pardus paketini yapılandır.
4. Pardus/ETAP cihazında `.deb`, X11, tray, dokunmatik ve systemd smoke testi yap.

### Araç notu

- Avalonia Parcel 1.1.1 global kuruldu ancak CLI lisans anahtarı istiyor. Proje paketleme için Parcel'e bağımlı değildir; açık `dpkg-deb` akışı kanoniktir.

