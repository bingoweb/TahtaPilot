# ADR 0048: Windows tahtada güvenlik duvarı ve geri dönüşlü deneme

- Durum: Kabul edildi
- Tarih: 2026-12-23
- Karar veren: kullanıcı (istek), Claude (tasarım)
- İlgili: ADR 0033 (Pardus güvenlik duvarı), ADR 0046, ADR 0047

## Bağlam

Kullanıcı Windows tahtalarda da tam uzaktan yönetim istedi. Tahtaya elle erişim yok; güvenlik duvarında yanlış bir ayar tahtayı ulaşılmaz bırakmamalı.

## Karar

1. **Geri dönüş sistemin görevinde.** Değişiklikten önce, duvarın o anki durumunu yeniden kuran bir betik hizmetin korumalı klasörüne (`geri\duvar.ps1`) yazılır ve SYSTEM olarak çalışan bir zamanlanmış görev kaydedilir. Görev 90 saniye sonra ve her açılışta betiği çalıştırır; hizmet de aynı süre sonunda kendi saatiyle çalıştırır. Kapatmak geri dönüş kurmaz: kapalı duvar tahtayı ulaşılmaz yapamaz. Hizmet durmuş, güncellenmiş ya da bağlantı kopmuş olsa da çalışır. Görev kaydedilemezse hiçbir şey değiştirilmez.
2. **Onay yeni bir bağlantı ister.** Sayfanın `wall.keep` isteği gelince hizmet sunuculardan birine yeni bir bağlantıyla ulaşmayı dener; ulaşamazsa hemen geri döner, ulaşırsa görevi ve betiği siler.
3. **Açmak Windows güvenlik duvarını açar** (üç profil, gelen bağlantılar varsayılan olarak engelli); Windows'un kendi izin kuralları kalır. **Kapı anahtarları** yalnız değiştirilen kapılar için `TahtaPilot` grubunda izin ya da engel kuralı yazar; engel kuralı her izinden üstündür. Kapatmak bu gruptaki kuralları siler.
4. **Tahtaya gerekli olanlar** (tahta programları ve adres alma, UDP 68/546) kapatılamaz. Giden bağlantılara dokunulmaz; tahtanın sunucuyla bağlantısı giden yönlüdür.

## Sonuçlar

- Sayfa Pardus ile aynıdır; Windows'ta "engellenen paket" sayısı yoktur.
- Pardus'tan farkı: açıkken Windows'un izin verdiği programlar (ör. dosya paylaşımı açıksa) açık görünür ve ayrıca kapatılabilir.
- Geri dönüş gerçek tahtada denenmeden "çalışıyor" sayılmaz.
