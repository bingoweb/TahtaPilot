# ADR 0012 — Anında güncelleme: beklemeden, sormadan, şifresiz

- Durum: Kabul edildi (kullanıcı kararı, 2026-10-30)
- Değiştirdiği: ADR 0009 "yalnız tahta boştayken kurar" maddesi; ADR 0010'daki "~2 dakika" gecikmesi ve `test`/`stable` kanalları

## Bağlam
ADR 0009 güncellemenin ders ortasında bir şeyi kesmemesi için yalnız tahta boştayken kurulmasını öngörüyordu. Kart 1.17 ayrıca kararlı kanalda en çok 30 dakikada bir denetim yapıyordu.

Kullanıcı bunu istemiyor: sürümleri yalnız kendisi ve yalnız okul saatleri dışında yayımlıyor. Bir sürüm yayımlandığında tahtanın bunu hemen fark etmesini ve hiçbir şifre ya da onay istemeden kendini güncellemesini istiyor. "Boş tahta" ölçütü ayrıca güvenilmez bir bekleme yaratıyordu: unutulan bir kontrol ya da açık kalmış bir içerik, güncellemeyi süresiz erteleyebilirdi.

## Karar
1. **Beklemeden kurar.** İmzası ve SHA-256'sı doğrulanan yeni paket, görüldüğü turda hemen kurulur. Meşguliyet denetimi, zaman penceresi ve ekranda soru yoktur. Sahne kabuğu yeni sürümü görünce sahne ne olursa olsun hemen yeniden başlar.
2. **Şifresiz.** Güncelleme root olarak çalışan `tahtapilot-update` hizmeti tarafından yapılır; `pkexec`, polkit penceresi ya da kullanıcıya soru yoktur. Yönetici parolası yalnız ilk paketin elle kurulumunda bir kez sorulur.
3. **Anında haber.** GitHub, sürüm deposunda bir sürüm yayımlandığında sunucuya imzalı bir webhook gönderir (HMAC-SHA256, gizli anahtar yalnız sunucuda). Sunucu bekleyen bütün long-poll'ları uyandırır ve yanıta bir `update` sayacı ekler. Tahta hizmeti bu sayacı yerel bir dosyaya yazar; root `tahtapilot-update.path` birimi güncelleme turunu başlatır. Bildirim yalnız "bak" demektir; komut, adres ya da dosya taşımaz. Tahta yalnız imzalı manifeste güvenir.
4. **Yedek.** Webhook ya da sunucu çalışmazsa her tahta 2 dakikada bir manifesti kendisi denetler (her iki kanalda; 30 dakikalık kısıtlama kaldırıldı).
5. **Sağlık denetimi.** Kurulumdan sonra hizmet yeniden başlatılır. Hizmet 90 saniye içinde yeni sürümü bildirmezse önceki pakete dönülür ve o sürüm bir daha denenmez.
6. **Tek kanal (kullanıcı kararı, 2026-10-30).** Bütün tahtalar her sürümü aynı anda alır. Test kanalı, ön sürüm (prerelease) ve elle kararlı yapma yoktur; kapıdan geçen her kod gönderimi doğrudan en son sürüm olur. Sunucu da aynı sürümü izler. Bu, ADR 0010'daki `test`/`stable` kanallarının ve kanal paketinin yerine geçer.

## Sonuçlar
- Yeni bir sürüm GitHub'da göründükten birkaç saniye sonra tahtalar güncellemeye başlar; indirme ve kurulumla birlikte toplam süre genellikle 1–2 dakikadır.
- Okul saatinde bir sürüm yayımlanırsa açık bir ders kesilebilir. Bu kullanıcının bilerek kabul ettiği bir risktir; sürümü ne zaman yayımlayacağına kullanıcı karar verir. Hatalı bir sürüm bütün tahtalara aynı anda gider. Buna karşı koruma kapı (testler), imza, kurulum sonrası sağlık denetimi ile geri dönüş ve tahtanın kendi testidir (1.19); düzeltme bir sonraki sürümle gelir.
- Sürüm deposundaki webhook 2026-10-30'da kuruldu; gizli anahtarı sunucu ortamına eklenir (Kullanıcı kuyruğu, kart 1.17b).
