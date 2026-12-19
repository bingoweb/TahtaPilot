# Tahta ekranı

Sınıf tahtasının ekranını bilgisayarda bir pencerede gösterir; fare, klavye ve pano tahtada çalışır. İstenince tahtanın sesini çalar, görüntüyü video gibi akıcı gösterir ve ekranı sesiyle birlikte video dosyasına kaydeder. Yanındaki yönetim paneli tahtanın durumunu gösterir; programları, güncellemeleri ve tahtanın kendisini yönetir. Görüntü tahtadaki `x11vnc`'den SSH'nin içinden gelir (ADR 0023). Program port açmaz, adres ya da anahtar bilmez: `~/.ssh/config` içindeki `Host tahta` kaydını kullanır.

## Kurulum

```powershell
cargo install --locked --path computer/tahta-ekran
```

Ardından `tahta-ekran` komutu ya da masaüstüne konan kısayolu pencereyi açar.

## Kullanım

- Görüntünün üstündeki çubukta bağlantının durumu ile "Ekranı kaydet", "Sesi aç", "Akıcı görüntü", "Tam ekran" ve "Yönetim paneli" düğmeleri durur. Tam ekranda çubuk görünmez: F11 tam ekranı, F12 yönetim panelini açar ve kapatır. Pencereyi kapatmak bağlantıyı bitirir.
- Bağlantı koparsa program kendiliğinden yeniden bağlanır; beklemeden denemek için "Şimdi dene" düğmesi ya da Enter kullanılır.
- Bilgisayarda kopyalanan metin, tahtada Ctrl+V'ye basınca gider. ı, ş, ğ gibi harfleri içeren metin harf harf yazılır.
- Tahtada kopyalanan metin bilgisayarın panosuna gelir.
- Pencereye bırakılan dosya ve klasörler tahtanın masaüstüne gider. Orada aynı adda dosya varsa yenisi "ödev (2).pdf" gibi adlandırılır; hiçbir dosyanın üstüne yazılmaz.
- Tahtanın dosya yöneticisinde bir dosya kopyalanınca pencerede "Bilgisayara indir" düğmesi bir dakika görünür. Dosya İndirilenler klasörüne gelir.
- İptal edilen ya da bağlantısı kopan aktarım iki tarafta da yarım dosya bırakmaz. Gönderilen bir klasörün içindeki klasör bağlantıları atlanır ve bu pencerede söylenir.
- Bağlantının neden koptuğu `%LOCALAPPDATA%\TahtaPilot\tahta-ekran.log` dosyasına yazılır.
- Windows tuşu, Alt+Tab ve Alt+F4 bilgisayarda kalır.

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

## Yönetim paneli

Panel görüntünün sağında açılır, görüntü yanına sığacak kadar küçülür. Bilgiler üç saniyede bir yenilenir.

- **Genel:** işlemci, sıcaklık, bellek, disk ve tahtanın ne kadar süredir açık olduğu. Altında açık programlar vardır; "Kapat" programdan kapanmasını ister, beş saniye içinde kapanmayan program için "Zorla kapat" çıkar.
- **Güncellemeler:** bekleyen Pardus güncellemesi sayısı ve son denetimin saati. "Denetle ve güncelle" depoyu yeniden okur ve bekleyenleri kurar. TahtaPilot'un kendi sürümü yalnız gösterilir, çünkü kendiliğinden kurulur.
- **Tahta:** ekranı kilitleme, yeniden başlatma ve kapatma. Son ikisi onay ister. Kapatılan tahta buradan açılamaz. Tahta kilitliyken görüntü karanlıktır; "Kilidi aç" oturumu parola sormadan geri getirir.
- **Programlar:** tahtadaki bütün programlar, Türkçe adlarıyla. "Aç" programı tahtanın ekranında açar. "Kaldır" önce birlikte nelerin gideceğini gösterir; masaüstünü, ağı ya da TahtaPilot'u götürecek bir kaldırma yapılmaz.
- **Program kur:** Pardus Yazılım Merkezi'nin listesinden, bu tahtaya kurulabilen programlar; en çok kullanılanlar üsttedir. Kurulum, panel kapatılsa ya da bağlantı kopsa da tahtada sürer ve panel yeniden açılınca kaldığı yerden gösterilir.
- **Görevler:** tahtanın kendiliğinden yaptığı iki iş, gece temizliği ve sabah hazırlığı (ADR 0024). Her birinin saati, günleri ve son sonucu burada durur; hazırlık için ses düzeyi ve açılacak programlar da seçilir. Değişiklikler "Kaydet" ile tahtaya gider. "Şimdi temizle" ve "Şimdi hazırla" beklemeden çalıştırır.

Aramada büyük küçük harf ve Türkçe harf ayrımı yoktur: "muzik" yazınca "Müzik" bulunur. Arama kutusu seçiliyken klavye panelindir; görüntüye tıklayınca yeniden tahtanın olur.

Panel açılınca `src/board.sh` SSH'den gönderilir ve panel kapanana kadar tahtada çalışır; tahtada bir şey bırakmaz. Yalnız "Görevler" bölümü tahtadaki TahtaPilot paketinin `tahtapilot-gorev` programını kullanır, çünkü görevler bilgisayar kapalıyken de çalışır.

## Deneme

`TP_EKRAN_COMMAND`, ssh komutunun yerine geçer: giriş ve çıkışından RFB konuşan herhangi bir program olabilir. `TP_EKRAN_SHELL` dosya taşıyan ve paneli besleyen ssh komutunun yerine geçer; kabuk komutunu son bağımsız değişken olarak alır (örneğin `docker exec -i tp-rig sh -c`).

Yazı tipi IBM Plex Sans'tır (`assets/IBM-Plex-Sans-OFL.txt`).
