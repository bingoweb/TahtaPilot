# ADR 0052: Eşleştirme penceresini TahtaPilot çizer; davet 5 dakika geçerlidir

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0005, ADR 0020 §6, ADR 0022

## Bağlam

Kullanıcı, karekod okutulduktan sonraki şifre adımının kararsız olduğunu bildirdi: telefon zaman aşımı veriyor ya da tahta kodu göstermiyor. İncelemede:

- Davet 60 saniye geçerliydi ve telefon daveti ancak öğretmen ad yazıp dokununca kullanıyordu; tahta 50 saniyede bir yeni davet isteyince öncekiler de siliniyordu.
- Karekod tahtanın varsayılan resim görüntüleyicisinde açılıyordu. Bazı tahtalarda bu Gwenview'dir: pencere bulunup kapatılamıyor ve yeni karekodu gösterip göstermediği bilinmiyordu.
- Kod yalnız köşede bir bildirimdi; başka bildirimlerin ya da pencerenin arkasında kalabiliyordu. Masaüstü yardımcısı o anda bağlı değilse hizmet kodu sessizce atıyordu.
- Ölü bir hatta açık kalan poll 130 saniye bekleyebiliyordu.
- Telefon, tek bir ağ aksamasında eşleşmeyi bitiriyor; daha önce bir tahtaya bağlanmış telefon yeni karekodu hiç kullanmıyordu.

## Karar

1. **Davet 5 dakika geçerlidir**; yeni davet süresi geçmemiş eskisini silmez, ama bir telefon onaylanınca kullanılmamış davetlerin hepsi silinir. Aynı telefon aynı davetle yeniden sorarsa aynı eşleştirme döner. Süresi geçmiş bir eşleşmenin kodu, tahta sonradan bağlansa bile gösterilmez.
2. **Karekod ve dört haneli kod TahtaPilot'un kendi X11 penceresinde gösterilir** (`pairing_window.rs`). Sayfalar HTML'den bir kez PNG'ye çizilir; rakamlar bir rakam atlasından yerleştirilir, yazı tipi kitaplığı gerekmez. Bildirim de kalır: telefonun adı oradadır.
3. **Tahta kodu gösterdiğini bildirir** (`POST /v1/board/pairing/shown`); telefon "Kod tahtaya gönderiliyor / tahtada görünüyor" der, gecikirse ne yapılacağını söyler.
4. **Hizmet bekleyen kodu**, sonradan bağlanan yardımcıya yeniden iletir; tahta poll'u en çok 25 saniye bekletir ve 45 saniyede cevapsız hattı bırakır.
5. **Telefon** ağ aksamasında beklemeye devam eder, istekleri 15 saniyede keser, yeniden yüklenince koda döner ve bağlı olsa da okuttuğu yeni karekodu kullanır (D68).

## Sonuçlar

- Kod yine yalnız karekodu okutan telefonun isteğiyle ve tahtanın ekranında görünür; karekodda ya da telefonda kod yoktur. Davetin uzaması, ekranı gören birinin davet kullanma süresini 5 dakikaya çıkarır; yine de eşleşme için tahtadaki kodu görmek gerekir.
- Windows tahtalarda masaüstü yardımcısı olmadığından telefonla eşleştirme hâlâ yoktur.
