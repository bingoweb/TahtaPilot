# TahtaPilot handoff

## 2026-09-26 CURRENT — QR eşleştirme + Pardus paket altyapısı GREEN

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

### Sonraki checkpoint

1. Cloudflare Worker + Durable Object relay fazını ekle ve yerel Wrangler testi yap.
2. Desktop/Gateway'e relay istemcisi ekle; yerel ağ yoksa otomatik relay fallback tasarla.
3. Mobil uygulamayı local/relay modlarını aynı UI içinde yönetecek hale getir.
4. Dosya/fotoğraf/link paylaşımı için izin listeli upload hattını kur.
5. Pardus/ETAP cihazında `.deb`, X11, tray, dokunmatik ve systemd smoke testi yap.

### Araç notu

- Avalonia Parcel 1.1.1 global kuruldu ancak CLI lisans anahtarı istiyor. Proje paketleme için Parcel'e bağımlı değildir; açık `dpkg-deb` akışı kanoniktir.

