# ADR 0039: Yönetim ekranı kurumsal bir yönetim panelidir

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: "gerçek, profesyonel ve çok kurumsal bir şirketin uygulaması gibi olmalı")
- Yerini aldığı: ADR 0038 ve ADR 0037'nin görünüşle ilgili maddeleri; ağaç gezinti, Alt+1…9 ve Ctrl+K kaldı

## Bağlam

Çizgilerle çizilmiş terminal de gotik terminal de beğenilmedi: ikisi de gerçek bir kurum programına benzemiyordu. TahtaPilot'un telefonda, laboratuvarda ve tahtada kullandığı resmî dil (ADR 0022) ise hazırdı ve onaylıydı.

## Karar

1. **Tek ürün, tek dil.** Yönetim ekranı ortak `tokens.css` renklerini kullanır: lacivert üst bant ve altında kırmızı çizgi, beyaz paneller, gri başlık şeritleri. `ui/src/office.css` yalnız geniş ekranın gerektirdiklerini ekler: biraz daha açık ince çizgiler, terminalin koyu renkleri.
2. **Yazı tipi IBM Plex Sans'tır.** IBM Plex Mono yalnız tahtanın kendi yazdıkları içindir: terminal, kayıtlar, düzenlenen metinler.
3. **Okulun logosu sol üstte, panelin beyazı üstünde, kutusuz durur.** Logo beyaz zemin için çizilmiştir; telefondaki dosyanın aynısıdır (`packages/theme/themes/sahin-sevin-logo.webp`). Üç boyutlusu yapılmadı: bu boyutta düz logo daha okunur ve daha resmîdir.
4. **Süs yoktur.** Göz, damlalar, gotik harfler, harflere dönüşen görüntü ve komut satırı gibi yazılan yol kalktı. Ölçümler düz çubuk ve çizgi grafiktir. Bağlantı kopunca son görüntü grileşir ve "Son görüntü" yazar.
5. `src/paint.rs` canlı ekranın üstündeki çubuğu, bağlantı panelini ve şeridi aynı renklerle çizer.

## Ek: daha şık (aynı gün)

İlk hâli kurumsal ama ağır bulundu ("genel olarak kurumsal ama çok daha şık olmalı"). Kimlik ve düzen aynı kaldı, işçilik değişti:

- Üstteki lacivert bant ve kırmızı çizgi kalktı; arama kutusu sayfanın üstünde beyaz bir alan olarak durur.
- Paneller çizgisiz ve gri başlık şeritsizdir; 16 px köşe ve lacivert tonlu yumuşak gölge taşır. Aralıklar genişledi.
- Yazı tipi Hanken Grotesk oldu (SIL OFL); sayfa adları büyük ve ince yazılır. IBM Plex Mono yerinde kaldı.
- Tek koyu yüzey tahtanın durumunu gösteren lacivert karttır.
- Kaydırma çubukları, anahtarlar, sekmeler, menüler ve pencereler aynı dile göre yeniden çizildi.
- `src/paint.rs` aynı yazı tipini ve köşeleri kullanır.

Madde 1'deki "lacivert üst bant, kırmızı çizgi, gri başlık şeritleri" ve madde 2'deki IBM Plex Sans bu ekran için geçerli değildir.

## Ek 2: gösterge paneli (aynı gün)

Şık hâli modern bulundu ama daha iddialı, "çok gelişmiş bir panel" havası istendi; dijital ekran gibi duran yerlerde gerçek dijital yazı olacaktı, abartısız.

- Tahtanın ölçtükleri bir gösterge camında okunur: rakamlar yedi parçalı yazıyla (DSEG7 Classic, SIL OFL), sönük parçalar arkada hafifçe görünür.
- Doluluklar yirmi lambalı çubuklarla, işlemcinin son üç dakikası lamba matrisiyle gösterilir.
- Ayarlanan düzeyler ve görev saatleri küçük camlarda durur; her sayfanın altındaki durum satırı da böyle bir camdır.
- Dijital yazı yalnız rakamlar içindir. Adlar, birimler ve cümleler Hanken Grotesk kalır; ekran okuyucu düz sayıyı okur.

## Ek 3: makine paneli (aynı gün)

Gösterge paneli beğenildi, ardından bütün arayüzün bir program gibi değil bir makine gibi görünmesi istendi: uçak kokpiti, miksaj masası, otomobil ön göğsü.

- Zemin koyu, fırçalanmış metal bir gövdedir; bölümler bu gövdeye oturan modül plakalarıdır.
- Dokunulan her şey kabarık, okunan her şey gömülüdür: basınca çöken tuşlar, oluklu sürgüler, yeşil yanan anahtarlar, lambalı etiketler.
- Açık sayfanın tuşunda sarı bir lamba yanar.
- Okulun logosu beyaz zeminini korur: iki vidayla tutturulmuş beyaz bir plakadadır.
- Canlı ekranın yerel çubuğu da aynı koyu gövdeye geçti.
- Yerleşim, sayfalar ve metinler değişmedi; görünüş tek dosyadadır (o gün `machine.css`, 2026-12-29'dan beri `panel.css`; renkler `office.css`).

## Ek 4: Gerçek panel: canlı sahne, ahşap ve deri, çerçevesiz pencere (aynı gün)

Makine görünüşü CSS ile çizilmişti. Önce parçalar Blender'da çekilip resim olarak giydirildi; resimler pencereyle birlikte esnediği için yapay durdu ve yazılar kutulara tam oturmadı. İstenen, her şeyi gerçek olan bir paneldi.

- Panel, program çalışırken hesaplanan bir sahnedir (WebGL 2, ek kütüphane yok). Sayfadaki her parçanın yeri ölçülür; parça o yerde, kendi yüksekliğinde ve kendi malzemesinden kurulur.
- Zemin gerçek siyah deri, kutuların gövdesi fırçalanmış metal taramasıdır (ambientCG, CC0); gerçek boyutlarında döşenir, esnemez. Tuşlar ve lambalar gerçek parçaların bu iş için üretilmiş görüntüleridir.
- Işık sol üstteki bir pencereden gelir; parçaların birbirine düşürdüğü gölge ve köşelerin kararması her karede hesaplanır. Yüzeyler mattır.
- Tuş basılınca kararır ve içeri iner, anahtarın başlığı kayar, sürgünün başlığı eli izler.
- Yazılar, rakamlar ve simgeler sayfada kalır; kutular onların yerinden ölçüldüğü için tam oturur.
- Gitar amfisi yazılımlarından alınan düzen: her kutu ayrı bir cihazdır, kendi gövde rengi ve kendi ışık rengi vardır. Renk kutunun işine göre seçilir: ölçüm ve bilgi gümüş gövdede mavi ışık, ses ve görüntü zeytin yeşilinde yeşil, ağ lacivertte buz mavisi, zamanlanan işler kremde turuncu, güvenlik ve güç bordoda kırmızı, kalanlar grafit. Gösterge rakamları, sürgünün yanan kısmı, anahtarın açık tarafı ve “açık” lambaları bu ışıkta yanar. Tuşlar, yazı ve siyah gösterge pencereleri her kutuda aynıdır; bütünlüğü bunlar sağlar. Uyarı lambaları yeşil, sarı ve kırmızı kalır. Açık gövdede yazı koyu, koyu gövdede açık basılır. Yazı tipi Hanken Grotesk'tir.
- Pencerenin Windows çerçevesi yoktur: küçült, büyüt ve kapat tuşları panelin sağ üstündedir; üst şerit ve okul plakası pencereyi taşır, kenarlar boyutlandırır.
- Bedel: dokular ve görüntüler programa yaklaşık 0,6 MB ekler; WebGL 2 olmayan bir bilgisayarda çizilmiş mat makine görünüşü kalır.

## Ek 5: kıvrımlar, kadranlar, okunurluk ve devir (aynı gün)

- Köşeler yuvarlandı, tuşlar hap ya da daire biçimini aldı; kutu adları ve tuş yazıları arkadan aydınlatılır.
- Bir sınıra göre ölçülen her şey (yük, doluluk, sıcaklık) yuvarlak kadranda okunur.
- Yazılar ClearType ile çizilir: sahne durunca resim olarak sayfanın zeminine geçer, bir şey kıpırdayınca canlı sahne geri gelir. Bedeli, harflerin hareket sırasında kısa süre gri yumuşatmayla çizilmesidir.
- Bu ekranın görünüşünü bundan sonra uygulayıcı ajan, Claude'un sıraya koyduğu kartlarla tasarlar (5.46–5.53); verilmiş kararlar ROADMAP'te "Panel cards — common rules" altında yazılıdır.

## Sonuçlar

- Iosevka ve Jacquard 24 çıktı.
- Yeni bir renk önce ortak token'larda aranır; `office.css`'e yalnız bu ekrana özgü olan girer.
