# Tahta ekranı

Sınıf tahtasının ekranını bilgisayarda bir pencerede gösterir; fare, klavye ve pano tahtada çalışır. İstenince tahtanın sesini çalar, görüntüyü video gibi akıcı gösterir ve ekranı sesiyle birlikte video dosyasına kaydeder. Aynı penceredeki yönetim ekranı tahtanın durumunu gösterir; dosyaları, programları, güncellemeleri ve tahtanın kendisini yönetir. Görüntü tahtadaki `x11vnc`'den SSH'nin içinden gelir (ADR 0023). Program port açmaz, adres ya da anahtar bilmez: `~/.ssh/config` içindeki `Host tahta` kaydını kullanır.

## Kurulum

```powershell
pnpm --filter @tahtapilot/yonetim build
cargo install --locked --path computer/tahta-ekran
```

Ardından `tahta-ekran` komutu ya da masaüstüne konan kısayolu pencereyi açar.

### Başka bir bilgisayara kurmak

Kurulum dosyası şu sırayla yapılır (ADR 0059):

```powershell
pnpm --filter @tahtapilot/yonetim build
cargo build --release --locked --manifest-path computer/tahta-ekran/Cargo.toml
cargo build --release --locked --manifest-path server/Cargo.toml -p tp-lab -p tp-tunel
cargo build --release --locked --manifest-path computer/kurulum/Cargo.toml
```

Dosya `TahtaEkrani-Kur.exe` adıyla [indirme sayfasına](https://github.com/bingoweb/tahtapilot-releases/releases/tag/tahta-ekrani) konur (`gh release upload tahta-ekrani TahtaEkrani-Kur.exe --clobber`). Öteki bilgisayarda açılır; yönetici izni istemez. Program ilk açılışta bir kod gösterir. Kod sahibin bilgisayarında `tp-lab computer add <kod>` ile onaylanır, sonra öteki bilgisayarda "Tamam"a basılır. Tahtalar açık oldukça o bilgisayarı tanır. `tp-lab computer list` bilgisayarları gösterir, `tp-lab computer remove <kod>` birinin erişimini kaldırır.

Programı o bilgisayardan silmek için önce erişimi kaldırılır. Sonra orada `%LOCALAPPDATA%\Programs\TahtaPilot` ve `%USERPROFILE%\.tahtapilot` klasörleri, `%USERPROFILE%\.ssh` içindeki `tahta_ed25519`, `tahta_ed25519.pub` ve `known_hosts_tahtalar` dosyaları ile iki kısayol silinir.

## Kullanım

- Görüntünün üstündeki çubukta bağlantının durumu ile "Ekranı kaydet", "Sesi aç", "Akıcı görüntü" ve "Tam ekran" düğmeleri durur. Tam ekranda yalnız tahta görünür; F11 ile açılır ve kapanır. Pencereyi kapatmak bağlantıyı bitirir.
- Bağlantı koparsa program kendiliğinden yeniden bağlanır; beklemeden denemek için "Şimdi dene" düğmesi ya da Enter kullanılır.
- Bilgisayarda kopyalanan metin, tahtada Ctrl+V'ye basınca gider. ı, ş, ğ gibi harfleri içeren metin harf harf yazılır.
- Tahtada kopyalanan metin bilgisayarın panosuna gelir.
- Canlı ekrana bırakılan dosya ve klasörler tahtanın masaüstüne gider. Orada aynı adda dosya varsa yenisi "ödev (2).pdf" gibi adlandırılır; hiçbir dosyanın üstüne yazılmaz.
- Tahtanın dosya yöneticisinde bir dosya kopyalanınca pencerede "Bilgisayara indir" düğmesi bir dakika görünür. Dosya İndirilenler klasörüne gelir.
- İptal edilen ya da bağlantısı kopan aktarım iki tarafta da yarım dosya bırakmaz. Gönderilen bir klasörün içindeki klasör bağlantıları atlanır ve bu pencerede söylenir.
- Bağlantının neden koptuğu `%LOCALAPPDATA%\TahtaPilot\tahta-ekran.log` dosyasına yazılır.
- Windows tuşu, Alt+Tab ve Alt+F4 bilgisayarda kalır.

## Birden çok tahta

- Sol altta yönetilen tahtanın adı yazar. Yanındaki düğme "Tahtalar" penceresini açar: başka bir tahtaya geçilir, ad değiştirilir, yeni tahta eklenir. Tahtalar Ctrl+K aramasında da adlarıyla bulunur.
- Bir tahtaya TahtaPilot kurulunca tahta "Yeni tahtalar" altında görünür. Ad yazıp "Ekle"ye basmak yeter; uzaktan yönetim için gereken programlar tahtaya kendiliğinden kurulur. Tahtaların adı başta aynı olduğu için tahtaları tek tek kurup eklemek karışıklığı önler.
- Her pencere tek bir tahta içindir. Program açılırken listedeki ilk tahtayı açar; `tahta-ekran --board <kimlik>` başka bir tahtayı ayrı pencerede açar.
- Liste `%USERPROFILE%\.tahtapilot\tahtalar.json` dosyasındadır (ADR 0023, madde 15).

## Ses ve akıcı görüntü

- **"Sesi aç"** tahtada çalan sesi bilgisayarda da çalar. Tahtanın kendi sesi değişmez. Yalnız tahtanın çaldığı ses gelir, mikrofonu hiçbir zaman dinlenmez. Ses, ağın dalgalanmasına karşı yaklaşık 0,3 saniye biriktirilerek çalınır.
- **"Akıcı görüntü"** ekranı saniyede 30 kareyle, 1920x1080 video olarak gösterir; tahtada video ya da animasyon izlenirken kullanılır. Fare ve klavye çalışmaya devam eder. Duran bir sayfadaki ince yazılar için **"Net görüntü"** daha uygundur; aynı düğme geri döndürür.
- İkisi birlikte açılabilir. Bağlantı yavaşsa görüntü kendiliğinden daha düşük kaliteye iner. Kesilen ses ya da görüntü beş saniyede bir yeniden denenir.
- Düğme kapatılınca ya da pencere kapanınca tahtadaki yayın da biter. Tahtaya bunun için bir şey kurulmaz; `parec` ve `ffmpeg` Pardus ile gelir.

## Ekran kaydı

- **"Ekranı kaydet"** tahtanın ekranını ve tahtada çalan sesi bilgisayara video olarak kaydeder. Düğme kayıt boyunca süreyi gösterir; "Kaydı bitir" ile kayıt durur.
- Video, Videolar klasörünün içindeki "Tahta kayıtları" klasörüne "Tahta kaydı 2026-12-19 11.51.mp4" gibi bir adla gelir. Var olan bir dosyanın üstüne yazılmaz. "Klasörü aç" dosyayı gösterir.
- Görüntü 1920x1080 ve saniyede 30 karedir; hareketli bir saatlik kayıt yaklaşık 600 MB yer tutar. Kayıt sürerken pencere de aynı akıcı görüntüyü gösterir, bu yüzden "Akıcı görüntü" düğmesi görünmez.
- Yalnız tahtanın çaldığı ses kaydedilir, mikrofonu hiçbir zaman kaydedilmez. "Sesi aç" ayrı çalışır: kapalıyken de ses videoda vardır. Ses hiç alınamadıysa ya da bir bölümü eksikse bu, kayıt bitince pencerede yazar.
- Bağlantı koparsa kayda ara verilir, bağlantı gelince aynı videoda sürer; aradaki bölüm videoda yoktur. Bağlantı yavaşsa kayıt kısa bir arayla daha düşük kalitede sürer.
- Kayıt sürerken pencere ilk kapatışta uyarır; ikinci kapatışta kayıt bitirilir ve video hazırlanır. Bilgisayar ya da program beklenmedik biçimde kapanırsa o ana kadarki kayıt, program yeniden açılınca kurtarılır.
- Kayıt sürerken bilgisayar kendiliğinden uykuya geçmez. Tahtaya hiçbir dosya yazılmaz.

## Yönetim ekranı

Pencerenin solunda dokuz bölüm durur; açık bölümün sayfaları altında ağaç gibi açılır (ADR 0025, 0037, 0039). Alt+1 ile Alt+9 arasındaki tuşlar bölümlere geçirir. Bilgiler üç saniyede bir yenilenir; bağlantı koparsa pencere bunu yazar ve program kendiliğinden yeniden bağlanır. Pencerenin altındaki satırda işlemci, bellek, sıcaklık ve ağ hızı her sayfada görünür.

- **Arama:** üstteki arama kutusuna tıklayınca ya da Ctrl+K ile açılır. Sayfalar, ayarlar, işler ve tahtadaki programlar adıyla bulunur. "eba.gov.tr" gibi bir adres tahtada açılır, başka bir yazı tahtada mesaj olarak gösterilebilir, `>` ile başlayan yazı terminale yazılır ve Enter'a siz basınca çalışır.
- **Genel bakış:** tahtanın ekranı küçük bir canlı görüntü olarak (bağlantı kopunca grileşir ve "Son görüntü" yazar); dosya gönderme, mesaj gösterme, web sayfası açma, görüntü alma ve kilitleme düğmeleri; işlemci, bellek, disk, sıcaklık, ağ hızı, ses, parlaklık, gece ışığı, sıradaki görevler ve açık pencereler. Bir sorun varsa en üstte yazar. "Kapat" programdan kapanmasını ister; yanıt vermeyen program için "Zorla kapat" vardır ve onay ister.
- **Tahtada göster:** yazılan mesaj tahtanın sağ üst köşesinde Pardus bildirimi olarak çıkar, istenirse kapatılana kadar kalır. Web sayfası tahtanın varsayılan tarayıcısında açılır. Ekran kilitliyken ikisi de yapılmaz.
- **Görüntü al:** tahtanın o andaki ekranını bilgisayarın Resimler klasöründeki "Tahta görüntüleri" klasörüne kaydeder.
- **Canlı ekran:** tahtanın ekranı, fare ve klavyeyle. F12 bu sayfa ile son kullanılan sayfa arasında geçer.
- **Dosyalar:** tahtadaki klasörler, USB bellekler ve çöp kutusu. Çift tıklamak klasörü açar, dosyayı tahtanın ekranında açar. Bilgisayardan bırakılan dosyalar açık olan klasöre gider. Silinen dosya tahtanın çöp kutusuna taşınır; kalıcı silme yalnız orada ve onayla yapılır. Sistem klasörlerindeki her değişiklik ayrıca sorulur.
- **Kur ve kaldır:** tahtadaki bütün programlar, Türkçe adlarıyla. "Kaldır" önce birlikte nelerin gideceğini gösterir; masaüstünü, ağı ya da TahtaPilot'u götürecek bir kaldırma yapılmaz. "Yeni program kur" Pardus Yazılım Merkezi'nin bu tahtaya kurulabilen programlarını gösterir; en çok kullanılanlar üsttedir. Kurulum, pencere kapatılsa ya da bağlantı kopsa da tahtada sürer.
- **Güncellemeler:** bekleyen Pardus güncellemeleri ve TahtaPilot'un sürümü. TahtaPilot kendiliğinden güncellenir.
- **Otomatik görevler:** gece temizliği ve sabah hazırlığı (ADR 0024).
- **Ses ve ekran:** hoparlörler, mikrofonlar, parlaklık, karşıtlık, gece ışığı, yazı boyutu, çözünürlük ve öğelerin boyutu (ADR 0027). Yeni görüntü 20 saniye içinde onaylanmazsa tahta öncekine kendiliğinden döner.
- **Kilit ve güç:** ekranı kilitleme ve kilidi açma, yeniden başlatma, kapatma, açılışta otomatik giriş (ADR 0028), hesap değiştirme, akşam kapanması ve işlemcinin çalışma biçimi. Yeniden başlatma ve kapatma onay ister; kapanan tahta buradan açılamaz.
- **Bağlantılar:** kartlar, kayıtlı bağlantılar, kablosuz ağlar, sabit adres ve DNS (ADR 0030). Bağlantıyı kesebilecek değişiklik 90 saniye içinde onaylanmazsa ya da tahta yeni ayarla sunucusuna ulaşamazsa önceki ayara kendiliğinden dönülür. "Bağlantı denetimi" yerel ağı, site adlarını, interneti, TahtaPilot sunucusunu ve indirme hızını sırayla dener.
- **Tarayıcılar:** Chrome ve Firefox'ta açılmayacak siteler, açılış sayfası, hazır yer imleri, kapanınca temizlik, gizli pencere ve güvenli arama (ADR 0034). Bütün hesaplarda geçerlidir.
- **Senaryolar:** birkaç işi tek düğmeyle sırayla yaptıran listeler; tahtada durur ve orada çalışır (ADR 0035).
- **Olaylar:** tahtanın günlüğünden seçilmiş bir zaman çizgisi: açılıp kapanma, oturumlar, USB aygıtları, kesintiler, hatalar, kurulumlar ve bu ekrandan yapılanlar (ADR 0036).
- **Yazıcı ve Bluetooth:** yazıcıların durumu, varsayılan yazıcı, adresle yazıcı ekleme, bekleyen yazdırmalar; kablosuz hoparlör, kulaklık, fare ve klavye eşleştirme.
- **Kullanıcılar:** hesap açma, parola, görünen ad, yönetici yetkisi, kapatma ve silme (ADR 0031). Son yönetici hesabı korunur.
- **Açılış programları:** her hesapta oturum açılınca başlayanlar.
- **Sistem ve saat:** tahtanın donanımı, adı, saati, saat dilimi, dili ve klavye düzeni. İnternetten ayarlanan doğru saat elle değiştirilmez.
- **Depolama:** disklerin doluluğu ve sağlığı, yer kaplayan klasörler, USB belleği çıkarma ve biçimlendirme. Tahtanın kendi diski biçimlendirilemez.
- **Terminal, İşlemler, Hizmetler, Günlükler** (ADR 0029): tahtanın `root` komut satırı, çalışanlar ve yükleri, hizmetleri başlatma ve durdurma, sistem kayıtlarını canlı izleme. Tahtayla bağlantıyı taşıyanlar sayfalardan durdurulamaz; terminalde böyle bir koruma yoktur.

Dosya listesinde bilinen tuşlar çalışır: Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+A, F2, F5, Delete, Enter, Backspace. Aramada büyük küçük harf ve Türkçe harf ayrımı yoktur: "muzik" yazınca "Müzik" bulunur.

Sayfalar `ui/` klasöründedir ve derlenince programın içine girer. Tahtada `tahtapilot-yonetim` programı cevap verir; pencere açıkken `ssh tahta` içinde çalışır, port açmaz ve bağlantı bitince biter. Tahtadaki TahtaPilot bu programdan eskiyse ekran bunu söyler, canlı ekran yine çalışır.

## Deneme

`TP_EKRAN_COMMAND`, ssh komutunun yerine geçer: giriş ve çıkışından RFB konuşan herhangi bir program olabilir. `TP_EKRAN_SHELL` dosya taşıyan ve yönetim ekranını besleyen ssh komutunun yerine geçer; kabuk komutunu son bağımsız değişken olarak alır (örneğin `docker exec -i tp-rig sh -c`). `TP_EKRAN_QUIET` pencereyi klavyeyi almadan açar.

Sayfalara tahta olmadan bakmak için `pnpm --filter @tahtapilot/yonetim dev` örnek verilerle çalışır.

Yazı tipleri Hanken Grotesk (`assets/Hanken-Grotesk-OFL.txt`) ve IBM Plex Mono’dur; göstergelerdeki rakamlar DSEG7 Classic ile yazılır. Üçü de SIL Open Font License ile dağıtılır.
