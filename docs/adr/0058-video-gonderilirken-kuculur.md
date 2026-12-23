# ADR 0058: Büyük video, telefonda küçülürken gider ve oynar

- Durum: kabul edildi (2026-12-24)
- İlgili: ADR 0019, ADR 0020 §4, ADR 0057, `docs/PROTOCOL.md` §10, §12, §13

## Bağlam

Kullanıcı, içerik gönderme yolunun araştırılıp geliştirilmesini istedi. ADR 0057 videoyu gelirken başlatıyor, ama iki sınır kalmıştı: telefonun yeni çektiği 4K video saniyede 20–50 Mbit tuttuğu için mobil veriden yetişmiyor, 90 MB'tan büyük video da hiç gitmiyordu. Oysa tahtada izlemek için 1080p ve saniyede 4,5 Mbit yeter.

ADR 0057 telefonda küçültmeyi, dizini sonda yazılan MP4 erken oynatılamadığı için elemişti. Baştan yazılabilen bir kap bu engeli kaldırıyor.

Ölçümler (2026-12-24, gerçek Pardus tahta): VLC ve mpv (Celluloid), başlığında süresi (`Duration`) ve kare süresi (`DefaultDuration`) yazan bir Matroska dosyasını gelirken doğru süreyle oynatıyor; `DefaultDuration` yoksa VLC takılıyor. Dosyanın boyu olduğundan küçük söylenirse oynatıcı orada duruyor, büyük söylenmesi sorun çıkarmıyor. Henüz gelmemiş yere sarılınca iki oynatıcı da o bölüm gelene kadar bekleyip devam ediyor. 60 saniyelik 182 MB'lık 4K video 36 MB'a indi; bu iş geliştirme bilgisayarında 48 saniye sürdü.

## Karar

1. **Telefon videoyu gönderirken küçültür.** 16 MB'tan büyük video, tarayıcının kendi donanım kodlayıcısıyla (WebCodecs) en çok 1080p, saniyede 4,5 Mbit H.264 olur. Son gönderimde ağ yavaş çıktıysa daha küçük yapılır. Küçültme en az onda üç kazandırmayacaksa ya da telefon beceremiyorsa video bugünkü yoldan gider.
2. **Kap, baştan yazılan Matroska'dır.** Süre ve kare süresi başlığa önceden yazılır, dosyanın sonuna dönülmez. İki saniyede bir anahtar kare vardır; ileri geri sarmak kolay olur.
3. **Boyu baştan bilinmeyen dosyanın adı "film"dir.** Telefon WebSocket'ten `film` ister, 512 KiB'lık parçaları filmin hangi ânına kadar geldiğiyle birlikte yollar. Boyu ve SHA-256'yı sunucu sayar, bitince `system.filmed` ile tahtaya söyler.
4. **Sunucu filmi saklamaz, geçirir.** Tahtanın aldığı parça sunucudan silinir. Bir tahtanın filmlerinden sunucuda en çok 300 MiB bekler; tahta geride kalırsa telefon yalnız yer açılıp açılmadığını sorar, parçayı boşuna yeniden göndermez. Tahtanın almadığı bitmiş film 15 dakika sonra silinir. Telefon işi bırakırsa bunu söyler, tahta da beklemeyi hemen keser. Bir film en çok 1 GiB'tır; 90 MB sınırı yalnız film olamayan dosyalarda kalır.
5. **Tahta filmi yetişecekse başlatır.** ADR 0057'deki kural geçerlidir; ölçü bayt değil, gelen film süresidir. Oynatıcıya boy olarak tahminin iki katı söylenir.
6. **Zaten küçük ama uzun video olduğu gibi geçer.** 90 MB'tan büyük, bit hızı düşük bir ders videosu yeniden kodlanmadan aynı yolla gider. Kodlayıcısı olmayan ya da takılan telefonda 90 MB'tan büyük her video için aynı yol denenir. Dik çekilmiş video bunun dışındadır: tahtadaki mpv ve VLC, Matroska'daki döndürme bilgisini uygulamıyor (denendi, 2026-12-24), video yan yatardı; böyle video ancak telefonda döndürülerek, yani yeniden kodlanarak gider.
7. **Eski tahta bozulmaz.** Tahta filmi tanıdığını sorgusunda `film=1` ile söyler. Söylemeyen tahtada telefon videoyu eski yoldan gönderir. Sunucu yeni başladıysa ve tahta henüz sormadıysa telefon biraz sonra yeniden dener.
8. **iPhone ayrıca gözetilir.** Yeni iPhone'lar videoya yalnız Apple'ın bildiği uzamsal sesi ilk sıraya koyuyor; telefon tanınan sesi seçer. Safari'nin H.264 kodlayıcısı bazı sürümlerde sessizce duruyor; 30 saniye ilerlemeyen iş bırakılır ve video olduğu gibi gider. Ekran kilitlenince iPhone sayfayı durdurur; film kilit açılınca baştan yapılır. Telefon sayfası değiştiğinde her sürümden önce CI, iOS 26 ve iOS 27 benzetimindeki Safari'de iPhone'unkine benzer bir videoyu küçültüp sonucu okur; sonuç yanlışsa sürüm çıkmaz (`apps/kumanda/iphone`).

## Seçilmeyenler

- **WebRTC ya da WebTransport ile canlı aktarım:** ikisi de UDP ister; tahtanın bağlandığı ağda buna güvenilemez (D4, D8).
- **Standart sürdürülebilir yükleme (IETF taslağı):** parçaları yan yana göndermeye izin vermiyor; mobil veride bizim parçalarımız daha hızlı.
- **Videoyu sunucuda küçültmek:** önce büyük dosyanın telefondan çıkması gerekir, bekleme aynı kalır; öğrenci görüntüsü sunucuda işlenmiş olur.
- **HEVC ya da AV1:** daha küçük olur, ama her telefon kodlayamıyor, her tahta akıcı çözemiyor.

## Sonuçlar

- Yeni telefon paketi: `mediabunny` 1.66.8 (MPL-2.0, bağımlılığı yalnız tip paketleri). Yalnız büyük bir video seçilince yüklenir; telefon sayfasının ilk açılışı büyümez.
- Filmin son baytı gelene kadar SHA-256'sı yoktur; ADR 0057'deki gibi erken oynayan bölüm TLS'e güvenir. Bütünü denetlenmeden kasaya girmez.
- Sunucu film gelirken yeniden başlarsa film baştan gönderilir.
- Aynı video ikinci kez gönderilirse yeniden küçültülür; dosyanın aynısı olduğunu anlayan denetim filmde çalışmaz. Son gönderilenlerden açmak yine beklemesizdir.
- Telefonun hızı telefona göre değişir. Gönderirken ekranı kapalı geçen süre bu hıza sayılmaz. Film hızının beşte ikisinden yavaş küçülten telefon, video 90 MB'ı aşmıyorsa işi bırakıp dosyayı olduğu gibi gönderir.
