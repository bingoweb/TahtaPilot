# Durum

> Her adımdan sonra güncellenir (AGENTS.md §7). En yeni bilgi en üstte.

## Şu an

- **Aktif faz:** Faz 0 — İskelet ve keşif
- **Sıradaki adım:** Adım 0.2 — VPS + Cloudflare Tunnel (kullanıcı), ardından 0.4 (MEB ağı ölçümü)
- **Bekleyen kullanıcı işleri:** Adım 0.2 (VPS + Tunnel), 0.3 (workers.dev), 0.4 (tahtada `tp-netprobe`)
- **Not:** Adım 0.1 iskeleti kuran tarafından tamamlandı (bağımlılıklar kuruldu, Tauri ikonları üretildi, `pnpm check` tam hali geçti).

## Sabit bilgiler (kullanıcıdan)

- Okul: ilkokul; **her öğretmenin kendi tahtası var**, tahtalar paylaşılmaz (ADR 0005).
- Tahtalar: Pardus ETAP 23, **MEB sertifikalı internet**; birçok site engelli, **Cloudflare erişilebilir** (ADR 0006).
- MEB'den / okuldan izin istemek **mümkün değil**.
- Öğretmen telefonları **yalnız mobil veri** kullanır; MEB ağına bağlanmaz (AGENTS.md D9).
- Kullanıcının bir VPS'i var; erişim Cloudflare Named Tunnel ile planlanıyor.
- Ticari değil; yalnız bu okulda kullanılacak.
- Tunnel alan adı: _(Adım 0.2'de yazılacak)_
- workers.dev adresi: _(Adım 0.3'te yazılacak)_

## Günlük

### 2026-10-17 — İskelet kuruldu
- v0.1 (.NET/Avalonia) `legacy/v0.1` dalında ve `v0.1-legacy` etiketinde korundu; commit edilmemiş skor tablosu çalışması da o dala alındı.
- `main` sıfırdan kuruldu: belgeler, sözleşmeler, Go iskeleti, TS paketleri, Kumanda/Sahne iskeletleri, varlık paketi.
- Doğrulama: aşağıdaki "Son pnpm check" bölümü.

## Son `pnpm check`

2026-10-17, Windows geliştirme makinesi (Go 1.27.1, Node 26, pnpm 12.10, Rust 1.99) — **Hepsi geçti**:

- guards: kural ihlali yok
- gofmt, go vet: temiz
- go test: 6 paket (protocol fixture'ları, identity, reqsign, config, server probe'ları, board IPC + uç nokta seçici)
- contracts: fixture'lar JSON Schema (ajv 2020-12) ile uyumlu
- tsc: tüm paketler ve uygulamalar
- vitest: 110 test (protocol 20, core 28, assets 51, scenes 8, theme 3)
- cargo check: `apps/sahne/src-tauri` (Tauri 2, capabilities doğrulandı)
- Ek: `pnpm --filter @tahtapilot/kumanda build` ve `@tahtapilot/sahne build` başarılı
- Ek: `tp-netprobe` yerel sunucuya karşı uçtan uca çalıştı (long-poll + WebSocket probe)

## Açık sorular

- (yok)
