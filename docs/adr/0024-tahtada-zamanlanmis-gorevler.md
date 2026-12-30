# ADR 0024: Tahtada zamanlanmış görevler

- Tarih: 2026-12-19
- Durum: kabul edildi (kullanıcı kartları, 2026-12-19)
- Tamamladığı: ADR 0013 (Pardus güncellemeleri), ADR 0023 (yönetim paneli)

## Bağlam

Tahta gece çoğunlukla açık kalıyor. Pardus güncellemeleri zaten her gün kendiliğinden kuruluyor (ADR 0013), ama iki iş elle kalıyordu: zamanla biriken dosyalar ve önceki günden açık kalan pencereler. 2026-12-19'da tahtada 1,5 GB 30 günden eski sistem günlüğü ve 2,8 GB 30 gündür kullanılmamış önbellek dosyası vardı.

Kart cevapları: gece temizliğinde "Yalnız gereksiz dosyalar" (çöp kutusuna ve İndirilenler'e dokunulmaz), sabah hazırlığında "Topla ve programları aç" (kaydedilmemiş belgesi olan program zorla kapatılmaz).

## Karar

1. **Tek program:** `board/tahtapilot-gorev`, root olarak çalışır. Ağa ya da tahta hizmetine bağlı değildir; ayarlarını yalnız root değiştirebilir, yönetim paneli bunu `ssh tahta` üzerinden yapar. Ayarlar ve son sonuçlar `/var/lib/tahtapilot-gorev` içindedir.
2. **Paketle kapalı gelir.** Sahibi açmadıkça hiçbir tahtada bir şey silinmez, pencere kapanmaz.
3. **Zaman:** systemd zamanlayıcıları. Seçilen saat `/etc/systemd/system/<zamanlayıcı>.d/zaman.conf` dosyasına yazılır, paket güncellemesi onu değiştirmez. Gece kapalı kalan tahta temizliği açılınca yapar. Sabah hazırlığı seçilen saatten en çok iki saat sonrasına kadar ve günde bir kez yapılır; geç açılan tahta da böylece hazırlanır, öğleden sonra açılan tahtaya karışılmaz.
4. **Temizlik yalnız üç şeyi siler:** 30 günden eski sistem günlükleri (`journalctl --vacuum-time`), indirilmiş kurulum paketleri (`apt-get clean`) ve `~/.cache` içinde adı bilinen, programın eksilince yeniden ürettiği önbelleklerin (tarayıcılar, küçük resimler, ekran kartı ve yazı tipi önbellekleri) 30 gündür ne okunmuş ne yazılmış dosyaları. Klasörün tamamı silinmez: bazı programlar orada gerçek iş tutuyor. İlk denemede Xournal++'ın otomatik kayıtları da gidince liste tersine çevrildi. Önbellek, klasörün sahibi olan kullanıcının yetkisiyle temizlenir ve bağlantılar izlenmez; böylece bir öğrencinin koyduğu bağlantı root'a başka bir dosyayı sildiremez.
5. **Hazırlık kimsenin işini bölmez:** telefon tahtayı yönetiyorsa, tahtadan ses geliyorsa ya da son 10 dakikada tahtaya dokunulmuşsa hiçbir şey yapılmaz. Birden çok oturum varsa ekrandaki oturum hazırlanır. Oturum yeni açılmışsa (10 dakikadan kısa) pencereler o günündür, kapatılmaz; yalnız ses ve programlar ayarlanır. Pencereden, kapat düğmesine basılmış gibi kapanması istenir; kaydetmeyi soran program açık kalır ve panelde yazılır. Sormadan kapanan bir programdaki (örneğin tarayıcıdaki yarım form) yazılanlar kaybolur.

## Sonuçlar

- Elle çalıştırma ("Şimdi temizle", "Şimdi hazırla") zaman ve kullanım denetimini atlar; hazırlık önce onay ister.
- Pencereleri kapatma ve program açma Cinnamon'un `org.Cinnamon.Eval` arayüzüne dayanır; yönetim paneli de aynı yolu kullanır. XFCE'de ikisi de masaüstü ajanına sorar (ADR 0063).
- Güncelleme ile temizlik aynı ana gelirse paketleri güncelleme kendisi siler; bu bir hata sayılmaz.
