# Windows tahta: Pardus ile aynı yönetim için kalanlar

Bu liste, yönetim ekranının her isteğinin Windows tahtada karşılığı olup
olmadığını tutar. Bir iş bitince buradaki satırı da güncellenir. “Denenmedi”
yazan satır, gerçek bir Windows tahtada henüz elle denenmemiştir.

## Yapıldı

- Canlı ekran, fare, klavye, iki yönlü pano (tahtadan gelen metinde Türkçe
  harfler 0.55.0 ile; tahtadan bilgisayara gelişi tahtada denendi).
- Sürükleyip bırakarak ve Dosyalar sayfasından dosya gönderme, bilgisayara
  indirme (0.55.0; 0.55.1 ile tahtada denendi).
- Dosyalar, çöp kutusu, işlemler, hizmetler, terminal.
- Sistem, sağlık, diskler, açılıştakiler, olaylar, günlükler, programları açma.
- Ses düzeyi, kilit, yeniden başlatma ve kapatma.
- Okuma: kullanıcılar, yazıcılar, Bluetooth, güvenlik duvarı, ağ,
  zamanlanmış görevler.
- Genel bakış: mesaj gösterme, web sayfası açma, açık pencereleri kapatma,
  hoparlör denemesi (tahtada denenmedi).
- Otomatik görevler (gece temizliği, sabah hazırlığı, akşam kapanması) ve
  senaryolar (0.51.0; tahtada denenmedi).
- Kullanıcı işlemleri (ekleme, parola, ad, yöneticilik, kapatma, silme) ve
  yazıcı işlemleri (varsayılan, duraklatma, deneme sayfası, iptal) (0.52.0;
  tahtada denenmedi).
- Güvenlik duvarını açma, kapatma ve tek tek kapılar; onaylanmayan değişiklik
  kendiliğinden geri dönüyor (0.53.0; tahtada denenmedi).
- Bağlantı denetimi (0.54.0; tahtada denenmedi). Kablolu bağlantının adresini
  değiştirme yazıldı ama gerçek tahtada denenene kadar sayfada görünmüyor.
- Sabit bir listeden program kurma ve winget'in tanıdığı programları kaldırma
  (0.56.0; tahtada 7-Zip kurup kaldırarak denendi).
- Tarayıcı kuralları (site kapatma, yer imleri, gizli pencere, güvenli
  arama, kapanınca silme), açılıştakileri açıp kapatma, duvar kâğıdı ve
  oturumu kapatma (0.58.0; oturumu kapatma dışındakiler tahtada denendi).
- Açılışta parola sormadan oturum açma; parola Windows’un gizli deposunda
  (0.59.0; tahta yeniden başlatılarak denenmedi).
- İleri ayarlar (boşta kalınca, güç düğmesi, bildirimler, güncelleme saatleri),
  tahtanın adı, saat dilimi ve saat eşitleme (0.60.0; ayarların yazılması
  tahtada denendi, tahta yeniden başlatılmadı ve uyutulmadı).
- Windows ayrıntıları: öneriler, haberler, internet araması, oyun kaydı,
  yapışkan tuşlar, belleklerin kendiliğinden çalışması, dosya uzantıları,
  kullanım bilgisi, hızlı başlatma; güncellemelere ara verme (0.60.0).
- Saklanan cevap hemen söyleniyor, arkada yenileniyor.
- Yapılamayan işlerin sayfa ve düğmeleri yönetim ekranında gösterilmiyor.
- Bluetooth aygıtının o anda bağlı olup olmadığı henüz öğrenilemiyor.

## Gerçek tahtada ölçüm (0.50.0, 2026-12-22)

- Okuma sayfalarının hepsi cevap verdi. Mesaj, web sayfası, pencere kapatma
  ve hoparlör denemesi tahtada denenmedi.
- Bazı sayfaların ilk açılışı hâlâ 2–5 saniye (güvenlik duvarı ve görevler 5 sn).

## Sırada

1. Ağ işlemleri: adres değiştirmeyi tahtada deneyip açmak, Wi-Fi bağlanma.
2. Yazıcı ekleme ve kaldırma; Bluetooth işlemleri.
3. Depolama: klasör boyutları, USB çıkarma.
4. Açılıştakileri ekleme ve kaldırma; dil ve klavye; USB bellekleri kapatma.
5. Programların güncellemeleri (winget).
6. Dosya sıkıştırma ve izinler.

Hesap değiştirme (“şimdi bu hesapla gir”) şimdilik yapılmayacak (ADR 0054).
