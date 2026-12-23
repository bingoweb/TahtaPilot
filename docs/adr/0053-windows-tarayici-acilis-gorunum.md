# ADR 0053: Windows tahtada tarayıcı kuralları, açılış programları, duvar kâğıdı ve oturum

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0034, ADR 0045

## Bağlam

Pardus tahtalarda yönetim ekranı siteleri kapatır, açılışta başlayanları açıp
kapatır, duvar kâğıdını değiştirir ve oturumu yönetir. Windows tahtada bunların
karşılığı yoktu.

## Karar

1. **Tarayıcı kuralları** Chrome, Edge ve Firefox'un kayıt defterinden okuduğu
   ilkelerle verilir. Hizmet yalnız kendi yazdığı değerleri değiştirir; aynı
   yerde başkasının koyduğu bir değer varsa hiçbir şey yazmadan reddeder.
   Açılış sayfası sunulmaz: Chrome ve Edge bunu yalnız etki alanına bağlı
   bilgisayarlarda uygular.
2. **Açılış programları** Görev Yöneticisi'nin kullandığı `StartupApproved`
   anahtarıyla açılıp kapatılır; hiçbir girdi silinmez. Bir hesabın kendi
   girdileri, hesabın oturumu açıkken görünür.
3. **Duvar kâğıdı** oturumdaki yardımcı tarafından, o kullanıcının adına
   değiştirilir. Varsayılan programlar ve yazı tipleri sunulmaz (Windows
   varsayılan programı bir programın seçmesine izin vermez).
4. **Oturum** yalnız kapatılabilir. Kendiliğinden giriş ve hesap değiştirme,
   hesabın parolasını tahtada saklamayı gerektirdiği için sunulmaz.

## Sonuçlar

- Tarayıcı açıkken verilen kural, tarayıcı yeniden açılınca uygulanır.
- Kuralların kaydı `ProgramData\TahtaPilot\tarayici.json` dosyasındadır.
