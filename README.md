# TahtaPilot | Şahin Sevin

Şahin Sevin İlkokulu için geliştirilen Pardus ETAP odaklı akıllı sınıf kontrol sistemi.

## İlk dikey dilim

- Avalonia masaüstü kontrol paneli (`src/TahtaPilot.Desktop`)
- ASP.NET Core yerel gateway + SignalR (`src/TahtaPilot.Gateway`)
- Telefon tarayıcısı için React/Vite kumanda (`apps/mobile`)

## Teknoloji

- .NET 10 LTS
- Avalonia 12.1.x
- ASP.NET Core + SignalR
- React + TypeScript + Vite
- pnpm

## Geliştirme

```powershell
dotnet build TahtaPilot.slnx
pnpm install
pnpm mobile:build
```

Yerel gateway varsayılan olarak `http://127.0.0.1:7147` üzerinde çalışır. Mobil arayüzün canlı smoke testi için gateway ve Vite geliştirme sunucusu açıkken `pnpm mobile:smoke` kullanılabilir.

## Pardus / Debian paketi

Windows geliştirme makinesinde Linux self-contained yayınını ve Debian staging ağacını doğrulamak için:

```powershell
./scripts/prepare-linux-release.ps1
```

Pardus/Debian üzerinde gerçek `.deb` üretmek için:

```bash
./scripts/build-deb.sh 0.1.0
```

Windows geliştirme makinesinde Docker Desktop açıksa aynı gerçek `.deb` paketi Debian 12 container içinde üretilebilir:

```powershell
./scripts/build-deb-docker.ps1 -Version 0.1.0
```

Bu yol Windows bind mount izinlerini Linux paket standartlarına göre normalize eder ve çıktıyı `artifacts/tahtapilot_0.1.0_amd64.deb` olarak bırakır.

Üretilen paketi temiz Debian 12 container içinde gerçekten kurup Gateway ve native bağımlılıkları doğrulamak için:

```powershell
docker run --rm --mount "type=bind,source=${PWD},target=/work,readonly" debian:12-slim sh /work/scripts/smoke-deb-container.sh
```

Paket Gateway'i systemd servisi olarak kurar, TahtaPilot'u uygulama menüsüne ekler ve kullanıcı oturumunda otomatik başlatır.

Relay kullanımı için Pardus'ta `/etc/tahtapilot/relay.env` içindeki `Relay__BaseUrl` değeri Cloudflare Worker'ın HTTPS adresine ayarlanır ve `sudo systemctl restart tahtapilot-gateway` çalıştırılır.

## Relay geliştirme

Cloudflare Worker + Durable Object relay yerelde:

```powershell
pnpm relay:assets
pnpm relay:dev
```

Relay typecheck ve smoke testleri:

```powershell
pnpm relay:typecheck
pnpm relay:smoke
pnpm relay:bridge-smoke
pnpm mobile:relay-smoke
```

## Yerel içerik paylaşımı

Tahta ve telefon aynı ağdaysa mobil kumandadaki **Tahtaya gönder** panelinden JPEG, PNG ve PDF (en fazla 15 MiB) veya http/https linki gönderilebilir. Geçici dosyalar 30 dakika tutulur ve otomatik temizlenir.

## Sınıf araçları

- **Dikkat modu:** tam ekran, topmost Şahin Sevin odak ekranı; telefondan veya kayan araç çubuğundan açılır.
- **Sayaç:** büyük sınıf sayacı; 5 dakika hızlı başlatma, duraklat/devam, +1 dakika ve başa dön kontrolleri.

Canlı paylaşım smoke testleri:

```powershell
pnpm mobile:share-smoke
pnpm mobile:share-ui-smoke
```

Mobil veri / relay üzerinden dosya paylaşımı Cloudflare R2 transfer katmanını kullanır. Transfer nesneleri 30 dakika ömürlüdür ve Durable Object alarmı ile temizlenir. Yerel geliştirmede Wrangler/Miniflare R2 emülasyonu kullanılır:

```powershell
pnpm relay:r2-share-smoke
pnpm mobile:relay-share-ui-smoke
```

Gerçek Cloudflare deploy öncesinde `tahtapilot-transfers` R2 bucket'ı oluşturulmalı ve `infra/relay/wrangler.jsonc` içindeki binding ile aynı isimde olmalıdır.

