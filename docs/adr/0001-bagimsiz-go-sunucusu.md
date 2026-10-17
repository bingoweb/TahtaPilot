# ADR 0001: Bağımsız Go kontrol sunucusu

- Durum: Kabul edildi
- Tarih: 2026-10-17

## Bağlam
v0.1, Cloudflare Worker + Durable Object relay kullanıyordu. Aynı okul için ayrı bir proje (sahin-sevin-ogretmen-aktarim) VPS + Cloudflare Named Tunnel + HTTPS long-poll mimarisiyle canlıya çıktı ve MEB hattında WebSocket'e güvenmeme kararı aldı.

## Karar
TahtaPilot kendi Go sunucusunu (`cmd/tahtapilot-server`) bu repoda taşır. Tek statik binary, SQLite (`modernc.org/sqlite`), systemd, önünde Cloudflare Named Tunnel. aktarim projesindeki desenler (Ed25519 kayıt, imzalı istek, long-poll, Range ile devam eden indirme) **referans alınır, kod kopyalanmaz**; iki proje bağımsızdır.

## Sonuçlar
- Tek dil (Go) hem sunucu hem tahta hizmetinde; `internal/protocol` ortak.
- Worker/Durable Object ve R2 kaldırıldı. Büyük dosya için R2 ileride sunucunun imzalı URL'leriyle eklenebilir (ayrı ADR).
- Erişim katmanı ADR 0006'dadır: sunucu yalnız Cloudflare Named Tunnel arkasındadır; `workers.dev` üzerindeki Worker yalnız mantıksız bir yönlendiricidir, iş mantığı burada kalır.
- Sunucunun işletimi (VPS, yedek) bizim sorumluluğumuzda.

## Değerlendirilen seçenekler
- aktarim sunucusuna uç nokta eklemek — iki repo birbirine bağımlı olurdu.
- Cloudflare Worker'ı korumak — ikinci bir çalışma ortamı ve dil; MEB hattında WSS doğrulanmadı.
