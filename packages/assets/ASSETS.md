# Varlık Kataloğu

Her varlığın **nerede** kullanılacağı burada sabittir. Bir ekranı yaparken önce bu tabloya bak.
Görmek için: `packages/assets/gallery.html`. Kurallar: `docs/VISUAL.md`.

## İkonlar (`<Icon name="…" />`)

| Ad | Anlam | Kullanım yeri | Faz |
|---|---|---|---|
| `dikkat` | Dikkat modu | Kumanda Araçlar, tahta yay menüsü | 1 |
| `sayac` | Sayaç | Kumanda Araçlar, yay menüsü | 1 |
| `arti-dakika` | Süreye 1 dk ekle | Kumanda Canlı (sayaç açıkken) | 1 |
| `duraklat` / `devam` | Sayaç duraklat / devam | Kumanda Canlı | 1 |
| `kapat` | Kapat / iptal | Tüm diyaloglar, sayaç kapat, yay menüsü kapat | 1 |
| `tutamac` | Kenar tutamacı | Tahta tutamaç penceresi | 1 |
| `telefon` | Bağlı telefon | Tahta kontrol rozeti, eşleştirme | 1 |
| `tahta` | Tahta | Kumanda başlık, eşleştirme | 1 |
| `kamera` | Fotoğraf çek | Kumanda Gönder (Adım 2.5) | 1 |
| `video` | Video içerik | Tahta içerik sahnesi, telefon önizlemesi, Çanta (2.4, 2.5) | 1 |
| `ses` | Ses içerik | Tahta içerik sahnesi, telefon önizlemesi, Çanta (2.4, 2.5) | 1 |
| `bulut` / `cevrimdisi` | Bağlantı var / yok | Kumanda bağlantı göstergesi | 1 |
| `yukleniyor` | Bağlanıyor | Kumanda (yalnız `tp-spin` ile) | 1 |
| `onay` | Başarılı (ack ok) | Kumanda geri bildirim (`tp-check-draw`), tahta onay kartı | 1 |
| `uyari` | Hata | Kumanda hata satırı | 1 |
| `bilgi` | Bilgi | Ayarlar, yardım metinleri | 1 |
| `qr` | Yeni cihaz ekle | Tahta ayarları | 1 |
| `kilit` | Sahiplik / güvenlik | Tahta ayarları "sahipliği sıfırla" | 1 |
| `ayarlar` | Ayarlar | Tahta tutamaç menüsü (uzun bas) | 1 |
| `canta` | Ders çantası | Kumanda Çanta sekmesi | 2 |
| `gonder` | Tahtaya gönder | Kumanda Çanta | 2 |
| `pdf` / `gorsel` / `baglanti` | İçerik türü | Çanta listesi, içerik sahnesi | 2 |
| `sonraki` / `onceki` | Sayfa | Kumanda Canlı (içerik açıkken) | 2 |
| `yakinlastir` / `uzaklastir` | Zoom | Kumanda Canlı (içerik açıkken) | 2 |
| `ilk` / `son` | İlk / son sayfa | Kumanda uzaktan kumandası (Faz 5.6) | 5 |
| `sigdir` / `tam-ekran` | Sığdır / tam ekran | Kumanda uzaktan kumandası | 5 |
| `geri-sar` / `ileri-sar` | 10 sn geri / ileri | Kumanda uzaktan kumandası (medya) | 5 |
| `pencere` | Tahtadaki pencereler | Kumanda Pencereler sekmesi | 5 |
| `masaustu` | Masaüstünü göster | Kumanda Pencereler sekmesi | 5 |
| `sessiz` | Ses kapalı | Kumanda Sistem sekmesi | 5 |
| `guc` | Kapat / yeniden başlat | Kumanda Sistem sekmesi | 5 |
| `secici` | Öğrenci seç | Araçlar, yay menüsü | 3 |
| `sinif-listesi` | Sınıf listesi | Seçici ayarları | 3 |
| `kisi-yok` | Bugün yok | Seçici | 3 |
| `geri-al` | Seçimi geri al | Seçici, takımlar | 3 |
| `takimlar` | Takımlar | Araçlar, yay menüsü | 3 |
| `kupa` | Kazanan takım | Takımlar sahnesi | 3 |
| `sifirla` | Puanları sıfırla | Takımlar | 3 |
| `lazer` | Lazer işaretçi | Araçlar | 3 |
| `karart` | Ekranı karart | Araçlar, yay menüsü | 3 |
| `dondur` | Görüntüyü dondur | Araçlar | 3 |
| `zil` | Zil / teneffüs | Tema ayarları, teneffüs | 3 |

## İllüstrasyonlar (`<Illustration name="…" />`)

| Ad | Kullanım yeri | Faz |
|---|---|---|
| `eslestirme-qr` | Kumanda ilk açılış, adım 1: "Tahtadaki kodu okut" | 1 |
| `eslestirme-onay` | Kumanda eşleştirme adım 2: "Tahtada Onayla'ya dokun" | 1 |
| `hosgeldin` | Eşleştirme tamamlandı ekranı | 1 |
| `tahta-kapali` | Kumanda: `shell_offline` / tahta çevrimdışı | 1 |
| `internet-yok` | Kumanda: telefonun interneti yok | 1 |
| `sure-doldu` | Kumanda Canlı: sayaç bitti durumu (küçük) | 1 |
| `bos-canta` | Kumanda Çanta boş durumu | 2 |
| `sinif-listesi-bos` | Seçici: liste yok | 3 |
| `teneffus` | Tahta teneffüs modu, kumanda teneffüs durumu | 3 |

## Animasyonlar (`@tahtapilot/assets/animations.css`)

| Sınıf | Nerede | Faz |
|---|---|---|
| `tp-press` | Tüm dokunulabilir düğmeler | 1 |
| `tp-fade-in` / `tp-fade-out` | Küçük görünür/gizlenir öğeler | 1 |
| `tp-scene-enter` / `tp-scene-exit` | Her sahne değişimi (tahta + önizleme) | 1 |
| `tp-attention-mark` / `tp-attention-message` | Dikkat sahnesi | 1 |
| `tp-ring` (+ `__track`, `__value`, `--progress`) | Sayaç halkası | 1 |
| `tp-timer-done` | Sayaç sıfıra ulaştığında rakamlar (bir kez) | 1 |
| `tp-handle-hint` | Kabuk açılışında tutamaç (bir kez) | 1 |
| `tp-arc-item` (+ `--i`) | Yay menüsü öğeleri | 1 |
| `tp-badge-connect` | Telefon bağlandığında rozet noktası | 1 |
| `tp-check-draw` | Kumanda: komut tahtaya ulaştı | 1 |
| `tp-spin` | Kumanda: bağlanıyor | 1 |
| `tp-page-turn` (+ `data-dir`) | PDF/görsel sayfa değişimi | 2 |
| `tp-confetti` | Takım kazandı, seçici sonucu | 3 |
| `tp-score-bump` / `tp-score-delta` | Puan değişimi | 3 |
| `tp-picker-window` / `tp-picker-reel` / `tp-picker-reveal` | Öğrenci seçici | 3 |
| `tp-laser` | Lazer noktası | 3 |
| `tp-blank-in` | Ekranı karart | 3 |
| `tp-marker-draw` (+ `--tp-delay`) | Kalemle çizilen alt çizgi, tik, daire, ok (DESIGN.md §6) | 1 |
| `tp-highlight-in` | Fosforlu kalem vurgusu | 1 |
| `tp-tear-off` | Gönderilen sayfa defterden kopar | 2 |
| `tp-magnet-in` / `tp-magnet-snap` | Kâğıt tahtaya kayar, mıknatıs oturur | 1 |
| `tp-stamp-in` | Onay damgası | 1 |
| `tp-sticker` | Yıldız çıkartması | 1 |
| `tp-rewrite` | Sayaç rakamı yeniden yazılır | 1 |
| `tp-bell` | Süre bitince zil (üç sallanma) | 1 |
| `tp-ruler-scan` | Eşleştirme A: kodu bekleme (yalnız bekleme ekranı) | 1 |
| `tp-circle-wait` | Eşleştirme C: onay bekleme (yalnız bekleme ekranı) | 1 |

## Marka

| Dosya | Kullanım |
|---|---|
| `brand/app-icon.svg` | Kaynak uygulama ikonu (okuldan bağımsız) |
| `brand/app-icon-maskable.svg` | Android maskable kaynak |
| `brand/png/app-icon-{16…1024}.png` | Masaüstü, `.deb`, Tauri ikon üretimi |
| `brand/pwa/icon-192.png`, `icon-512.png`, `icon-maskable-512.png` | Kumanda PWA manifest |
| `brand/developer-mark.gif` | Geliştirici imzası: kullanıcının kendi hareketli GIF'i (">_Taylan Soylu", 640 × 360, 30 kare, 3 sn, sonsuz döngü), **olduğu gibi**, kırpılmadan ve değiştirilmeden kullanılır (kullanıcı kararı, 2026-10-29). Yalnız Adım 1.15 `Credit` bileşeninde. |

Okul logosu buraya değil, tema paketine aittir: `packages/theme/themes/sahin-sevin-logo.webp` (401 × 367, kullanıcının verdiği okul logosu; dış beyaz zemin yumuşak kenarla saydamlaştırıldı, iç beyaz daire korunur, 2026-10-29; AGENTS.md §6.4).
