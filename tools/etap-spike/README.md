# TahtaPilot Saha Testleri

Saha teslimi **tek uygulama, tek kurulum dosyası ve tek rapor**dur. Ayrı ağ binary'si, PDF seçimi, terminal komutu, adres ayarı veya doldurulacak tablo öğretmene verilmez.

## Tahtada kullanım

1. Tek `.deb` dosyasını paket yükleyicisiyle bir kez kur. Uygulama menüsünden **TahtaPilot Saha Testleri**'ni aç.
2. **Tüm testleri başlat** düğmesine bas. Ortam bilgileri ve ağ ölçülür; gömülü 20 sayfalık PDF otomatik açılır. İstersen test kartlarını tek tek de çalıştırabilirsin.
3. Pencere testinde ekrandaki yönlendirmeyi izle: sahnedeki düğmeye, ardından arka plandaki düğmeye parmağınla dokun; şeffaflık, panel ve ETAP araçları için uygulamadaki gözlem düğmesini seç. Tutamaç menüsünün 5 saniyede kapanması otomatik ölçülür.
4. Uygulama her aşamadan sonra aynı raporu **Masaüstü → TahtaPilot-Saha-Raporlari** klasörüne kaydeder. **Raporu hazırla** da aynı dosyayı kaydeder; yazma sorunu olursa indirme yedeğini sunar.
5. Oluşan tek `TahtaPilot-Saha-Raporu-….md` dosyasını gönder. İçini doldurma veya düzenleme. Yeni ölçüm ayrı rapor açar; yarıda kalan test yeniden açılışta başarı sayılmaz.

Kurulum sistemin paket yükleyicisinde yapılır; uygulama çalışırken yönetici yetkisi istemez. PDF testi yalnız paketteki kaynaklara erişir; ağ adaptörünü kapatmak veya test dosyası taşımak gerekmez. Ağ testi ise tahtanın normal MEB bağlantısını ölçer.

## Uygulamanın topladığı kanıt

- **Ortam:** tarih, tahta üreticisi/modeli (seri numarası okunmaz), işletim sistemi, X11 oturumu, WebKit/Cinnamon sürümleri ve ekran geometrisi.
- **Ağ:** DNS/TCP/TLS, görülen sertifika zincirinin kökü, HTTP durum kodu ve TahtaPilot kimliği; doğru sunucuda saat farkı, 10/25/55/90 saniye long-poll ve WebSocket yükseltmesi. Sunucu kimliği yanlışsa uzun testlere geçilmez. Ağ testi tek oturumda tekrar gerektirmeyecek şekilde tasarlanmıştır:
  - DNS yanıtının Cloudflare aralığında olup olmadığı (adres değil, yalnız sınıf), oturumdaki proxy ayarının varlığı.
  - `/healthz` üç istemci biçimiyle denenir: Go HTTP/1.1, tarayıcı kimliği HTTP/1.1, tarayıcı kimliği HTTP/2. Hiçbiri geçmezse 20 sn sonra bir kez daha. Geçen ilk biçimle long-poll ve WebSocket ölçülür; kullanılan biçim rapora yazılır.
  - Sağlık yanıtı 200 değilse yanıtı kimin verdiği (`Server`, `Via`, `CF-RAY` varlığı/colo, sayfa başlığı; IP'ler gizlenir) kaydedilir.
  - `targets.json` → `compare` içindeki Cloudflare adresleri (`/healthz` veya `/cdn-cgi/trace`) her zaman bir kez ölçülür.
  - Sonunda otomatik bir **ağ teşhisi** kodu üretilir (ör. `hostname_blocked`, `domain_blocked`, `origin_unreachable`, `ok_browser_ua_only`) ve raporda Türkçe tek satırla gösterilir. Tüm ağ işi en çok 8 dakikadır; gelen port açılmaz.
- **PDF:** hazır metin + mevcut uygulama ikonundan üretilen 20 sayfalık standart örnek; yerel worker/font/CMap/decoder kaynakları; 19 geçiş, tüm süreler, en uzun/p95, PDF kimliği ve SHA-256, çizim alanı ve renderer sürümü. İlk açılış/ilk sayfa dışlanır. Her geçiş `< 300 ms` olmalıdır; tam 300 geçmez. Wasm kapalıdır. PDF'nin standart örnek olduğu raporda belirtilir.
- **İçerik (0.0.3):** iki TahtaPilot uç noktasında 1/3/10/50 MiB tam indirme ve 5 MiB Range; HTTP durumları, SHA-256, aktarım hızı ve 503 tekrarları aynı ağ raporunda. Tahtanın gömülü Word/PowerPoint örneklerini LibreOffice ile PDF'e dönüştürmesi, gömülü MP4/WebM/MP3 dosyalarının GStreamer ile çözülmesi ve WebKit codec sonuçları `system` raporunda. MEB engeli aşılmaz; başarısızlıklar raporlanır.
- **Pencere:** yerel görünürlük/üstte kalma/konum/boyut, sahneye ve alttaki pencereye ulaşan gerçek pointer olayları, görsel gözlem ve 5 saniyelik menü kapanışı. Fare veya eksik kanıt dokunmatik kabulü sayılmaz. İstisna (ADR 0008): ETAP'ın dokunuşu fare olarak ilettiği Decenta `S24-RPLP-OPSC28-C` tahtasında `trusted=true` olaylar, üstte/görünür sahne, geçen tutamaç ve `good` gözlem birlikte kabul edilir.

Rapor, başarısız/eksik testleri de içerir. Hiçbir sonuç Kapı 0'ı kendiliğinden onaylamaz. Öğrenci verisi, PDF adı/içeriği, seri numarası, erişim anahtarı veya IP adresi rapora alınmaz.

## Sunucu hedefleri — geliştirici sorumluluğu

`saha/targets.json` paketlemede gömülür. Tahtada düzenlenmez. 2026-10-26'dan beri hedefler sırasıyla bağımsız Go sunucusunun kendi Named Tunnel'ındaki `https://tahtapilot.taylansoylu.tech` ve onun önündeki mantıksız yönlendirici `https://tahtapilot-edge.taylansoylu.workers.dev` adresidir (ikisi de `/healthz` → `product=tahtapilot`). İki hedef de her oturumda tam ölçülür. `tahta.taylansoylu.tech` başka projeye (`service=sahin-sevin-tahta`) aittir ve hedef değildir. Uygulama yanlış kimliği başarılı saymaz, o sunucuda probe uçlarına gitmez ve rapora `wrong_product` yazar.

Yeni TahtaPilot Tunnel/Worker yayımlandığında geliştirici doğrulayıp hedefleri günceller ve aynı tek uygulamayı yeniden üretir. Öğretmene URL alanı, token veya ayar dosyası verilmez. VPS/Tunnel yayını bu masaüstü test aracının işi değildir; Adım 0.2/0.3 ve Kapı 0 bu nedenle halen açıktır.

## Geliştirici: tek paketi üretme

Windows'ta kendi masaüstü kullanıcı oturumunda, repo kökünden; Docker Desktop Linux motoru açık olmalı:

```powershell
node tools/etap-spike/saha/prepare.mjs helper
$tpRepo = (Get-Location).Path
$tpOut = Join-Path $tpRepo 'tools\etap-spike\dist\field-app'
New-Item -ItemType Directory -Path $tpOut -Force | Out-Null
docker run --rm --platform linux/amd64 --env TP_FIELD_TESTS=1 `
  --mount "type=bind,source=$tpRepo,target=/src,readonly" `
  --mount "type=bind,source=$tpOut,target=/out" `
  --mount type=volume,source=tahtapilot-sahne-cache,target=/cache `
  node:26.11.1-bookworm-slim bash /src/tools/etap-spike/build-sahne.sh
```

Hazırlık betiği gerçek CGO'suz Linux/amd64 Go yardımcısını üretir. Debian derlemesi onu aynı pakete alır; Sahne'nin `field-tests` Cargo özelliği ve Vite saha bayrakları yalnız bu derlemede açılır. Standart üretim derlemesi test merkezi/PDF kodunu içermez. Mevcut stage/handle pencereleri aynı kalır; yalnız saha paketinde ayrı bir test merkezi penceresi görünür. Yardımcı kısa ömürlüdür, arka plan hizmeti veya yerel HTTP sunucusu değildir.

Yayın: saha paketi `bingoweb/tahtapilot-releases`'e ön sürüm (`v0.0.x-saha`, dosya adı `tahtapilot-saha_<sürüm>_amd64.deb` + `.sha256`) olarak yüklenir; öğretmen oradan indirir. İlk yayın `v0.0.2-saha` (2026-10-29); 1.16 saha ölçümü sürümü `0.0.3` yalnız Claude tarafından yayımlanır.

Çıktı: `dist/field-app/TahtaPilot Sahne_0.0.3_amd64.deb`, checksum ve derleme bilgileri. Öğretmene **yalnız bu uygulama** teslim edilir. Önceki 0.0.2 paketinin yerine güncellenir; aynı Debian paket adı/binary kullanılır, menü adı Saha Testleri'dir. Binary ve raporlar Git'e alınmaz.

## Geliştirici: doğrulama ve yeni testler

`pnpm check` tam kapısı, `cargo check --features field-tests --manifest-path apps/sahne/src-tauri/Cargo.toml`, gerçek Debian kurulumu ve yerel GUI doğrulaması gerekir. `TP_FIELD_SELFTEST=1` yalnız geliştiricinin izole X11/Xvfb ortamında, gerçek Tauri → Go → rapor dosyası ve WebKit PDF akışını otomatik çalıştırır; fiziksel pencere/dokunmatik sonucunu üretmez. Rapor `purpose=developer-selftest` taşır. Tarayıcı önizlemesi `#field-tests` ile açılır; yerel testleri başarılı taklit etmez.

Yeni saha testi aynı merkezde bir kart ve aynı raporda bir sonuç olarak eklenir; ayrı indirilebilir araç veya elle doldurulan belge oluşturulmaz. Kalıcı standart: `docs/CONVENTIONS.md` → Saha teslimi.

Hazır `.deb` için yeniden üretilebilir yerel GUI/otomatik rapor testi: `pnpm exec vitest run tools/etap-spike/saha/package.test.ts`. Test temiz Debian 12 tabanına paketi kurar, yetkisiz ve boş profilde gerçek X11/WebKit uygulamasını açar; menü kaydı, yardımcı, üç pencere anlık görüntüsü, 20 sayfa/19 geçiş ve tek rapor dosyasını doğrular. Test imajını iş bitince kaldırır; saha dokunmatiğini taklit etmez.
