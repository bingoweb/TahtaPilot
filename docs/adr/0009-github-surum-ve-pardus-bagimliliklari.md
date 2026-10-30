# ADR 0009: GitHub Releases ile otomatik güncelleme, Pardus depolarından bağımlılık

- Durum: Kabul edildi
- Tarih: 2026-10-29

## Bağlam
Kullanıcı (2026-10-29) tahtalara kurulan uygulamada iki şeyi zorunlu kıldı:
1. **Sürekli güncelleme:** uygulama GitHub Releases üzerinden kendini tam otomatik ve sürekli güncellemeli.
2. **Otomatik bağımlılık:** kurulumda ve sonrasında, çalışması için gereken yazılımları ve kütüphaneleri Pardus depolarından kendisi kurup güncellemeli.

Kullanıcı ayrıca MEB ağından iki hosta erişimin olduğunu doğruladı:
- Pardus/ETAP depoları (`depo.pardus.org.tr`, `depo.etap.org.tr`);
- GitHub.

AGENTS.md §6.12 tahtanın Cloudflare dışındaki hostlara bağlanmasını yasaklıyordu. Faz 4.1 de "tahta GitHub'a erişemez" varsayımıyla yalnız kendi sunucumuzdan dağıtım öngörüyordu.

Kaynak deposu (`bingoweb/TahtaPilot`) özeldir. Özel bir deponun release dosyaları kimlik bilgisi olmadan indirilemez; tahtaya jeton koymak ise gizli bilgiyi sahaya dağıtmak olur.

## Karar
**Güncelleme kaynağı:**
- **Birincil kaynak:** herkese açık, yalnız paket barındıran ayrı bir depo, `bingoweb/tahtapilot-releases`. Kaynak kodu bu depoya konmaz.
- **Yedek kaynak:** kendi sunucumuzdaki ayna (`/v1/update/*`, Cloudflare arkasında). Ayna, GitHub'daki aynı dosyaları sunar.

**Doğrulama:** Her sürümün `manifest.json` dosyası, CI'daki çevrimdışı tutulan bir Ed25519 sürüm anahtarıyla imzalanır. İmzayı doğrulayan açık anahtar pakete gömülür. Tahta yalnız imzası ve SHA-256'sı doğrulanan paketi kurar. Bu yüzden ne GitHub'a ne aynaya ayrıca güvenilir.

**Kurma:** Güncellemeyi root olarak çalışan küçük bir `tahtapilot-update` aracı (systemd timer) yapar:
- ~~Yalnız tahta boştayken kurar: kontrol bağlı değil, içerik açık değil.~~ ADR 0012 ile değişti: yeni sürüm görüldüğü anda kurulur.
- Kurulumdan sonra hizmetin ayağa kalktığını denetler; kalkmazsa önceki sürüme döner.
- Kademeli dağıtımı destekler (manifestteki yüzde).

**Bağımlılıklar:** `.deb` paketi, gereken bütün yazılımları `Depends` olarak bildirir:
- WebKitGTK ve GStreamer (`gstreamer1.0-libav` dahil);
- LibreOffice Writer, Impress ve Calc.

Kurulum ve her güncelleme `apt-get` ile yapılır, bu yüzden eksik bağımlılıklar Pardus depolarından kendiliğinden gelir. Güncelleme aracı günde bir kez, yalnız bu listedeki paketleri `--only-upgrade` ile günceller. ETAP'ın kendi otomatik güncellemesiyle çakışmamak için dpkg kilidini bekler.

**Kural değişikliği:** AGENTS.md §6.12'ye yalnız bu iki istisna eklenir:
- güncelleme aracının GitHub Releases'e erişimi;
- `apt`'nin Pardus/ETAP depolarına erişimi.

Uygulamanın kendisi (Sahne, daemon) Cloudflare dışına hâlâ bağlanmaz.

## Sonuçlar
- Tahtalar USB ya da elle kurulum olmadan güncellenir. Bir hata düzeltmesi, yeni bir etiket (`v1.2.3`) gönderilince en geç birkaç saat içinde bütün tahtalara ulaşır.
- Kullanıcı bir kez herkese açık `tahtapilot-releases` deposunu ve iki GitHub sırrını oluşturur (Kullanıcı kuyruğu). Bu yapılmadan otomatik güncelleme yayın yapamaz.
- Sürüm anahtarı kaybolursa yeni anahtar ancak elle kurulan bir paketle tahtalara gelebilir. Anahtarın yedeği kullanıcıdadır.
- Root çalışan bir araç eklenir. Saldırı yüzeyi şöyle sınırlanır:
  - araç yalnız imzalı manifest ve SHA'sı tutan paket kurar;
  - indirme boyutları sınırlıdır (manifest 4 KiB, paket 300 MiB);
  - `apt` dışında hiçbir komut çalıştırmaz.
- İlk kurulum yine yönetici parolası ister (ETAP `etapadmin`). `.deb` dosyasına çift tıklayınca Pardus Paket Yükleyici bağımlılıklarla birlikte kurar.

## Değerlendirilen seçenekler
- **Yalnız kendi sunucumuzdan dağıtım (eski Faz 4.1):** Kullanıcı GitHub Releases istedi ve GitHub MEB ağından erişilebilir. Ayna yine yedek olarak kalır.
- **Özel depodan jetonla indirme:** Tahtaya gizli jeton dağıtmak gerekir; reddedildi.
- **Pardus depo sistemine kendi apt deposunu eklemek:** İmzalı apt deposu kurup barındırmak daha ağır bir altyapı ister ve GitHub Releases isteğini karşılamaz; reddedildi.
- **Güncellemeyi daemon'un kendisinin yapması:** Daemon yetkisiz kullanıcıyla çalışır ve paket kuramaz. Ona root yetkisi vermek bütün ağ yüzeyini root yapar; reddedildi.
