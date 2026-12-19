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
| `server/tahtapilot-sunucu` | Bulut kontrol sunucusu | Rust |
| `server/tahtapilot-server-update` | Sunucunun güncelleyicisi | Rust |
| `server/tp-*` | Tünel, uzaktan laboratuvar ve sürüm araçları | Rust |
| `board/tahtapilotd` | Tahta hizmeti (systemd) | Rust |
| `board/tahtapilot-masaustu` | Masaüstü ajanı (öğretmen oturumu) | Rust |
| `board/tahtapilot-update` | Tahta güncelleyicisi | Rust |
| `apps/kumanda` | Öğretmen telefonu (PWA) | React + Vite |
| `packages/*` | Ortak protokol, görsel bileşenler, tema | TypeScript |
| `contracts/` | Protokolün tek kaynağı | JSON Schema |

## Gereksinimler

- Node.js 22+ ve pnpm 10+
- Rust stable (tahta yazılımı, sunucu ve araçlar)

## Komutlar

```sh
pnpm install          # gönderim öncesi taramayı da açar (.githooks)
pnpm check            # her şeyi doğrular (bitti tanımı)
pnpm check --fast     # hızlı tur: clippy yok

pnpm dev:server       # sunucu, 127.0.0.1:8080
pnpm dev:kumanda      # Vite, telefon PWA
```
