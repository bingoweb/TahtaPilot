# TahtaPilot 2

Pardus ETAP akıllı tahtayı bir **sahne**, öğretmenin telefonunu o sahnenin **kumandası** yapan sınıf aracı.

> Bu repo yeniden kuruldu. Eski .NET/Avalonia sürümü `legacy/v0.1` dalında ve `v0.1-legacy` etiketinde durur.

## Nereden başlamalı

| Kimsin | Oku |
|---|---|
| Yapay zeka ajanı | `AGENTS.md` → `docs/STATUS.md` → `docs/ROADMAP.md` |
| Geliştirici | Bu dosya → `docs/ARCHITECTURE.md` |

## Bileşenler

| Yol | Ne | Teknoloji |
|---|---|---|
| `cmd/tahtapilot-server` | Bulut kontrol sunucusu | Go |
| `cmd/tahtapilotd` | Tahta hizmeti (systemd) | Go |
| `apps/sahne` | Tahta ekranı (kullanıcı oturumu) | Tauri 2 + React |
| `apps/kumanda` | Öğretmen telefonu (PWA) | React + Vite |
| `packages/*` | Ortak protokol, reducer, sahneler, tema | TypeScript |
| `contracts/` | Protokolün tek kaynağı | JSON Schema |

## Gereksinimler

- Go 1.27+ (SQLite sürücüsü gereksinimi)
- Node.js 22+ ve pnpm 10+
- Rust stable (yalnız `apps/sahne` için)
- Linux'ta Tauri için: `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`

## Komutlar

```sh
pnpm install
pnpm check            # her şeyi doğrular (bitti tanımı)
pnpm check --fast     # cargo clippy hariç

pnpm dev:server       # go run ./cmd/tahtapilot-server
pnpm dev:board        # go run ./cmd/tahtapilotd
pnpm dev:kumanda      # Vite, telefon PWA
pnpm dev:sahne        # Tauri geliştirme penceresi
```
