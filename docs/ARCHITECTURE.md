# TahtaPilot Architecture

## Ürün hedefi

Pardus ETAP akıllı tahtada çalışan, öğretmenin telefonundan uygulama kurmadan kontrol edilebilen profesyonel sınıf aracı.

## Bileşenler

1. **TahtaPilot.Desktop** — Avalonia masaüstü uygulaması. Tam ekran panel, kayan araç çubuğu ve ileride tray yaşam döngüsü.
2. **TahtaPilot.Gateway** — Tahta üzerinde çalışan ASP.NET Core yerel servis. Sağlık, eşleştirme ve SignalR komut kanalı.
3. **TahtaPilot.Core** — paylaşılan sözleşmeler ve ürün modelleri.
4. **@tahtapilot/mobile** — telefon tarayıcısında çalışan hafif kumanda/PWA katmanı.
5. **Relay (faz 2)** — okul ağı doğrudan erişime izin vermediğinde HTTPS/WSS 443 üzerinden Cloudflare Worker + Durable Object relay.

## Bağlantı stratejisi

- Aynı ağ mümkünse telefon doğrudan tahtadaki gateway'e bağlanır.
- Farklı ağlarda tahta ve telefon outbound WSS üzerinden relay'e bağlanır.
- Relay kalıcı öğretmen verisi tutmak zorunda değildir; oturumlar kısa ömürlü eşleştirme kimliği ile izole edilir.
- Worker aynı deploy içinde mobil React arayüzünü Cloudflare Static Assets olarak yayınlar.
- Relay odaları 128-bit session kimliğiyle adlandırılır; board ve controller rolleri ayrıdır.
- Durable Object WebSocket Hibernation API kullanır; controller yalnız `command`, board yalnız `board-status`/`ack` mesajlarını gönderebilir.
- Mesaj ve komut payload boyutları relay tarafında sınırlandırılır.
- Gateway `RelayBridgeService` ile outbound WebSocket açar; gelen relay komutunu yerel SignalR grubuna aktarır ve ACK döner.

## Linux hedefi

- İlk hedef X11/XWayland.
- Native Wayland backend deneysel kaldığı sürece zorunlu değildir.
- Pardus cihazında erken smoke test yapılır; Debian uyumluluğu varsayımla bırakılmaz.

## Güvenlik ilkeleri

- QR/eşleştirme kodu kısa ömürlü olacak.
- Komutlar oturum/grup sınırından çıkmayacak.
- Dosya yüklemelerinde boyut ve MIME izin listesi olacak.
- Relay ve uzaktan bağlantı yalnız TLS üzerinden çalışacak.
- Board session ayrıntıları yalnız loopback endpointinden alınır.
- Mobil istemci QR içindeki güçlü session kimliği veya 6 haneli eşleştirme kodu ile oturuma girer.
- SignalR hub her join/command işleminde oturumun geçerlilik süresini doğrular.
- Üretim mobil istemcisi API için kendi `window.location.origin` adresini kullanır; geliştirme CORS'u yalnız localhost Vite originleriyle sınırlıdır.

## Linux paketleme

- Desktop ve Gateway `linux-x64 --self-contained` olarak yayınlanır.
- Gateway systemd system service olarak çalışır ve `DynamicUser` + systemd sandbox seçenekleriyle sınırlandırılır.
- Desktop `/etc/xdg/autostart` üzerinden kullanıcı oturumunda başlar; aynı `.desktop` kaydı uygulama menüsüne de kurulur.
- `.deb` üretimi `scripts/build-deb.sh` ile Pardus/Debian üzerinde yapılır.
- Windows geliştirme makinesinde aynı staging ağacı Debian 12 Docker container'a alınarak `dpkg-deb` ile gerçek paket üretilebilir; container Windows bind mount izinlerini paket öncesi normalize eder.
- Üretilen `.deb`, ayrı temiz Debian 12 container içinde `apt install` + native dependency + Gateway health smoke testinden geçirilebilir.

## Yerel içerik paylaşımı

- Telefon aynı ağdaki Gateway'e JPEG, PNG veya PDF yükleyebilir; üst sınır 15 MiB'dir.
- MIME türü ve dosya uzantısı birlikte allowlist ile doğrulanır; diğer dosya türleri reddedilir.
- Paylaşım dosyaları systemd `StateDirectory` altında veya geliştirmede geçici dizinde tutulur ve 30 dakika sonra temizlenir.
- Dosya URL'leri yalnız aktif session kimliğiyle erişilebilir ve range request destekler.
- Gateway yükleme tamamlandığında yerel SignalR grubuna `share-content` komutu gönderir.
- Desktop yalnız `127.0.0.1:7147/share/...` kaynağını güvenilir yerel içerik olarak kabul eder.
- Görseller TahtaPilot içinde tam ekran sunulur; PDF ve güvenli http/https bağlantıları sistem görüntüleyicisine açılır.
- Link paylaşımı yerel modda Gateway üzerinden, relay modunda doğrudan relay komutu ile çalışır.

## Uzak dosya transferi (R2)

- Relay Worker, `TRANSFERS` R2 binding'i üzerinden JPEG/PNG/PDF dosyalarını en fazla 15 MiB olarak kabul eder.
- R2 anahtarı `roomId/transferId` biçimindedir; object metadata içinde içerik türü ve 30 dakikalık son kullanma zamanı tutulur.
- Upload ancak ilgili Durable Object odasında canlı board WebSocket'i varsa kabul edilir; board yoksa R2 nesnesi hemen silinir ve HTTP 409 döner.
- Durable Object transfer kaydını storage'a yazar ve en erken bitiş zamanına alarm kurar; alarm süresi dolan R2 nesnelerini ve metadata kayıtlarını siler.
- Download endpoint son kullanma zamanını tekrar doğrular ve `private, no-store` + `nosniff` başlıklarıyla stream eder.
- Gateway `share-remote` relay komutunu doğrudan Desktop'a iletmez; relay origin'ini, MIME/uzantıyı ve boyutu tekrar doğrulayıp dosyayı yerel `ShareStorageService` deposuna indirir.
- Gateway yalnız başarılı yerel kopyadan sonra SignalR'a `share-content` yollar ve relay controller'a ACK döner.
- Böylece Desktop güven modeli değişmez: yalnız `127.0.0.1:7147/share/...` URL'lerini açar.

