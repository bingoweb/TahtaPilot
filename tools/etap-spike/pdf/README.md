# Gömülü PDF saha testi

Öğretmen için PDF testi **TahtaPilot Saha Testleri** uygulamasındadır: **Tüm testleri başlat** veya **20 sayfalık PDF → Testi başlat**. PDF dosyası seçimi, USB'den örnek dosya taşıma ve ayrı rapor birleştirme gerekmez.

20 sayfalık standart örnek uygulama tarafından yerel olarak oluşturulur. Her sayfada metin ve mevcut uygulama ikonundan JPEG bulunur. Örnek kimliği, SHA-256 ve boyut bilgileri rapora yazılır. pdf.js 6.4.299 legacy sürümü, eşleşen worker, CMap/font/decoder/lisans dosyaları pakettedir. CSP yalnız yerel kaynaklara izin verir; Wasm ve OffscreenCanvas kapalıdır. İlk sayfa hazırlıktır; sonraki 19 geçiş `getPage` isteği, canvas render ve iki `requestAnimationFrame` ile sonraki boyama fırsatına kadar ölçülür. Her biri kesin olarak `< 300 ms` olmalıdır.

Sonuç aynı otomatik saha raporuna yazılır. Standart örneğin sonucu farklı ders PDF'lerinin her durumda aynı sürede açılacağı anlamına gelmez. Gerçek ETAP ölçümünü kullanıcı yapar; masaüstü, tarayıcı ve geliştirici Xvfb raporları saha kabulü sayılmaz.

Güncel kullanıcı akışı, tek paket derlemesi ve rapor konumu: [üst README](../README.md).

## Geliştirici denemesi

Bu klasördeki önceki `page.ts`/ölçüm modeli, isteğe bağlı dosya denemesi ve regresyon kontrolleri için korunur. Geliştirme derlemesinin `#pdf-spike` tarayıcı girişi bu aracı açar; öğretmene ayrı saha paketi olarak verilmez. Ortak renderer `apps/sahne/src/dev/pdfBackend.ts`, otomatik standart örnek `AutoPdf.tsx`/ `fixture.ts`, birleşik rapor `FieldCenter.tsx` içindedir. Ürün protokolüne PDF niyeti eklenmez; normal üretim derlemesi saha modüllerini çıkarır.
