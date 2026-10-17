# ADR 0005: Sahip öğretmen modeli, kısa ömürlü davet, lease

- Durum: Kabul edildi
- Tarih: 2026-10-17

## Bağlam
- v0.1'de tek bir 10 dakikalık oturum hem eşleştirme hem kontrol hakkıydı; dersin 11. dakikasında komutlar reddediliyordu. 6 haneli kod hız sınırı olmadan 10 dakika geçerliydi.
- Okul ilkokuldur: **her öğretmenin kendi tahtası var**, bir tahtayı farklı öğretmenler kullanmaz.

## Karar
- **Sahip:** her tahtanın bir sahip öğretmeni vardır. Sahibin cihazları (telefon, gerekirse tablet) tahta tarafından **bir kez fiziksel onayla** tanınır. Sonraki her bağlantı QR'sız ve onaysızdır: PWA son tahtasını hatırlar.
- **Davet (QR):** yalnız ilk eşleştirme, yeni cihaz ekleme veya sahip değişikliği için. 60 sn ömürlü, tek kullanımlık.
- **Lease:** kontrol hakkı. Aynı anda tek sahip cihaz (telefon + tablet çakışırsa son bağlanan kazanır, öteki bilgilendirilir). Kalp atışı 30 sn; 2 dk sessizlikte düşer, cihaz geri gelince otomatik yeniden alınır. Zamanla bitmez; güvenlik öğretmen değişimine dayanmadığı için ders sınırına bağlı değildir.
- **Rozet:** lease varken tahtada her an görünür; dokununca düşer.
- **Sahiplik sıfırlama:** yalnız tahtada fiziksel işlemle (kabuk ayarları) veya yönetim ekranından.
- 6 haneli kod yalnız QR okunamazsa, **her zaman** tahta onayıyla ve hız sınırıyla.

## Sonuçlar
- Günlük kullanım: telefonda TahtaPilot simgesine dokun → bağlı. QR yok.
- Sunucu, tahta başına sahip cihazların açık anahtarlarını saklar.
- Teneffüs modu (Faz 3) güvenlik değil düzen özelliğidir: içeriği kapatır, lease'i düşürmez.
