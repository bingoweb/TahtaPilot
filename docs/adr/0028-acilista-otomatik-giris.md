# ADR 0028: Tahta açılınca otomatik giriş

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: "bu ekranın da otomatik geçilebilmesi ve istenen modda otomatik giriş yapılabilmesi lazım"; seçtiği hesap Yönetici)
- Tamamladığı: ADR 0025 (yönetim ekranı)

## Bağlam

Pardus ETAP açılınca giriş ekranında üç hesap sunar: Yönetici (`etapadmin`), Öğretmen (`ogretmen`), Öğrenci (`ogrenci`). Giriş ekranını LightDM açar; LightDM'nin kendi otomatik giriş ayarı vardır ve tahtada kullanılmıyordu.

## Karar

1. **LightDM'nin kendi ayarı kullanılır:** `/etc/lightdm/lightdm.conf.d/90-tahtapilot.conf` içinde `autologin-user`. Pardus'un dosyalarına dokunulmaz, parola hiçbir yere yazılmaz. Giriş ekranını taklit eden ya da parola gönderen bir yöntem seçilmedi.
2. **Hesap yönetim ekranından seçilir** ve kapalı gelir. Yalnız tahtada var olan kişi hesapları kabul edilir. Yazılan ayar `lightdm --show-config` ile doğrulanır; LightDM onu görmüyorsa önceki ayar geri konur.
3. **Hesap, tahta yeniden başlatılmadan da değiştirilebilir.** Bir kerelik hesap yalnız `/run/tahtapilot-giris.conf` dosyasına yazılır; `/etc` içinde ona giden bir bağ durur (`91-tahtapilot-bir-kez.conf`). LightDM yeniden başlatılır, 25 saniye sonra ikisi de silinir. Bu işi systemd yapar; bağlantı kopsa da tamamlanır. Açılış ayarına hiç dokunulmaz: o sırada elektrik kesilirse `/run` boşalır, LightDM hedefi olmayan bağı atlar (1.26.0 ile denendi) ve tahta yine açılış ayarıyla açılır.
4. Paket kaldırılınca ayar da silinir.

## Sonuçlar

- Otomatik giriş açıkken tahtayı açan herkes o hesabın dosyalarına parolasız ulaşır. Ekran bunu ayarın altında yazar; `sudo` parola sormayı sürdürür.
- Oturum kapatılınca giriş ekranı yine gelir; otomatik giriş yalnız açılışta olur.
- Sahibin hesabında anahtarlık parolasızdır; otomatik girişten sonra Chrome parola sormaz. Parolalı anahtarlığı olan bir hesapta sorar.
