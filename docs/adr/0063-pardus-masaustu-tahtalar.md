# ADR 0063 — Pardus masaüstü (XFCE) yüklü tahtalar

- Tarih: 2026-12-30
- Durum: Kabul edildi; 0.71.3 ile yayımlandı ve Pardus masaüstü yüklü bir tahtada denendi
- Karar veren: Sahibi (istek: "dene4 tahtası pardus etap değil pardus masaüstü yüklü ve bu sürümde tahta ekranının bazı işlevleri çalışmıyor"), yöntem: Claude
- Dayandığı: ADR 0002 (X11), ADR 0020 (niyetler), ADR 0024 (zamanlanmış görevler), ADR 0027 (tahta ayarları), ADR 0055 (ileri ayarlar)

## Sorun

Yönetim ekranının oturumla ilgili bütün işlevleri ETAP'ın masaüstü Cinnamon'a soruluyordu (`org.Cinnamon.Eval`, `org.cinnamon.*` ayarları, Muffin'in ekran arayüzü). ETAP olmayan Pardus'un masaüstü XFCE'dir ve bunların hiçbiri orada yoktur.

## Ölçüm (Pardus 25.2, XFCE 4.20, X11, LightDM; yalnız okuyarak, 2026-12-30)

- Çalışmayanlar: açık pencereler, pencere kapatma, program listesi ve program açma, dosya ile sayfa açma, senaryolar, kilitleme ve kilidi açma, duvar kâğıdı, varsayılan programlar, çözünürlük, öğe ve yazı boyutu, ekranın kararması, uyku, güç düğmesi, bildirimler, USB belleğin açılması, sabah hazırlığı, akşam kapanması ve telefondaki "Kilitle".
- Açılış programları listesi XFCE'nin programlarını göstermiyor, kapatma anahtarı bir işe yaramıyordu. Masaüstünün kendi paketleri kaldırılmaya karşı korunmuyordu.
- Çalışanlar: ekran görüntüsü, dosyalar, paketler, ağ, ses, kullanıcılar, hizmetler, günlükler, telefonla pencere ve sunum yönetimi.

## Karar

1. **İki masaüstü desteklenir: Cinnamon (ETAP) ve XFCE (Pardus).** Oturumun hangisi olduğu logind'in `Desktop` değerinden anlaşılır. Cinnamon'da hiçbir şey değişmez; XFCE yolu yalnız XFCE oturumunda çalışır.
2. **Oturuma sorulanları kendi masaüstü ajanımız yanıtlar.** XFCE'nin `Eval` benzeri bir arayüzü yoktur. `tahtapilot-masaustu iste <json>` her soru için bir kez, oturumun kullanıcısı olarak çalışır ve tek satır JSON yazar: pencereler, kapatma, programlar, açma, varsayılan program, dokunulmadan geçen süre. Yeni program, hizmet, port ya da paket yoktur.
3. **Ayarlar XFCE'nin kendi deposuna yazılır** (`xfconf-query`), ekran `xrandr` ile değişir, kilit `xflock4`'tür. Böylece tahtanın başındaki ayar pencereleri de aynı değeri gösterir.
4. **Açılan program oturumun parçası olur** (`systemd-run --user`): oturumun dilini alır, yönetim bağlantısı kapanınca kapanmaz.
5. **Yönetim ekranı aynı kalır.** İstekler ve yanıtların biçimi değişmez; bilgisayardaki program tahtanın masaüstünü bilmek zorunda değildir.

## Sonuçlar

- Pencere başlığı artık ajan tarafından da okunur, ama yalnız sahibinin yönetim ekranı sorduğunda; telefona gönderilmez.
- XFCE'de öğe boyutu yalnız %100 ve %200'dür. Boyut değişince açık programlar bozuk görünebilir, yeniden açılınca düzelir.
- Denenen öğe boyutu XFCE'de hemen diske yazılır. Deneme sürerken tahta kapanırsa eski boyut, o kullanıcının oturumu açıkken yönetim ekranı yeniden bağlanınca geri gelir; bunun için eski değer de her kullanıcı için ayrı bir dosyada diskte durur.
- Bir pencerenin numarası programının süreç numarasını da taşır. X sunucusu kapanan bir programın pencere numarasını sıradaki programa verir; yalnız pencere numarasına bakılsaydı "Zorla kapat" başka bir programı kapatabilirdi.
- Ekranın kararması tam dakikadır; en çok 300 dakikadan sonrası Pardus'un kendi ayarında 300 yazılır. Film gibi ekranı açık tutan bir program çalışırken ya da XFCE'nin sunum modunda değiştirilirse yeni süre bir sonraki oturumda geçerli olur.
- Masaüstünün kendi paketlerini koruyan liste, XFCE kurulu olmayan tahtada eskisi gibidir.
- GNOME gibi başka masaüstleri ve Wayland desteklenmez.

## Değerlendirilen seçenekler

- **`wmctrl` ve `xdotool` kurmak:** tahtaya yeni paket gerekir, program adları ve varsayılan programlar yine eksik kalırdı.
- **Sürekli çalışan bir D-Bus hizmeti:** ajanın bağlantısı koptuğunda yönetim ekranı da susardı; tek seferlik çalıştırma bağımsızdır.
- **Tahtaya ETAP kurmak:** sahibi Pardus masaüstünü seçmiş; program tahtaya uyar.
