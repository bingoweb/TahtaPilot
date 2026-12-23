# ADR 0056: Windows ayrıntıları

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0053, ADR 0055

## Bağlam

Kullanıcı, Winhance adlı programın Windows ayarlarını inceleyip işe yarayanların
Tahta ekranı programına eklenmesini istedi. Winhance'in kaynağı açıktır, ama
lisansı (PolyForm Shield 1.0.0) özgür yazılım lisansı değildir: kodunu alan,
lisans metnini de taşımak ve rakip ürün çıkarmamak zorundadır.

## Karar

1. Winhance'ten kod, metin ya da görsel alınmaz. Oradan yalnız hangi Windows
   ayarlarının var olduğu öğrenildi; liste, metinler ve uygulama bizimdir.
2. 380'e yakın ayardan derste karşılığı olan dokuzu seçildi: öneriler,
   görev çubuğundaki haberler, aramada internet sonuçları, oyun kaydı,
   yapışkan tuşlar, takılan bellekteki programın kendiliğinden başlaması,
   dosya uzantıları, kullanım bilgisi ve hızlı başlatma. Ayrıca “İleri ayarlar”
   sayfasında güncellemelere bir, iki ya da dört hafta ara verilebilir.
3. Değer değişmeden önce eski hâli `HKLM\SOFTWARE\TahtaPilot\Ayarlar` altında
   saklanır. Anahtar geri çevrilince tahta, bulunduğu hâle döner. Ayarı başka
   bir program yapmışsa Windows'un kendi değeri yazılır.
4. Şunlar bilerek alınmadı: güncellemeleri bütünüyle kapatmak, kullanıcı
   hesabı denetimini ve bellek bütünlüğünü kapatmak, Windows hizmetlerini
   durdurmak, işlemci ve ekran kartı ince ayarları. Bunlar okuldaki bir
   tahtayı güvensiz bırakır ya da ders için ölçülebilir bir yarar sağlamaz.

## Sonuçlar

- Hesaba bağlı ayarlar, yalnız o hesap tahtada açıkken değişir. Hesabı tahta
  kendisi bulur; bilgisayardaki program hesap seçemez.
- TahtaPilot kaldırılırken saklanan eski değerler geri yazılır. O sırada açık
  olmayan hesapların kendi ayarları olduğu gibi kalır.
- Ayarların çoğu, oturum yeniden açılınca kesinleşir; sayfa bunu söyler.
