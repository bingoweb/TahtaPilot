# Görsel Dil ve Animasyon Kuralları

Projedeki **tüm** ikonlar ve ortak CSS hareketleri `packages/assets` içinde hazırdır (AGENTS.md D10). Telefondaki kısa hareket işlevleri `apps/kumanda/src/motion.ts` içindedir (Web Animations API, ADR 0022).
Galeri: `packages/assets/gallery.html` (tarayıcıda aç). Katalog: `packages/assets/ASSETS.md`.

Ajanların görevi bu varlıkları **doğru yerde kullanmaktır**, yenisini çizmek değil.

---

## 1. Karakter

**Resmî ve kurumsal** (ADR 0022, 2026-12-16): lacivert üst bant, açık sayfa, beyaz paneller; benzetme ve konsept yoktur. Renk, yazı tipi, ölçü ve hareketin tamamı `docs/DESIGN.md` içindedir; bu dosyayla çeliştiği her yerde DESIGN.md geçerlidir. Bu dosya yalnız varlık düzenini (ikon, hareket sınıfları, uygulama ikonu) anlatır. Hiçbir görsel üretilmez; her şey kodla çizilir.

## 2. İkonlar (`packages/assets/icons/*.svg`)

| Kural | Değer |
|---|---|
| Izgara | 24 × 24, içerik 2 px iç boşlukla 20 × 20 alanda |
| Çizgi | `stroke-width="2"`, `stroke-linecap="round"`, `stroke-linejoin="round"` |
| Renk | Yalnız `currentColor`. Sabit renk (hex) yasak. |
| Dolgu | `fill="none"`; küçük nokta vurguları `fill="currentColor"` olabilir |
| Boyut | Telefonda 24 px, tahtada en az 40 px (`docs/UX.md`) |
| Kullanım | Yalnız `<Icon name="..." />` (telefonda `@tahtapilot/assets/preact`). `<img src>` ile ikon kullanılmaz. |

Adlandırma Türkçe ve kebab-case: `sayac`, `arti-dakika`, `cevrimdisi`.

## 3. Sahneler

İllüstrasyon ve sahne yoktur. Boş ve hata durumları kare içinde bir ikondur (`apps/kumanda/src/StateMark.tsx`); renkler yalnız `var(--tp-*)`.

## 4. Hareket

Kısa geri bildirimler CSS sınıflarıdır (`packages/assets/animations/index.css`): `tp-press`, `tp-spin`, `tp-check-draw`, `tp-fade-in`. Ekran değişimi, Gönder sayfası, gönderim onayı ve yeni ekran görüntüsü `apps/kumanda/src/motion.ts` içindeki kısa işlevlerdir. Animasyon kütüphanesi yasaktır (GSAP, Lottie, Framer Motion, react-spring).

Değişmez kurallar:
1. **Sonsuz döngü** yalnız bir şey beklerken ya da canlıyken: `tp-spin`, gönderim çizgisi, canlı noktası (DESIGN.md §6).
2. **Yanıp sönme yok** (saniyede 3'ten fazla parlaklık değişimi yasak; nöbet riski).
3. `prefers-reduced-motion: reduce` → `motion.ts` işlevleri hiç oynamaz, döngüler durur.
4. Hareket durumu değiştirmez; yalnız görüntüdür.
5. Hareketin bitişine iş mantığı bağlanmaz (`animationend` ya da zaman çizelgesi sonuyla niyet gönderilmez).

## 5. Uygulama ikonu

`packages/assets/brand/app-icon.svg` (okuldan bağımsız TahtaPilot işareti). Üretilmiş boyutlar:
`brand/png/` (16–1024), PWA ikonları `brand/pwa/` (kumanda `public/icons/` aynı dosyaların kopyasıdır). PNG'ler SVG'den başsız Chrome ile çizilir. Tahta menüsünün simgeleri `board/tahtapilot-masaustu/menu/icons/` içindedir.

Okul logosu uygulama ikonuna **konmaz**; okul kimliği tema paketindedir (`shortMark`, renkler).

## 6. Yeni varlık gerekirse

1. Önce katalogda benzerini ara; çoğu durumda vardır.
2. Yoksa: `docs/STATUS.md` → "Açık sorular"a yaz, kullanıcıya sor.
3. Onaylanırsa bu belgedeki kurallarla çiz, `ASSETS.md`'ye ekle, `pnpm --filter @tahtapilot/assets gallery` ile galeriyi yenile. Varlık testi (`assets.test.ts`) kuralları otomatik denetler.
