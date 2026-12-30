# Varlık Kataloğu

Her varlığın **nerede** kullanılacağı burada sabittir. Bir ekranı yaparken önce bu tabloya bak.
Görmek için: `packages/assets/gallery.html`. Kurallar: `docs/VISUAL.md`.

## İkonlar (`<Icon name="…" />`)

Çizgi 2 px (telefonda CSS ile 2,4 px gösterilir), renk yalnız `currentColor`.

| Ad | Anlam | Kullanım yeri |
|---|---|---|
| `tahta` | Tahta | Alt dokta "Tahta" sekmesi, boş ekran görüntüsü |
| `pencere` | Tahtadaki pencereler | Alt dokta "Pencereler" sekmesi, program açma düğmeleri |
| `ayarlar` | Sistem | Alt dokta "Sistem" sekmesi |
| `gecmis` | Gönderdiklerin | Alt dokta "Geçmiş" sekmesi |
| `gonder` | Dosya gönder | Gönder sayfasındaki sarı kare |
| `kamera` | Fotoğraf çek | Gönder sayfasındaki pembe kare |
| `baglanti` | Web adresi | Gönder sayfasındaki buz mavisi kare, adres sayfası |
| `kopya` | Kopyaladığını gönder | Gönder sayfasındaki yeşil kare |
| `kullanici` | Kullanıcı hesabı | Yönetim ekranı menüsü |
| `bilgi` | Tahta bilgisi | Yönetim ekranı menüsü |
| `mesaj` | Tahtada mesaj göster | Yönetim ekranı, genel bakış ve komut satırı |
| `dunya` | Tahtada web sayfası aç | Yönetim ekranı, genel bakış ve komut satırı |
| `yazici` | Yazıcı | Yönetim ekranı menüsü |
| `pdf` / `gorsel` / `video` / `ses` | İçerik türü | Geçmiş listesi, son gönderilenler |
| `sonraki` / `onceki` | Sayfa | Kumanda (içerik açıkken) |
| `ilk` / `son` | İlk / son sayfa | Kumanda |
| `yakinlastir` / `uzaklastir` | Yakınlaştır / uzaklaştır | Kumanda |
| `sigdir` / `tam-ekran` | Sığdır / tam ekran | Kumanda |
| `geri-sar` / `ileri-sar` | 10 sn geri / ileri | Kumanda (medya) |
| `duraklat` / `devam` | Duraklat / oynat | Kumanda (medya) |
| `masaustu` | Masaüstünü göster | Pencereler |
| `kapat` | Kapat / iptal | Pencere kapatma, sayfa kapatma |
| `ses` / `sessiz` | Ses açık / kapalı | Sistem |
| `kilit` | Ekranı kilitle | Sistem |
| `guc` / `sifirla` | Kapat / yeniden başlat | Sistem |
| `dokun` | Tahtanın resmine dokunma | Tahta ekranı "Dokun" |
| `telefon` | Bağlı telefon | Sistem "Bağlantı" |
| `yukleniyor` | Bağlanıyor | Bağlantı göstergesi (yalnız `tp-spin` ile) |
| `onay` | Başarılı | Geri bildirim (`tp-check-draw`) |
| `uyari` | Hata | Hata satırları |
| `genel-bakis` | Genel bakış | Yönetim ekranı menüsü |
| `klasor` | Klasör | Yönetim ekranı, dosya listesi |
| `dosya` | Dosya | Yönetim ekranı, dosya listesi |
| `programlar` | Programlar | Yönetim ekranı menüsü |
| `guncelleme` | Güncelleme | Yönetim ekranı menüsü, yenile düğmesi |
| `gorev` | Otomatik görev | Yönetim ekranı menüsü |
| `terminal` | Terminal | Yönetim ekranı menüsü |
| `islemler` | Çalışan işlemler | Yönetim ekranı menüsü |
| `hizmet` | Hizmetler | Yönetim ekranı menüsü |
| `saglik` | Sağlık ve donanım | Yönetim ekranı menüsü |
| `kalkan` | Güvenlik duvarı | Yönetim ekranı menüsü |
| `gunluk` | Günlükler | Yönetim ekranı menüsü |
| `acilis` | Açılış programları | Yönetim ekranı menüsü |
| `arama` | Ara | Yönetim ekranı, arama alanları |
| `indir` | Bilgisayara indir | Yönetim ekranı, dosyalar |
| `cop` | Çöp kutusu | Yönetim ekranı, dosyalar |
| `usb` | USB bellek | Yönetim ekranı, dosyalar |
| `ev` | Kişinin klasörü | Yönetim ekranı, dosyalar |
| `yukari` | Üst klasör | Yönetim ekranı, dosyalar |
| `disk` | Tahtanın diski | Yönetim ekranı, dosyalar |
| `duzenle` | Yeniden adlandır | Yönetim ekranı, dosyalar |
| `geri-koy` | Geri koy | Yönetim ekranı, çöp kutusu |

İllüstrasyon dosyası yoktur (ADR 0022): boş ve hata durumları kare içinde bir ikondur (`apps/kumanda/src/StateMark.tsx`).

## Animasyonlar (`@tahtapilot/assets/animations.css`)

Ortak CSS sınıfları kısa ve tektir; ekran değişimi, Gönder sayfası, gönderim onayı ve ekran görüntüsünün belirmesi telefondaki kısa işlevlerdir (`apps/kumanda/src/motion.ts`, Web Animations API, ADR 0022).

| Sınıf | Ne zaman |
|---|---|
| `tp-press` | Her dokunulan düğme: mıknatıs gibi çekilip geri yaylanır |
| `tp-spin` | Bağlanıyor (sonsuz döngüsü olan tek sınıf) |
| `tp-check-draw` | Onay ikonunun çizgileri kendini çizer |
| `tp-fade-in` | Zaman çizelgesi olmadan beliren küçük öğeler |

## Marka

| Dosya | Kullanım |
|---|---|
| `brand/app-icon.svg` | Kaynak uygulama ikonu (okuldan bağımsız) |
| `brand/app-icon-maskable.svg` | Android maskable kaynak |
| `brand/png/app-icon-{16…1024}.png` | Uygulama ikonunun hazır boyutları |
| `brand/pwa/icon-192.png`, `icon-512.png`, `icon-maskable-512.png` | Kumanda PWA manifest |
| `brand/developer-mark.gif` | Geliştirici imzası: kullanıcının kendi hareketli GIF'i (">_Taylan Soylu", 640 × 360, 30 kare, 3 sn, sonsuz döngü), **olduğu gibi**, kırpılmadan ve değiştirilmeden saklanır (kullanıcı kararı, 2026-10-29). 2026-11-01'den beri ekranda kullanılmaz: imza kodla yazılır (`Credit`). |

Okul logosu buraya değil, tema paketine aittir: `packages/theme/themes/sahin-sevin-logo.webp` (401 × 367, kullanıcının verdiği okul logosu; dış beyaz zemin yumuşak kenarla saydamlaştırıldı, iç beyaz daire korunur, 2026-10-29; AGENTS.md §6.4).
