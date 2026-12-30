# ADR 0062 — Tahtanın resmine dokunma

- Tarih: 2026-12-30
- Durum: Kabul edildi; gerçek telefonda deneme bekliyor
- Karar veren: Sahibi (öneriler arasından "Kusurlar + tahtaya dokunma": "Telefondaki tahta resmine dokunarak bağlantı ve oynat düğmesi açılır.")
- Dayandığı: ADR 0008 (dokunuş fare olarak gelir), ADR 0020 (niyetler ve ekran karesi)

## Sorun

Telefon tahtanın ekranını gösteriyor, ama oradaki bir bağlantıyı ya da sayfanın içindeki oynat düğmesini açamıyordu. Öğretmen bunun için tahtanın başına dönüyordu.

## Ölçüm ("Benim tahtam", 3840 × 2160, Chrome, 2026-12-30)

- 960 piksellik resmin üzerinden verilen 20 yerin 20'si sayfaya ulaştı; XTEST tıklaması ile sayfadaki olay arasında ortanca 0,4 ms, en çok 0,7 ms geçti.
- Tarayıcı bu tıklamayı gerçek kullanıcı tıklaması sayıyor (`userActivation`); video sesli başlayabilir.
- Dik tutulan telefonda tahta resmi 362 piksel genişliktedir. Bir sayfadaki 40 piksellik düğme (tahtada 80 piksel) orada 7,5 piksel kalır, 2,5 kat büyütülünce yaklaşık 19 piksel olur.
- 960 piksellik kare 38–51 KB'dir ve 2,5 kat büyütmede yazılar okunur; 1280 piksellik kare yarısı kadar daha büyüktür. Kare boyu değişmedi.

## Karar

1. **Yeni niyet: `screen.tap {x, y}`.** Yer, ekranın sol üst köşesinden on binde birlerle söylenir (0–9999); telefon tahtanın çözünürlüğünü bilmez. Tahta fareyi oraya götürür ve sol düğmeyle bir kez tıklar.
2. **Tahtaya dokunan öncelik alır.** O anda bir fare düğmesi basılıysa (parmak da böyle gelir) tahta tıklamaz ve `invalid_state` döner. Yoksa tahtada çizen öğrencinin çizgisi kesilirdi.
3. **İki adım.** Ana ekrandaki küçük resme dokunmak tahtada bir şey yapmaz; resmi, dokunulan yer ortada olacak biçimde büyüterek açar. Tahtayı yalnız büyük resimdeki dokunuş tıklar. Tek parmak resmi kaydırır, iki parmak büyütür. Büyük resim açıldıktan sonraki yarım saniyede gelen dokunuş sayılmaz; küçük resme çift dokunan tahtaya tıklamış olmaz.
4. **Eski resme dokunulmaz.** Büyük resim açıkken telefon en geç beş saniyede bir, dokunuştan iki saniye sonra bir kez daha yeni kare ister; üç dakika dokunulmazsa durur. On beş saniyeden eski bir resme dokunulursa tıklamak yerine resim yenilenir. Bağlantı koparsa sunucu dokunuşu tahtaya yaklaşık üç saniye içinde iletir, geç kalanı atar.
5. **Yazı yazma, sağ tık, çift tık ve sürükleme yok.** Gereken en küçük şey eklendi. Art arda iki hızlı dokunuş iki tıklamadır; tahta bunları çift tık sayabilir.
6. **Eski sürümdeki tahta** niyeti tanımaz (`unknown_type`); telefon, özelliğin tahta güncellenince çalışacağını söyler.

## Sonuçlar

- Telefon artık sabit bir eylem listesiyle sınırlı değil: öğretmenin oturumunda ekranda görünen her düğmeye basabilir. Bunu tahtayı o an yöneten, kodla eşleşmiş telefon yapar; bir de tahtada zaten yönetici olan laboratuvar. Yönetici yetkisi isteyen pencereler parola sormayı sürdürür.
- Niyet yalnız iki sayı taşır; neye dokunulduğu, sayfa adı ya da yazı hiçbir yere gönderilmez ve günlüğe yazılmaz.
- Büyük resim açıkken dakikada en çok 12 kare (yaklaşık 0,6 MB), her dokunuşta iki kare daha gider.

## Değerlendirilen seçenekler

- **Küçük resimde doğrudan tıklama:** 7,5 piksellik hedefe parmakla dokunulamaz, yanlış yer açılırdı.
- **Telefonu dokunmatik yüzey (fare) gibi kullanmak:** öğretmen imleci gözle izlemek zorunda kalırdı.
- **Büyük resimde canlı görüntü:** saniyede bir kare tahtanın kare sınırını iki dakikada bitirir.
- **Tıklamadan önce ekranı resimle karşılaştırmak:** oynayan videonun üzerine hiç dokunulamazdı.
