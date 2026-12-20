# ADR 0037: Yönetim ekranı çizgilerle çizilmiş bir terminaldir

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: arayüzün radikal olarak yeniden tasarlanması); görünüşünün yerini ADR 0039 aldı, ağaç gezinti kaldı
- Değiştirdiği: ADR 0025 (yönetim ekranı) içindeki görünüş ve sekmeler; davranış ve sayfalar aynı kaldı

## Bağlam

Yönetim ekranı "bir tık hacker" istenmişti; koyu yeşil zemin, kart kutuları ve iki yazı tipiyle çizilmişti. Sayfa sayısı yirmi dörde çıkınca üstteki sekmeler dar pencerede sığmaz oldu, görünüş de sıradan bir koyu panele benziyordu.

## Karar

1. **Kart yok, çizgi var.** Her bölüm ince bir çizgiyle çevrilir, adı çizginin içinde durur. Köşeler düzdür, gölge yalnız açılan pencerededir.
2. **Zemin patlıcan moru, vurgu fosforlu yeşildir.** Seçili olan ters yazılır (yeşil zemin, koyu yazı). Kehribar bekleyeni, kırmızı tehlikeyi ve hatayı gösterir.
3. **Tek yazı tipi: Iosevka.** Bütün harfler aynı enlidir; her şey 8 piksellik bir ızgaraya oturur. Sayfa adları ve büyük sayılar noktalı Departure Mono ile yazılır. İki yazı tipi de SIL Open Font License ile dağıtılır; IBM Plex bu programdan çıktı.
4. **Sekmeler yerine ağaç.** Soldaki dokuz bölümden açık olanın sayfaları altında dallanır. Canlı ekranda ağaç 92 piksellik simge şeridine iner, çünkü pencerenin geri kalanı tahtanındır.
5. **İmza, harflerden oluşan görüntüdür.** "Genel bakış"taki canlı görüntü harflerden çözülerek gelir; bağlantı kopunca yeniden harflere döner ve "Son görüntü" yazar. Böylece eski görüntü canlı sanılmaz.
6. **Pencerenin kendi çizdikleri de aynıdır.** Canlı ekranın üstündeki araç çubuğu, durum paneli ve alttaki şerit (`src/paint.rs`) aynı renkleri, yazı tipini ve bloklu göstergeyi kullanır.

## Sonuçlar

- Iosevka gereken harflere indirilmiş olarak depoda durur (`ui/src/fonts`, `assets/iosevka-*.ttf`); yeni bir dil ya da simge gerekirse yeniden kesilir.
- Sabit enli yazı daha çok yer tutar; uzun düğme adları kısa yazılır, dar pencerede bazı düğmeler yalnız simgeyle görünür.
- Telefon, laboratuvar ve tahta eski resmî görünüşlerini korur (ADR 0022).
