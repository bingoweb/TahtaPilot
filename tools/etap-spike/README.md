# Faz 0 saha denemesi (gerçek ETAP tahtası)

Amaç: Kapı 0'ı **kanıtla** geçmek. Sonuçlar `RESULTS.md`'ye yazılır. Ajan "geçti" diyemez; kanıtı kullanıcı getirir.

## A. Ağ (tp-netprobe)

1. Geliştirme makinesinde: `GOOS=linux GOARCH=amd64 CGO_ENABLED=0 go build -o tp-netprobe ./cmd/tp-netprobe`
2. Dosyayı USB ile tahtaya kopyala (tahta GitHub vb. sitelere erişemeyebilir).
3. Tahtada, öğretmen oturumunda: `chmod +x tp-netprobe && ./tp-netprobe -urls "https://tahta.<alan>,https://<ad>.workers.dev" > rapor.md`
4. `rapor.md`'yi `RESULTS.md` → "Ağ" bölümüne yapıştır.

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
