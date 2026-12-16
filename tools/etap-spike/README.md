# Faz 0 saha araçları

Faz 0'da tahtanın MEB ağında nasıl davrandığını ölçmek için kullanılan araçlar. Tauri ile yapılmış "TahtaPilot Saha Testleri" uygulaması, Tauri kabuğuyla birlikte Adım 5.9a'da (2026-12-16) kaldırıldı. Bugün tahtayla ilgili ölçümler uzaktan laboratuvardan (`tp-lab`, ADR 0014) ve tahtanın öz sınamasından gelir.

Kalanlar:

- `build-netprobe.mjs`: `cmd/tp-netprobe` ağ ölçüm aracını Linux/amd64 için `dist/` altına derler ve SHA-256 değerini yazar. Kullanımı için bkz. `NETPROBE-KART.md` ve `infra/vps/README.md`.
- `RESULTS.md`: Faz 0 ağ ölçümlerinin sonuçları.
- `saha/targets.json`: ölçülen sunucu adresleri (`https://tahtapilot.taylansoylu.tech` ve önündeki `https://tahtapilot-edge.taylansoylu.workers.dev`); `internal/fieldtests` bu dosyayı okur.
- `fixtures/content/`: örnek Word, PowerPoint, video ve ses dosyaları; `cmd/tp-lab` sınamaları kullanır.
