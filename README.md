# TahtaPilot 2

Öğretmenin Pardus ETAP akıllı tahtayı kendi telefonundan yönetmesini sağlayan sınıf aracı. Gönderilen dosya Pardus'un kendi programında açılır; telefon o programı, pencereleri ve sesi yönetir.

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
| `board/tahtapilotd` | Tahta hizmeti (systemd) | Rust |
| `board/tahtapilot-masaustu` | Masaüstü ajanı (öğretmen oturumu) | Rust |
| `board/tahtapilot-update` | Tahta güncelleyicisi | Rust |
| `apps/kumanda` | Öğretmen telefonu (PWA) | React + Vite |
| `packages/*` | Ortak protokol, görsel bileşenler, tema | TypeScript |
| `contracts/` | Protokolün tek kaynağı | JSON Schema |

## Gereksinimler

- Go 1.27+ (SQLite sürücüsü gereksinimi)
- Node.js 22+ ve pnpm 10+
- Rust stable (tahta yazılımı, `board/`)

## Komutlar

```sh
pnpm install
pnpm check            # her şeyi doğrular (bitti tanımı)
pnpm check --fast     # hızlı tur: yarış denetimi, clippy ve govulncheck yok

pnpm dev:server       # go run ./cmd/tahtapilot-server
pnpm dev:kumanda      # Vite, telefon PWA
```
