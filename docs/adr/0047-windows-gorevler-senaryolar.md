# 0047 — Windows tahtada otomatik görevler ve senaryolar

- Durum: kabul edildi
- Tarih: 2026-12-23
- İlgili: ADR 0024 (zamanlanmış görevler), ADR 0035 (senaryolar), ADR 0046 (Windows yönetim ikizi)

## Bağlam

Kullanıcı Windows tahtalarda da Pardus'taki gibi tam uzaktan yönetim istedi. Gece temizliği, sabah hazırlığı, akşam kapanması ve senaryolar Windows'ta yoktu. Tahtaya elle erişim yok; yanlış zamanda kapanan ya da kullanıcının işini bozan bir görev uzaktan düzeltilemez.

## Karar

1. **Aynı kurallar tek yerde.** Görev saatleri, ayarların doğrulanması ve senaryo adımları yeni `board/crates/tp-plan` paketine taşındı; Pardus programları ve Windows hizmeti aynı kodu kullanır.
2. **Zamanlayıcı hizmetin içinde.** Windows Görev Zamanlayıcısı yerine hizmet 30 saniyede bir saatlere bakar. Ayarlar ve sonuçlar hizmetin korumalı klasöründe (`gorev\`) durur. Her görev aynı anda bir kez çalışır.
3. **Odadaki iş kullanıcının oturumunda.** Pencereleri kapatma, ses, program açma, son dokunuş zamanı ve çalan ses oturum yardımcısından sorulur. Bilinmiyorsa tahta açık kalır.
4. **Temizlik yalnız eski dosyaları siler** (30 gündür yazılmamış, okunmamış ve 30 günden eski). Hizmet (SYSTEM) yalnız `Windows\Temp` içindeki doğrudan dosyaları siler; alt klasörlere ve bağlantılara girmez. Kullanıcının `%TEMP%` klasörü ve Chrome, Edge, Firefox önbellekleri kullanıcının kendi oturumunda silinir. Belgeler, İndirilenler ve geri dönüşüm kutusuna dokunulmaz.
5. **Kapanma** yalnız saati hizmet çalışırken geldiyse olur: o akşam sonradan açılan ya da uykudan uyanan tahta açık kalır (Pardus gibi). Oturum 10 dakikadan eskiyse, son 10 dakikada dokunulmadıysa, ses ve kurulum (Windows Installer ya da tahtanın güncellemesi) yoksa kapanır; önce bir dakikalık uyarı gösterilir. Oturum yardımcısına ulaşılamaması kimsenin olmadığı anlamına gelmez: yalnız ne konsol kullanıcısı ne de bir masaüstü varsa tahta boş sayılır. Sonuç yazılamazsa tahta kapatılmaz.
6. **Senaryolarda Windows'un yapabildiği adımlar:** pencereleri kapat, program, web sayfası, dosya, mesaj, ses düzeyi, sesi kapat, bekle, kilitle. Kilit açma, parlaklık ve gece ışığı ile "şimdiki hâlden oluştur" Windows'ta sunulmaz; tahta `can` listesinde yalnız yapabildiklerini bildirir.
7. **Saklanan cevaplar** süresi geçse de beş dakikaya kadar hemen söylenir ve arkada yenilenir; değiştiren bir istek saklanan cevabı siler.

## Sonuçlar

- Otomatik görevler ve senaryolar Windows tahtada da aynı sayfalardan yönetilir.
- Kapanma, pencere kapatma ve temizlik gerçek tahtada denenmeden "çalışıyor" sayılmaz.
