# ADR 0029: Yönetim ekranında terminal, işlemler, hizmetler ve günlükler

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan "gerçek bir tam yönetim"i)
- Tamamladığı: ADR 0025 (yönetim ekranı)

## Karar

1. **Gerçek terminal.** Tahtadaki `tahtapilot-yonetim` bir sanal uç (pty) açar ve içinde `root` olarak `bash -l` çalıştırır. Yazılanlar ve çıktı, var olan SSH bağlantısındaki satırlarla taşınır; yeni kapı, yeni hizmet ve yeni parola yoktur. SSH anahtarı zaten `root` yetkisi verdiği için yetki de artmaz.
2. **Tuşlar sırayla, çıktı ölçüyle.** Terminal istekleri geldikleri sırada, hiç beklemeden işlenir. Ekrana yazılmamış çıktı 256 KB'ı geçince program bekletilir; böylece durmadan yazan bir komut da Ctrl+C ile durur, öteki sayfalar yanıt almayı sürdürür.
3. **Bağlantı bitince terminal de biter.** Kabuk kapanınca arkada bıraktığı işler terminali açık tutmaz. Uzun işler için kullanıcı `systemd-run` ya da `nohup` kullanır.
4. **İşlemler `/proc`'tan okunur.** Bir işlem numarasıyla ve başlama anıyla tanınır; numara bu arada başkasına geçtiyse sonlandırılmaz (`pidfd` ile tutulur). Öncelik bütün iş parçacıklarına uygulanır.
5. **Tahtayı erişilemez bırakacak olan durdurulmaz.** SSH, `tahtapilotd`, ağ, ad çözme, dbus, polkit, logind, günlük ve udev hizmetleri durdurulamaz, açılıştan çıkarılamaz ve işlemleri sonlandırılamaz (`services::KEPT`). `tahtapilotd` yalnız hatada yeniden başlar; elle sonlandırılsaydı tahta bir sonraki açılışa kadar uzaktan erişilemez olurdu. Bu bağlantıyı taşıyan işlemler de böyledir. Tahtayı kapatan, uyutan ya da kurtarma kipine alan birimler (`systemd-poweroff.service` gibi) listede görünmez ve başlatılamaz; kapatma yalnız "Kilit ve güç" sayfasındadır. Birimin gerçek adına, `SuccessAction`, `Conflicts` ve ona bağlı olanlara her işlemden önce bakılır. Terminal bu korumanın dışındadır: orada yazılan komut olduğu gibi çalışır.
6. **Günlükler `journalctl` ile,** 200 satırlık sayfalarla okunur; canlı izleme son görülen kaydın imlecinden sonrasını ister. Arama 20 saniyede kesilir.

## Seçilmeyenler

- Pencerede ayrı bir `ssh` uçbirimi (Windows ConPTY): ikinci bir bağlantı, ikinci bir yeniden bağlanma kuralı ve yalnız Windows'a özgü kod gerektirir.
- Günlük için sürekli çalışan `journalctl --follow`: sayfa kapanınca ya da süzgeç değişince yönetilecek bir işlem daha demektir.

## Sonuçlar

- Arayüze `@xterm/xterm` ve `@xterm/addon-fit` (MIT) eklendi; tahtaya yeni paket eklenmedi.
