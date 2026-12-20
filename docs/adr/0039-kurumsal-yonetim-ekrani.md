# ADR 0039: Yönetim ekranı kurumsal bir yönetim panelidir

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: "gerçek, profesyonel ve çok kurumsal bir şirketin uygulaması gibi olmalı")
- Yerini aldığı: ADR 0038 ve ADR 0037'nin görünüşle ilgili maddeleri; ağaç gezinti, Alt+1…9 ve Ctrl+K kaldı

## Bağlam

Çizgilerle çizilmiş terminal de gotik terminal de beğenilmedi: ikisi de gerçek bir kurum programına benzemiyordu. TahtaPilot'un telefonda, laboratuvarda ve tahtada kullandığı resmî dil (ADR 0022) ise hazırdı ve onaylıydı.

## Karar

1. **Tek ürün, tek dil.** Yönetim ekranı ortak `tokens.css` renklerini kullanır: lacivert üst bant ve altında kırmızı çizgi, beyaz paneller, gri başlık şeritleri. `ui/src/office.css` yalnız geniş ekranın gerektirdiklerini ekler: biraz daha açık ince çizgiler, terminalin koyu renkleri.
2. **Yazı tipi IBM Plex Sans'tır.** IBM Plex Mono yalnız tahtanın kendi yazdıkları içindir: terminal, kayıtlar, düzenlenen metinler.
3. **Okulun logosu sol üstte, panelin beyazı üstünde, kutusuz durur.** Logo beyaz zemin için çizilmiştir; telefondaki dosyanın aynısıdır (`packages/theme/themes/sahin-sevin-logo.webp`). Üç boyutlusu yapılmadı: bu boyutta düz logo daha okunur ve daha resmîdir.
4. **Süs yoktur.** Göz, damlalar, gotik harfler, harflere dönüşen görüntü ve komut satırı gibi yazılan yol kalktı. Ölçümler düz çubuk ve çizgi grafiktir. Bağlantı kopunca son görüntü grileşir ve "Son görüntü" yazar.
5. `src/paint.rs` canlı ekranın üstündeki çubuğu, bağlantı panelini ve şeridi aynı renklerle çizer.

## Sonuçlar

- Iosevka ve Jacquard 24 çıktı.
- Yeni bir renk önce ortak token'larda aranır; `office.css`'e yalnız bu ekrana özgü olan girer.
