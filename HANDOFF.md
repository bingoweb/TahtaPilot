# TahtaPilot handoff

## 2026-09-26 CURRENT — ilk çalışan dikey dilim GREEN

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

### Doğrulamalar

- Core build: 0 hata / 0 uyarı.
- Gateway build: 0 hata / 0 uyarı.
- Desktop build: 0 hata / 0 uyarı.
- Mobile production build: başarılı.
- Gateway health/session canlı HTTP smoke: başarılı.
- Gerçek Chrome + Playwright mobil smoke: başarılı.
- Smoke sırasında `Dikkat modu` SignalR komutu gönderildi ve desktop süreci ayakta kaldı.

### Sonraki checkpoint

1. Geçici Avalonia tray ikonunu gerçek TahtaPilot/SS ikonuyla değiştir.
2. QR eşleştirme ekranını ekle.
3. Gateway'i Pardus'ta systemd servisi olarak paketle; desktop ile tek `.deb` kurulum akışı tasarla.
4. Pardus/ETAP cihazında X11, tray ve dokunmatik smoke testi yap.
5. Cloudflare Worker + Durable Object relay fazını ekle.
6. Dosya/fotoğraf/link paylaşımı için izin listeli upload hattını kur.

