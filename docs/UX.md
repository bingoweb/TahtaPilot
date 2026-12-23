# UX Kuralları

## 1. İlkeler

1. **Sınıf, öğretmenin aracını görmez.** Tahtada görünen her piksel derse aittir. Yönetim paneli tahtada tam ekran açılmaz.
2. **Telefon bir ayna.** Telefondaki önizleme, tahtadaki sahneyle aynı bileşenle çizilir (`packages/scenes`).
3. **Ders ritmi.** Oturum zil ile başlar, zil ile biter.
4. **Görünür kontrol.** Bir telefon bağlıysa tahtada her an rozet görünür.

## 2. Tahta (Sahne kabuğu)

| Öğe | Kural |
|---|---|
| Kök pencere | Şeffaf, her zaman üstte, boşta click-through. Yalnız görünür öğeler dokunma alır. |
| Kenar tutamacı | Sağ kenar, ekranın **alt yarısında**, ince sekme: 28 px genişlik, 120 px yükseklik, boşta %60 opak (kullanıcı isteği, 2026-11-12). 75" tahtada çocuk boyuna erişilebilir. Başka bir uygulama tam ekranken gizlenir; menüden 15 dakika gizlenebilir (ADR 0016). |
| Yay menüsü | Tutamaçtan açılır, en çok 7 araç, 5 sn dokunulmazsa kapanır. |
| Kontrol rozeti | Tutamaç menüsünün üstünde, "<cihaz adı> bağlı". Dokununca menü içinde onay satırı açılır; "Bağlantıyı kes" `lease.end` gönderir, "Vazgeç" işlemi iptal eder. |
| `idle` sahnesi | Yalnız tahta boşta ve kullanıcı açtıysa: saat, tema logosu. QR **yalnız** tahtanın henüz sahibi yoksa veya "yeni cihaz ekle" seçildiyse görünür (60 sn'de yenilenir). |
| Dokunma hedefi | En az 64 × 64 px. |
| Yazı | Okunacak metin en az 32 px; sayaç rakamları ekran yüksekliğinin en az %25'i. |
| Kontrast | WCAG AA, 4 m mesafeden okunabilirlik. |
| Hareket | Geçişler ≤ 200 ms. Yanıp sönen öğe yok. |

## 3. Telefon (Kumanda)

| Sekme | İçerik |
|---|---|
| **Tahta** | Tahtanın gerçek ekranı, öndeki programın kumandası (türüne göre tuşlar, seyrek kullanılanlar "Diğer" altında), ses |
| **Programlar** | Açık programlar (öne getir, kapat), masaüstünü göster, program aç |
| **Ayarlar** | Ekran kilidi, yeniden başlatma ve kapatma (onaylı, 30 sn içinde iptal edilebilir), denetimi bırakma |

**Gönder** düğmesi her sekmede aynı yerdedir: dosya, fotoğraf, web adresi, kopyalanan içerik ve son yedi günde gönderilenler. Dosya gönderilince, program açılınca ya da öne getirilince telefon **Tahta** sekmesine geçer. Tahta yönetilemiyorsa (internet yok, tahta kapalı, denetim başka telefonda) tuşların yerinde nedeni ve yapılacak iş yazar.

Model 2 tahtalarda (ADR 0020) Dikkat, Sayaç ve sahne yoktur; telefon tahtanın masaüstünü yönetir. Geri alınamayan eylemler (programı ya da pencereyi kapatmak, tahtayı kapatmak) önce telefonda sorulur.

- **Kurulum yok, giriş yok:** Kumanda telefonun normal tarayıcı sekmesinde eksiksiz çalışır; hesap, şifre, uygulama kurulumu istenmez. "Ana ekrana ekle" yalnız isteğe bağlı kolaylıktır (ROADMAP "Ürün hedefi").
- **Kesintisiz oturum (kullanıcı kararı, 2026-10-30):** Telefon uyusa, sekme arka plana geçse, tarayıcı kapanıp açılsa ya da telefon yeniden başlasa bile öğretmen hiçbir şey yapmadan bağlı kalır; ekran açılınca bağlantı bir anda yenilenir, son durum beklemeden görünür. Yalnız tarayıcı verisi silinirse ya da cihaz iptal edilirse QR gerekir.
- Günlük açılış: tahtadaki "Telefonla bağlan" QR'ını okutmak ya da kayıtlı sekmeyi açmak → doğrudan **Tahta** sekmesi, bağlı. Tanınmış telefon için onay yoktur; tahtada onay yalnız ilk eşleştirmede ve yeni telefonda istenir.
- Tek elle kullanım: birincil kontroller ekranın alt %40'ında.
- Her eylem 200 ms içinde görsel geri bildirim verir (basılı durumu); sonuç `ack` ile gelir.
- Hata mesajları ne olduğunu ve ne yapılacağını söyler: "Tahta şu an kapalı görünüyor. Tahtayı açıp tekrar dene."
- Bağlantı göstergesi tahtanın adının altındadır ve her zaman yazıyla söyler: dolu nokta = tahta bağlı, boş halka = tahta bekleniyor, denetim başka telefonda ya da internet yok.

## 4. Metinler

Tüm kullanıcı metinleri `packages/theme/src/strings.ts`'te. Ton: kısa, sıcak, resmi değil ama saygılı. "Bana bakın" gibi sınıf dili kullanılır.

## 5. Tema paketi

Okul adı, logo, renkler, varsayılan dikkat metni, zil takvimi (Faz 3). Örnek: `packages/theme/themes/sahin-sevin.json`. Kod tema içeriğini **asla** sabit yazmaz.

Tema derleme anında seçilir (`VITE_TP_THEME`, Adım 1.15). Okul logosu (`SchoolMark`) ve geliştirici imzası (`Credit`, "Geliştiren: Taylan Soylu") yalnız şu yerlerde görünür: tahtada QR kartı; telefonda başlık, eşleştirme ekranları ve Ayarlar sekmesinin altı. Tutamaçta, ders sahnelerinde ve içeriğin üstünde **görünmez** (§1.1). İmza, kullanıcının kendi hareketli GIF'idir ve olduğu gibi oynar; §2'deki "yanıp sönen öğe yok" kuralının tek istisnasıdır (kullanıcı kararı, 2026-10-29).
