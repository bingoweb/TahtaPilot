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
| Kenar tutamacı | Sağ kenar, ekranın **alt yarısında**, 48 px genişlik, 160 px yükseklik. 75" tahtada çocuk boyuna erişilebilir. |
| Yay menüsü | Tutamaçtan açılır, en çok 6 araç, 5 sn dokunulmazsa kapanır. |
| Kontrol rozeti | Sol alt köşe, "<cihaz adı> bağlı". Dokununca onay ister, sonra `lease.end`. |
| `idle` sahnesi | Yalnız tahta boşta ve kullanıcı açtıysa: saat, tema logosu. QR **yalnız** tahtanın henüz sahibi yoksa veya "yeni cihaz ekle" seçildiyse görünür (60 sn'de yenilenir). |
| Dokunma hedefi | En az 64 × 64 px. |
| Yazı | Okunacak metin en az 32 px; sayaç rakamları ekran yüksekliğinin en az %25'i. |
| Kontrast | WCAG AA, 4 m mesafeden okunabilirlik. |
| Hareket | Geçişler ≤ 200 ms. Yanıp sönen öğe yok. |

## 3. Telefon (Kumanda)

| Sekme | İçerik | Faz |
|---|---|---|
| **Canlı** | Tahtanın önizlemesi + etkin sahneye özel kontroller | 1 |
| **Araçlar** | Dikkat, Sayaç (+ Faz 3 araçları) | 1 |
| **Çanta** | Ders çantası, gönderim | 2 |

- Günlük açılış: ana ekrandaki TahtaPilot simgesi → doğrudan **Canlı** sekmesi, bağlı. QR yalnız ilk kurulumda.
- Tek elle kullanım: birincil kontroller ekranın alt %40'ında.
- Her eylem 200 ms içinde görsel geri bildirim verir (basılı durumu); sonuç `ack` ile gelir.
- Hata mesajları ne olduğunu ve ne yapılacağını söyler: "Tahta şu an kapalı görünüyor. Tahtayı açıp tekrar dene."
- Bağlantı göstergesi: yeşil = tahta bağlı, sarı = tahta bekleniyor (sunucuya bağlı ama tahta çevrimdışı), gri = internet yok.

## 4. Metinler

Tüm kullanıcı metinleri `packages/theme/src/strings.ts`'te. Ton: kısa, sıcak, resmi değil ama saygılı. "Bana bakın" gibi sınıf dili kullanılır.

## 5. Tema paketi

Okul adı, logo, renkler, varsayılan dikkat metni, zil takvimi (Faz 3). Örnek: `packages/theme/themes/sahin-sevin.json`. Kod tema içeriğini **asla** sabit yazmaz.
