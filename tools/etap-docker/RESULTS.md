# ETAP 23 Docker ölçümleri

## 2026-10-29 (Claude, Windows + Docker Desktop)

**Ortam:**
- Pardus GNU/Linux 23.5 (yirmiuc) ve ETAP deposu.
- LibreOffice 7.4.7.2.
- WebKitGTK 2.50.6-1~deb12u2. Sahadaki gerçek tahtada 2.50.4 vardı.

| Dosya | Sonuç |
|---|---|
| `ornek.docx` (2 sayfa, tablo, Türkçe karakter) | PDF'e çevrildi, 1,2 sn, 2 sayfa; Türkçe karakterler ve tablo doğru |
| `ornek.pptx` (3 slayt) | PDF'e çevrildi, 0,9 sn, 3 sayfa (her slayt bir sayfa) |
| `ornek-vp9.webm` | Çözüldü |
| `ornek.mp3` | Çözüldü |
| `ornek-h264.mp4` | **Yalnız `gstreamer1.0-libav` varken** çözüldü |

**Önemli bulgu (H.264 MP4):**
- `libwebkit2gtk-4.1-0` paketi `gstreamer1.0-libav`, `gstreamer1.0-plugins-bad` ve `gstreamer1.0-gl` paketlerini zorunlu tutmaz, yalnız **tavsiye eder**.
- Bu paketler kurulmadan yapılan ilk ölçümde H.264 MP4 çözülemedi; kurulunca çözüldü.
- ETAP, tavsiye edilen paketleri de kurar (apt'nin varsayılanı). Bu yüzden gerçek tahtada büyük olasılıkla vardır.
- Kesin cevap Adım 1.16 saha paketindeki WebKit `canPlayType` ve GStreamer ölçümünden gelecek.
- TahtaPilot `.deb` paketi `gstreamer1.0-libav` paketini **Recommends** eder.

**Ölçülmeyenler:** MEB ağı, dokunmatik, ekran, gerçek donanım hızı. Bunlar Adım 1.16'da ölçülür.
