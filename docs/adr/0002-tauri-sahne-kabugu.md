# ADR 0002: Sahne kabuğu Tauri 2 + React; hizmet ayrı süreç

- Durum: Kabul edildi (Kapı 0'a bağlı)
- Tarih: 2026-10-17

## Bağlam
v0.1 iki self-contained .NET yayını taşıyordu (~66 MiB `.deb`). Tahta ve telefon ayrı UI kodlarıydı. PDF sistem görüntüleyicisine devrediliyordu, bu yüzden telefondan sayfa çevrilemiyordu.

## Karar
- Tahtada iki süreç: `tahtapilotd` (Go, sistem hizmeti) ve Sahne kabuğu (Tauri 2 + React, kullanıcı oturumu). Aralarında Unix soket.
- Sahne bileşenleri `packages/scenes`'te; tahta ve telefon aynı bileşeni kullanır.
- PDF, kabuk içinde pdf.js ile açılır.
- Hedef X11. Wayland hedef değildir.

## Geri dönüş (Kapı 0 başarısız olursa)
Kapı 0 ölçütlerinden 1. madde (şeffaf + üstte + click-through) ETAP'ta sağlanamazsa:
1. Kabuk, Avalonia 12 (.NET) ile yeniden yazılır; `packages/core` reducer'ı mantık olarak C#'a taşınır ve **aynı** `contracts/fixtures` testlerini geçmek zorundadır.
2. Protokol, sunucu, hizmet, kumanda **değişmez**.
3. Bu karar yeni bir ADR (0002'nin yerini alır) ve kullanıcı onayıyla alınır.

## Sonuçlar
- UI tek dilde (TypeScript). Telefondaki önizleme tahtayla birebir.
- Linux'ta `libwebkit2gtk-4.1` bağımlılığı; ETAP imajında sürümü Faz 0'da kaydedilir.
- Rust yalnız ince yapıştırıcı.
