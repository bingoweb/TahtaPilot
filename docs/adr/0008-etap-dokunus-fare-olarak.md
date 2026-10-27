# ADR 0008: ETAP tahtasında fare olarak iletilen dokunuşun saha kabulü

- Durum: Kabul edildi
- Tarih: 2026-10-27

## Bağlam
Saha kuralı (ROADMAP Adım 0.8, `tools/etap-spike/README.md`) fareyle üretilmiş olayların dokunmatik kabulü sayılmamasını ister; amaç, testin masaüstünde fareyle "geçirilmesini" önlemektir. Pilot okuldaki gerçek tahtada (Decenta `S24-RPLP-OPSC28-C`, Pardus ETAP 23.4, X11, WebKitGTK 2.50.4) 2026-10-26 ve 2026-10-27 oturumlarında parmakla yapılan dokunuşlar WebKit'e `pointerType=mouse` olarak geldi. Olaylar `isTrusted=true`, sahne üstte ve görünür, alttaki pencereye geçiş çalıştı, tutamaç 5 sn'de kapandı ve kullanıcı görsel gözlemi `good` seçti. Bu donanım/oturum zinciri dokunuşu fare olayına çeviriyor; kural olduğu gibi kalırsa bu tahtada pencere testi hiçbir zaman geçemez.

## Karar
Kullanıcı kararıyla (2026-10-27): **Decenta `S24-RPLP-OPSC28-C` / ETAP 23.x** tahtasında pencere ve dokunmatik testi, şu kanıtların **hepsi** aynı raporda varsa kabul edilir: sahneye ve alttaki pencereye ulaşan olaylar `trusted=true` (`pointer=mouse` olabilir), sahne görünür ve üstte, tutamaç kapanışı geçti, fiziksel gözlem `good`. Uygulamanın `physical_confirmation_needed` uyarısı bu model için bu ADR'ye göre değerlendirilir. Başka bir tahta modelinde aynı durum çıkarsa o model için kullanıcı ayrıca karar verir; eksik veya sahte kanıt (`trusted=false`, gözlem yok/kötü, pencere kanıtı eksik) hâlâ kabul edilmez.

## Sonuçlar
- Kapı 0'ın pencere ölçütü bu tahtada değerlendirilebilir hale gelir.
- Ürün, ETAP'ta dokunuşları fare olayı olarak alacağını varsaymalıdır: dokunma hedefleri ve etkileşimler `pointerType`'a bağlı olmamalı; çoklu dokunma (pinch vb.) bu zincirde beklenmemelidir.
- Masaüstünde fareyle yapılan sahte geçişi uygulama kendisi ayıramaz; ayrım fiziksel gözlem ve tahta modeli kaydına dayanır. Bu risk kabul edildi.
- Saha uygulamasının kodu değişmedi; rapor yine `physical_confirmation_needed` yazar, değerlendirme bu ADR'ye göre yapılır.

## Değerlendirilen seçenekler
- Ham XInput aygıt türünü ölçmek — daha güçlü kanıt, ama yeni saha oturumu ve Rust/X11 kodu gerektirir; kullanıcı mevcut kanıtı yeterli buldu.
- Kuralı tümden kaldırmak — masaüstünde fareyle sahte geçişi açar; reddedildi.
