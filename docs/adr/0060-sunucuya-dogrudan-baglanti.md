# ADR 0060: Tahtalar sunucuya doğrudan bağlanır

- Durum: kabul edildi (2026-12-29), DNS kaydı aynı gün 19.02'de çevrildi
- İlgili: ADR 0006 (madde 1 değişir), ADR 0023

## Bağlam

ADR 0006'ya göre MEB ağı sunucunun adresini engellediği için sunucu dışarıya yalnız Cloudflare Tunnel ile açılıyordu. 2026-12-29'da kullanıcı engelin bir adres için kalktığını bildirdi ve tünel yerine doğrudan bağlantı istedi. Aynı gün okuldaki tahtadan (MEB ağı) ölçüldü:

- Filtre IP'ye değil ada bakıyor. `tahtapilot.taylansoylu.tech` de açılmış; sunucuya doğrudan yönlendirilince 15 denemenin 15'inde yanıt geldi. Yeni alt adlar ve sunucunun IP'si engelli.
- Tahta 2026-12-27 13:21'de kendiliğinden `workers.dev`'den bu ada geçmiş.
- MEB bu addaki TLS'i açıyor (`MEB-CERT-DSL`).

## Karar

1. **Ad aynı kalır, DNS kaydı değişir.** `tahtapilot.taylansoylu.tech` tünel yerine sunucunun kendisini gösterir ve Cloudflare'in aracılığından çıkar. Ad bütün tahtalarda ve bilgisayarlarda listenin başında olduğu için hiçbiri güncellenmez; kapalı tahtalar da açılınca doğrudan bağlanır.
2. **Önde nginx durur** (`infra/vps/nginx-tahtapilot.conf`). TahtaPilot sunucusu yalnız `127.0.0.1:8080`'de dinlemeyi sürdürür. Sertifika Let's Encrypt'tendir ve kendiliğinden yenilenir.
3. **İstemcinin adresini nginx yazar.** Sunucu hız sınırını `CF-Connecting-IP` başlığına göre tutar; nginx dışarıdan gelen değeri her zaman bağlantının gerçek adresiyle değiştirir.
4. **Tünel ve `workers.dev` kalır.** `workers.dev` yedek giriştir. Tünel boşta çalışır; DNS kaydı eski hâline getirilince bağlantı yeniden ondan geçer. Kaldırılmaları kullanıcıya ayrıca sorulur.

## Seçilmeyenler

- **Engeli kalktığı bildirilen öteki ad:** orada başka bir uygulama çalışıyor, `/healthz` onun sayfasını döndürüyor. Tahtaların yeni sürüm alması gerekirdi.
- **Yeni bir alt ad:** MEB'de engelli.

## Sonuçlar

- Yanıt süresi tahtadan ölçüldü: tünelde ortalama 0,34 saniye, doğrudan yolda 0,23 saniye.
- Cloudflare'in saldırı koruması bu adın önünden kalkar; sunucu kendi hız sınırlarına ve nginx'e dayanır.
- Yedek giriş de istekleri aynı ada ilettiği için nginx durursa iki yol birlikte kesilir. O durumda DNS kaydı tünele çevrilir.
- MEB adı yeniden engellerse tahtalar kendiliğinden `workers.dev`'e geçer. Ad tahtada kapatılarak denendi: tahta yedekten komutlara yanıt verdi, ad açılınca kendiliğinden döndü.
- Gizlilik ve bütünlük değişmez: TLS'e değil Ed25519 imzalarına dayanılır (ADR 0006 madde 3 ve 6).
