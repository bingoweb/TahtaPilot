# ETAP 23 Docker test ortamı

Gerçek tahtaya gitmeden, **ETAP 23'ün kendi paketleriyle** neyin açılabildiğini ölçmek için.

- **Taban:** resmî `pardus/yirmiuc:23.5` imajı ve resmî ETAP deposu `http://depo.etap.org.tr/etap yirmiuc`.
  - Docker Hub'daki `pardus/etap` imajı 2019 tarihli ETAP 5.2'dir; kullanılmaz.
- **Kurulu paketler:** ETAP'ın tahtalara kurduğu `eta-cinnamon-desktop` paketinin önerdiği masaüstü yazılımlarından ölçüm için gerekenler:
  - LibreOffice (Türkçe), VLC, Firefox ESR;
  - WebKitGTK 4.1, GStreamer;
  - `fonts-maarif` ve diğer yazı tipleri.
- **Bilinçli olarak dışarıda bırakılanlar:** önyükleme, sürücü ve dokunmatik paketleri (konteynerde çalışamazlar).

**Ne ölçer, ne ölçmez:**
- **Ölçer:** Office → PDF dönüştürme süresi ve doğruluğu, video/ses çözme (WebKit'in kullandığı GStreamer), paket kurulumu.
- **Ölçmez:** MEB ağı, dokunmatik, ekran ve gerçek donanım hızı. Bunlar Adım 1.16 saha paketiyle gerçek tahtada ölçülür.

## Kullanım (repo kökünden)

```sh
docker build -t tahtapilot/etap23:dev tools/etap-docker
docker run --rm -v "$PWD/tools/etap-spike/fixtures/content:/fixtures:ro" \
  -v "$PWD/tools/etap-docker/check.sh:/check.sh:ro" tahtapilot/etap23:dev \
  su ogretmen -c 'bash /check.sh /fixtures'
```

Sonuçlar ve tarih: `RESULTS.md`.
