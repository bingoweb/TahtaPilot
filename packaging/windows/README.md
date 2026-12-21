# Windows tahta hizmeti: kurulum ve otomatik güncelleme

Kurulum tamamlanana kadar kurulum günlüğü geçici klasördeki `tahtapilot-kur.log` dosyasına yazılır. Hizmet kurulduktan sonra günlük, hizmetin veri klasöründeki `guncelle.log` dosyasına geçer. Günlüğe yazılamaması kurulumun ya da geri almanın yarıda kalmasına neden olmaz.

Otomatik denetim, programın sürümü güncel olsa bile durmuş hizmeti yeniden başlatır. Güncelleme ya da yeniden başlatma öncesinde eksik `board.env` yeniden oluşturulur; var olan dosya değiştirilmez. Böylece daha önce kaydedilen tahta adı ve bağlantı ayarları korunur.

Güncelleme görevi SYSTEM hesabıyla altı saatte bir çalışacak ve bilgisayar kapalıyken kaçırdığı denetimi daha sonra yapacak şekilde tanımlanır. Yeni program 45 saniyelik denetimde sağlıklı kalmazsa eski program geri konur. Başarısız paketin özeti kaydedilemediğinde de geri alma sürer; bu ikincil hata günlüğe yazılır.

## Windows 11 uygulama denetimi

Akıllı Uygulama Denetimi, imzasız ya da güvenilirliğini doğrulayamadığı program ve betikleri engelleyebilir. Mevcut Windows paketi henüz kod imzalı değildir; bu engel güncelleme betiğinin düzeltilmesiyle çözülmüş sayılmaz. Kalıcı çözüm W.7'deki imzalı pakettir. Kurulum ve güncelleme Windows'un bu denetimini kapatmaz veya aşmaz.

## Geliştirici bilgisayarında sınama

`installer.tests.ps1`, ek paket gerektirmeden çalışır. Windows PowerShell 5.1'de yalnız test süreci için yerel betiklere izin veren yürütme ilkesi kullanılır; kalıcı sistem ayarı değişmez:

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File packaging/windows/installer.tests.ps1
pwsh.exe -NoProfile -File packaging/windows/installer.tests.ps1
```

On bir senaryo; geçici kurulum günlüğünü, yazılamayan günlük ve başarısız paket kaydını, sağlıklı güncellemeyi, geri almayı, durmuş ve çalışan hizmetleri, deneme kipini, eksik ve mevcut ayarları, paket özeti doğrulamasını ve Windows/Pardus adres listelerinin eşitliğini sınar. Kurulum betiğinin yalnız yönetici denetimi test kopyasında taklit edilir; hizmet, görev ve ağ komutlarının tamamı da taklittir. Dosyalar yalnız doğrulanmış geçici test klasöründe oluşturulur ve kaldırılır.

Bu testler gerçek bir hizmet kurmaz, okul tahtasına bağlanmaz ve görev zamanlayıcıya kayıt yapmaz. Gerçek Windows 11 görev çalışması, 45 saniyelik hizmet sağlığı ve yönetici yetkisi gerektiren eski alt dosya izinlerinin okunması henüz saha doğrulaması bekler. Hizmetin mevcut `secure_dir` kodu alt dosyaları da kapsayarak izinleri sıfırlar; ardından yalnız SYSTEM ve Administrators izinlerini verir. Sahada doğrulanmamış bu adımlar geçmiş sayılmaz.
