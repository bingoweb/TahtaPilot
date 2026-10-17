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

1. `pnpm --filter @tahtapilot/sahne tauri build` (Linux'ta, Debian 12 container veya Pardus VM'de).
2. Üretilen `.deb`'i tahtaya kur.
3. Ölçütler (her biri için ekran fotoğrafı/video):
   - [ ] Tutamaç sağ kenarda, alt yarıda görünüyor, diğer pencerelerin üstünde kalıyor.
   - [ ] Tutamaca parmakla dokununca menü açılıyor; 5 sn sonra kapanıyor.
   - [ ] "Dikkat" → tam ekran sahne, "Derse dön" ile kapanıyor.
   - [ ] Sahne gizliyken masaüstü ve diğer uygulamalar dokunmatikle normal kullanılabiliyor.
   - [ ] Şeffaflık: sahne gizliyken tahtada siyah/gri kutu kalmıyor.
   - [ ] (click-through) `setIgnoreCursorEvents(true)` iken alttaki pencere tıklanabiliyor.
   - [ ] Cinnamon panel, ETAP klavyesi ve ETAP'ın kendi araç çubuğuyla çakışma yok.

## C. pdf.js performansı

20 sayfalık örnek PDF (`tools/etap-spike/ornek.pdf`, kullanıcı sağlar), sayfa geçişi < 300 ms, ağsız.

## D. Ortam bilgisi

```sh
cat /etc/os-release; echo $XDG_SESSION_TYPE; dpkg -l | grep -E 'libwebkit2gtk-4.1|cinnamon '; xrandr | head -3
```

**Geri dönüş:** B başarısızsa ADR 0002 "Geri dönüş" bölümü. Ajan kendi başına teknoloji değiştirmez.
