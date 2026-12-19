# ADR 0031: Yönetim ekranında kullanıcı hesapları

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan "gerçek bir tam yönetim"i)
- Tamamladığı: ADR 0025 (yönetim ekranı), ADR 0028 (açılışta otomatik giriş)

## Karar

1. **Hesaplar Pardus'un kendi araçlarıyla yönetilir** (`useradd`, `usermod`, `userdel`, `gpasswd`, `chpasswd`). TahtaPilot ayrı bir hesap listesi tutmaz.
2. **Tahtayı yönetebilen en az bir açık hesap kalır.** Değişiklikler bütün pencereler için sıraya girer; her biri öncekinin sonucuna bakar. Son yönetici silinemez, kapatılamaz ve yetkisi kaldırılamaz. `root` ve hizmet hesapları sayfada yoktur, istekle de değiştirilemez.
3. **Açılışta kendiliğinden girilen hesap kapatılamaz ve silinemez;** önce açılış hesabı değiştirilir. Oturumu açık hesap da silinemez.
4. **Parola komut satırına yazılmaz,** programın girişinden verilir. En az 6 karakterdir. Bilgisayardaki pencere yalnız isteğin adını gösterir, içeriğini göstermez.
5. **Parola `chpasswd --crypt-method YESCRYPT` ile yazılır.** Pardus ETAP'ın PAM ayarı (`pam_unix … use_authtok`, önünde parola soran bir modül yok) sıradan `chpasswd`ye her zaman "Authentication token manipulation error" verdirir. Sistemin PAM dosyası değiştirilmez.
6. **Kapatılan hesabın süresi de bitirilir** (`--expiredate 1`). Yalnız parolayı kilitlemek, parolasız girişleri durdurmaz; parola değişince de kilit kalkar. Kapalı hesabın parolası değişirse hesap kapalı kalır.
7. **Yeni hesap öğretmen hesabının gruplarını alır;** yönetici seçilirse `sudo` da eklenir. Parola yazılamazsa yarım kalan hesap silinir.
8. **Silinen hesabın `/home` altında kalan dosyaları kimseye geçmez.** Aynı adda klasör duruyorsa o adla hesap açılmaz; yeni hesabın numarası `/home` altındaki bütün sahiplerden büyüktür.

## Sonuçlar

- Parola değişince hesabın anahtarlığı eski parolayla kalır; tahta ilk girişte onu bir kez sorabilir. Sayfa bunu söyler.
- Gerçek tahtada geçici bir hesapla denendi: açma, parola değiştirme, ad, yetki, kapatma, açma ve silme. Sonunda hesap dosyaları öncekiyle birebir aynıydı.
