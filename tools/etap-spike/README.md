# Faz 0 saha denemesi (gerçek ETAP tahtası)

Amaç: Kapı 0'ı **kanıtla** geçmek. Sonuçlar `RESULTS.md`'ye yazılır. Ajan "geçti" diyemez; kanıtı kullanıcı getirir.

## A. Ağ (tp-netprobe)

1. Geliştirme makinesinde, kendi kullanıcı oturumunda repo kökünden: `node tools/etap-spike/build-netprobe.mjs`. Windows ve Linux'ta aynı komut kullanılır; Node ve Go kurulu olmalıdır. Betik başka bir klasörden mutlak yoluyla da çağrılabilir.
2. Üretilen `dist/` klasöründeki `tp-netprobe`, `tp-netprobe.sha256` ve `NETPROBE-KART.md` dosyalarını USB'ye kopyala. Binary `linux/amd64`, `CGO_ENABLED=0` ile üretilir; derleme çıktıları Git'e girmez.
3. Tahtada, öğretmenin normal oturumunda [beş adımlık kartı](NETPROBE-KART.md) uygula. Tunnel ve workers.dev adresleri önce Adım 0.2 / 0.3 ile yayımlanmış olmalıdır.
4. `rapor.md`'yi tarih ve tahta modeliyle birlikte `RESULTS.md` → "A. Ağ" bölümüne ekle. Yerel derleme doğrulaması saha kabulü değildir.

Derleme betiğinin entegrasyon testi (repo kökünden): `pnpm exec vitest run tools/etap-spike/build-netprobe.test.ts`. Gerçek Go derlemesinin Linux/amd64 ve CGO ayarlarını, ELF başlığını, SHA-256 dosyasını ve hatalı derlemede hata kodunu doğrular. Ardından tam `pnpm check` çalıştırılır.

Karar tablosu:

| Sonuç | Karar |
|---|---|
| Tunnel alan adı `/healthz` tamam | Birincil uç nokta budur |
| Tunnel engelli, workers.dev tamam | `TP_SERVER_URLS` sırası değişir; ADR 0006'ya not |
| İkisi de engelli | **DUR.** Kullanıcıya rapor. Başka barındırma deneme. |
| long-poll 25 sn kesiliyor | `TP_POLL_HOLD` = kesilme süresi × 0.8 |
| WebSocket geçiyor | Faz 3'te tahta WSS hızlandırıcısı değerlendirilebilir |
| TLS zincirinde MEB vereni görünüyor | Beklenen durum; pinning yok kuralı doğrulanmış olur |

## B. Pencere davranışı (Tauri)

### Deneme paketini üretme (Adım 0.5)

Ön koşul: Docker Desktop'ın Linux motoru çalışıyor; repo bağımlılıkları `pnpm install` ile kurulu. Komutları Windows'ta **kendi masaüstü kullanıcı oturumunda**, repo kökünden çalıştır. İlk çalıştırmada derleme araçları ve Rust bağımlılıkları indirilir.

Paket üretimi ve ayrı temiz Debian 12 container'ında `apt install` doğrulaması birlikte:

```powershell
pnpm exec vitest run tools/etap-spike/build-sahne.test.ts
```

Yalnız paket üretmek için aynı betiğin doğrudan Docker çağrısı:

```powershell
$tpRepo = (Get-Location).Path
$tpSahneOut = Join-Path $tpRepo 'tools\etap-spike\dist\sahne'
New-Item -ItemType Directory -Path $tpSahneOut -Force | Out-Null
docker run --rm --platform linux/amd64 `
  --mount "type=bind,source=$tpRepo,target=/src,readonly" `
  --mount "type=bind,source=$tpSahneOut,target=/out" `
  --mount type=volume,source=tahtapilot-sahne-cache,target=/cache `
  node:26.11.1-bookworm-slim bash /src/tools/etap-spike/build-sahne.sh
```

`dist/sahne/` içinde `.deb`, ona ait `.deb.sha256` ve araç/paket sürümlerini gösteren `build-info.txt` oluşur. Entegrasyon testi ayrıca `build.log` ve `install.log` yazar. Container kaynağı salt okunur alıp Linux dosya sistemine kopyalar; Windows `node_modules` ve Rust `target` klasörlerini yeniden kullanmaz. Kaynak kopyasındaki kilit dosyalarıyla derler; asıl kilit dosyalarını değiştirmez. Pnpm/Rust/derleme önbellekleri yalnız `tahtapilot-sahne-cache` Docker volume'undadır. Derleme bağımlılıkları kilitli kurulur (`--frozen-lockfile`, `--locked`).

Debian 12 tabanı ve WebKitGTK bağımlılıkları [Tauri Linux ön koşulları](https://v2.tauri.app/start/prerequisites/#linux) ve [Debian paketleme rehberine](https://v2.tauri.app/distribute/debian/) dayanır. Bu Adım 0.5 paketi Sahne kabuğunun saha denemesi içindir; gerçek pencere davranışını Adım 0.6'da kullanıcı doğrular.

### Tahtada doğrulama (Adım 0.6)

1. `.deb` ve eşleşen `.deb.sha256` dosyasını USB ile tahtaya kopyala. Aynı klasörde `sha256sum -c ./*.deb.sha256` ile doğrula.
2. Terminalde dosyanın bulunduğu klasörden `sudo apt install ./<paket-adı>.deb` çalıştır (gerçek dosya adını kullan; boşluk varsa yolu tırnakla). Uygulama menüsünden **TahtaPilot Sahne**'yi aç.
3. Ölçütler (her biri için ekran fotoğrafı/video); sonuçları tarih ve tahta modeliyle `RESULTS.md` §B'ye ekle:
   - [ ] Tutamaç sağ kenarda, alt yarıda görünüyor, diğer pencerelerin üstünde kalıyor.
   - [ ] Tutamaca parmakla dokununca menü açılıyor; 5 sn sonra kapanıyor.
   - [ ] "Dikkat" → tam ekran sahne, "Derse dön" ile kapanıyor.
   - [ ] Sahne gizliyken masaüstü ve diğer uygulamalar dokunmatikle normal kullanılabiliyor.
   - [ ] Şeffaflık: sahne gizliyken tahtada siyah/gri kutu kalmıyor.
   - [ ] (click-through) `setIgnoreCursorEvents(true)` iken alttaki pencere tıklanabiliyor.
   - [ ] Cinnamon panel, ETAP klavyesi ve ETAP'ın kendi araç çubuğuyla çakışma yok.

## C. pdf.js performansı

Deneme sayfası ve ayrıntılı ölçüm kartı: [pdf/README.md](pdf/README.md). pdf.js ve worker, font / CMap / decoder dosyalarıyla birlikte pakete gömülür. Sayfa yalnız geliştirme menüsünde açılır; ölçüm dosyası bu cihazda kalır.

§B'deki Docker komutuna `--env VITE_ETAP_SPIKE=1` ekle, çıktı klasörünü `tools\etap-spike\dist\pdf-sahne` seç. Örnek (Windows'ta repo kökünden):

```powershell
$tpRepo = (Get-Location).Path
$tpPdfOut = Join-Path $tpRepo 'tools\etap-spike\dist\pdf-sahne'
New-Item -ItemType Directory -Path $tpPdfOut -Force | Out-Null
docker run --rm --platform linux/amd64 --env VITE_ETAP_SPIKE=1 `
  --mount "type=bind,source=$tpRepo,target=/src,readonly" `
  --mount "type=bind,source=$tpPdfOut,target=/out" `
  --mount type=volume,source=tahtapilot-sahne-cache,target=/cache `
  node:26.11.1-bookworm-slim bash /src/tools/etap-spike/build-sahne.sh
```

20 sayfalık temsili PDF kullanıcı tarafından sağlanır. Gerçek tahtada internet kapalıyken tutamaç → **Geliştirme: PDF denemesi** → **Yerel PDF seç** → **20 sayfayı ölç**. Raporu indirip tarih / tahta modeli / ekran kanıtıyla `RESULTS.md` §C'ye yaz. **19 geçişin her biri < 300 ms** olmalıdır. Adım 0.7b ve Kapı 0 kullanıcı/saha doğrulaması bekler.

## D. Ortam bilgisi

```sh
cat /etc/os-release; echo $XDG_SESSION_TYPE; dpkg -l | grep -E 'libwebkit2gtk-4.1|cinnamon '; xrandr | head -3
```

**Geri dönüş:** B başarısızsa ADR 0002 "Geri dönüş" bölümü. Ajan kendi başına teknoloji değiştirmez.
