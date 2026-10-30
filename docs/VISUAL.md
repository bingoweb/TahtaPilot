# Görsel Dil ve Animasyon Kuralları

Projedeki **tüm** ikon, illüstrasyon ve animasyonlar `packages/assets` içinde hazırdır (AGENTS.md D10).
Galeri: `packages/assets/gallery.html` (tarayıcıda aç). Katalog: `packages/assets/ASSETS.md`.

Ajanların görevi bu varlıkları **doğru yerde kullanmaktır**, yenisini çizmek değil.

---

## 1. Karakter

**“Sınıf Defteri”** (kullanıcı kararı, 2026-10-30): telefon öğretmenin kareli defteri, tahta sınıfın beyaz tahtası. Renk, yazı tipi, gölge, ölçü ve hareketin tamamı `docs/DESIGN.md` içindedir; bu dosyayla çeliştiği her yerde DESIGN.md geçerlidir. Bu dosya yalnız varlık düzenini (ikon, illüstrasyon, animasyon sınıfları) anlatır.

## 2. İkonlar (`packages/assets/icons/*.svg`)

| Kural | Değer |
|---|---|
| Izgara | 24 × 24, içerik 2 px iç boşlukla 20 × 20 alanda |
| Çizgi | `stroke-width="2"`, `stroke-linecap="round"`, `stroke-linejoin="round"` |
| Renk | Yalnız `currentColor`. Sabit renk (hex) yasak. |
| Dolgu | `fill="none"`; küçük nokta vurguları `fill="currentColor"` olabilir |
| Boyut | Telefonda 24 px, tahtada en az 40 px (`docs/UX.md`) |
| Kullanım | Yalnız `<Icon name="..." />` (`@tahtapilot/assets/react`). `<img src>` ile ikon kullanılmaz. |

Adlandırma Türkçe ve kebab-case: `sayac`, `arti-dakika`, `cevrimdisi`.

## 3. İllüstrasyonlar (`packages/assets/illustrations/*.svg`)

- `viewBox="0 0 320 240"`, düz şekiller, en çok 4 renk.
- Renkler yalnız CSS değişkeni: `var(--tp-accent)`, `var(--tp-ink)`, `var(--tp-surface)`, `var(--tp-line)`, `var(--tp-good)`, `var(--tp-warn)`. Böylece okul teması otomatik uygulanır.
- Yalnız `<Illustration name="..." />` ile, satır içi (inline) olarak kullanılır; `<img>` CSS değişkenlerini görmez.
- Kullanım yeri: boş durumlar, hata ekranları, eşleştirme adımları. Ana ekranda süs olarak kullanılmaz.

## 4. Animasyonlar (`packages/assets/animations/*.css`)

Tüm animasyonlar **yalnız CSS** (keyframes + sınıf). Animasyon kütüphanesi yasak (Lottie, GSAP, Framer Motion, react-spring).

| Sınıf | Süre | Ne zaman |
|---|---|---|
| Mikro (`tp-press`, `tp-fade-*`, `tp-check-draw`) | ≤ 200 ms | Dokunma geri bildirimi, küçük geçişler |
| Sahne (`tp-scene-enter`, `tp-attention-enter`, `tp-page-turn`) | ≤ 600 ms | Sahne değişimi, sayfa çevirme |
| Kutlama (`tp-timer-done`, `tp-confetti`, `tp-picker-*`, `tp-score-bump`) | ≤ 1500 ms | Süre bitti, seçim yapıldı, puan |

Değişmez kurallar:
1. **Sonsuz döngü yok** — istisnalar: telefonda `tp-spin` (bağlanıyor), tahtada lazer noktası (`tp-laser`) ve yalnız bekleme ekranlarında `tp-ruler-scan` ile `tp-circle-wait` (DESIGN.md §6).
2. **Yanıp sönme yok** (saniyede 3'ten fazla parlaklık değişimi yasak; nöbet riski).
3. `prefers-reduced-motion: reduce` → her animasyon 0–1 kez, yalnız opaklık. Bu, `animations/index.css` içinde merkezi olarak uygulanır; bileşen bunu yeniden yazmaz.
4. Animasyon durumu değiştirmez; yalnız görüntüdür. Durum reducer'dadır.
5. Animasyon bitişine iş mantığı bağlanmaz (`animationend` ile niyet gönderilmez).

## 5. Uygulama ikonu

`packages/assets/brand/app-icon.svg` (okuldan bağımsız TahtaPilot işareti). Üretilmiş boyutlar:
`brand/png/` (16–1024), PWA ikonları `brand/pwa/`. Tauri ikonları `apps/sahne/src-tauri/icons/` (bu dosyadan `pnpm --filter @tahtapilot/sahne tauri icon` ile üretilir).

Okul logosu uygulama ikonuna **konmaz**; okul kimliği tema paketindedir (`shortMark`, renkler).

## 6. Yeni varlık gerekirse

1. Önce katalogda benzerini ara; çoğu durumda vardır.
2. Yoksa: `docs/STATUS.md` → "Açık sorular"a yaz, kullanıcıya sor.
3. Onaylanırsa bu belgedeki kurallarla çiz, `ASSETS.md`'ye ekle, `pnpm --filter @tahtapilot/assets gallery` ile galeriyi yenile. Varlık testi (`assets.test.ts`) kuralları otomatik denetler.
