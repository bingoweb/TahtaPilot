# ADR 0027: Tahtanın ses, ekran ve güç ayarları

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: "sanki tahtanın başındaymışız gibi her şeyi"; sıradaki bölüm kartı)
- Tamamladığı: ADR 0024 (zamanlanmış görevler), ADR 0025 (yönetim ekranı)

## Bağlam

Yönetim ekranının ikinci bölümü tahtanın ayarlarıdır. Neyin uzaktan değiştirilebildiği 2026-12-19'da tahtanın kendisinde ölçüldü: ses PipeWire'dan, görüntü Cinnamon'un kendi ekran arayüzünden, işlemci biçimi `power-profiles-daemon`'dan ayarlanıyor. Panel (`HEC Product-UHD`) HDMI kablosundaki DDC/CI hattından parlaklık, karşıtlık ve kendi ses düzeyini söylüyor ve değiştiriyor.

## Karar

1. **Ayarlar mevcut programa eklenir:** `tahtapilot-yonetim` içinde `settings.get`, `sound.*`, `screen.*`, `panel.set` ve `power.profile`. Yeni program, hizmet ya da port yoktur. Ses ve görüntü, ekrandaki oturumun kendi yetkisiyle değişir; oturum yoksa gösterilmez.
2. **Çözünürlük ve öğe boyutu önce denenir.** Yeni görüntü 20 saniye içinde onaylanmazsa tahta önceki görüntüye kendisi döner; pencere kapanır ya da bağlantı kesilirse de döner. Geri dönüş tahtada çalışır, bilgisayara bağlı değildir. Önceki görüntü `/run/tahtapilot-ekran.json` dosyasında durur; aynı anda açılan ikinci pencere ya da yarıda kalan bağlantı onu kaybettirmez. Onaylanan ayarı Cinnamon saklar. Yalnız ekranın kendi en boy oranındaki boyutlar ve tam katlar (%100, %200, %300) sunulur; ara değerlerde masaüstü bulanık çizilir. Ekran kilitliyken ya da birden çok ekran bağlıyken değiştirilmez.
3. **Panel ayarları DDC/CI ile yapılır.** Yeni crate: `i2cdev` (yalnız `tahtapilot-yonetim`). `ddcutil` paketi yerine seçildi: tahtaya yeni paket kurmak gerekmez ve üç değer için yeterlidir. Her yanıtın sağlaması denetlenir, gürültülü yanıt yeniden sorulur. Yanıt vermeyen ekranda bu ayarlar görünmez. Parlaklık %5'in, karşıtlık %20'nin altına tahtada indirilemez.
4. **Akşam kapanması** `tahtapilot-gorev`'in üçüncü görevidir (`off`, `tahtapilot-kapanma.timer`) ve kapalı gelir. Telefon bağlıyken, ses çalarken, kurulum sürerken ya da son 10 dakikada tahtaya dokunulmuşsa bekler; en çok iki saat bekler, sonra o gün vazgeçer. Bunlardan biri öğrenilemezse ya da uyarı gösterilemezse tahta kullanımda sayılır ve açık kalır. Başka bir programın kurulumu `dpkg` kilidinden anlaşılır. Beklerken ayar değişirse o akşam vazgeçer, yeni saatte yeniden çalışır. Kapanmadan bir dakika önce tahtada uyarı çıkar, ekrana dokunmak kapanmayı erteler. ETA'nın kendi `eta-shutdown` hizmeti kullanılmaz: programları kapatmadan gücü keser (`poweroff -f`).
5. **Ekranın görüntüsünü kesmek (DPMS) ve panelin güç düğmesi (DDC `D6`) sunulmaz.** Tahtanın bilgisayarı panelin içindedir; görüntü kesilince panelin onu da kapatıp kapatmadığı, tahtanın başında kimse yokken denenemez.

## Sonuçlar

- Kapanan tahta uzaktan açılamaz; ekran bunu ayarın yanında yazar.
- Gece ışığı Pardus'un kendi programının ayar dosyasına yazılır, program bir sonraki oturumda onu uygular.
- `i2c-dev` çekirdek modülü ayarlar sayfası açılınca yüklenir; aygıtlarına yalnız root ulaşır.
