# ADR 0017 — Belge kamerası: telefon kamerasından tahtaya canlı görüntü

- Durum: Kabul edildi (kullanıcı seçimi, 2026-12-14: "Belge kamerası")
- Genişlettiği: ADR 0004 (tahta yalnız kendisi bağlanır), ADR 0005 (kira), docs/PROTOCOL.md

## Bağlam
Öğretmen defteri, kitabı ya da bir deneyi sınıfa yakından göstermek istiyor. Bugün bunun tek yolu fotoğraf çekip göndermek; her kare için seçme, yükleme ve açma adımı var. Telefonun kamerası canlı olarak tahtaya akarsa bu iş tek dokunuşla olur.

Kısıtlar: tahta MEB ağındadır ve sunucuya yalnız kendisi bağlanır (gelen bağlantı yok); telefon mobil veri kullanır; bir zarf en çok 8 KiB, telefonun WebSocket'i en çok 16 KiB metin mesajı alır. Kareler bu yollara sığmaz.

## Karar
1. **Sahne.** Yeni sahne `{ kind: "camera" }`. Telefon `camera.start` ile açar, `camera.stop` ile kapatır (sahne `idle` olur). Kamera açıkken başka bir içerik açılırsa kamera kendiliğinden biter.
2. **Telefon → sunucu.** Telefon kirayı tutan cihazdır; WebSocket'ten `{"t":"camera"}` ister, sunucu `{"t":"camera-ticket","url":"/v1/camera/<bilet>"}` döner (yükleme biletiyle aynı desen). Telefon kareleri `PUT /v1/camera/<bilet>` ile gönderir: `image/jpeg`, uzun kenar en çok 1280 px, en çok 512 KiB. Bir kare bitmeden sonrakini göndermez (doğal hız sınırı), saniyede en çok 5 kare. Bilet kira bitince ya da 60 saniye kare gelmeyince geçersizdir.
3. **Sunucu yalnız son kareyi tutar.** Tahta başına bellekte tek kare ve bir sıra numarası; diske, veritabanına, günlüğe kare yazılmaz. Sunucu yeniden başlarsa kare kaybolur, telefon yeni bilet ister.
4. **Sunucu → tahta.** Tahta servisi, sahne kamera iken imzalı `GET /v1/board/camera?after=<sıra>` ile bekler (en çok 25 saniye); daha yeni kare varsa gövdesi JPEG, başlığında sıra numarası olan imzalı yanıt alır. İmza ve saat kuralları long-poll ile aynıdır.
5. **Tahtada gösterim.** Servis kareyi kasaya `camera` + 16 haneli sıra numarası adıyla (22 karakter, geçerli bir malzeme kimliği) `.jpg` olarak yazar, en yeni ikisi dışındakileri siler ve sahneye IPC ile bildirir; sahne kareyi resimlerle aynı yoldan (`vault_lookup`) gösterir. Kamera bitince bütün kamera dosyaları silinir.

## Sonuçlar
- Görüntü öğretmenin kendi içeriğidir ve hiçbir yerde saklanmaz; öğrenci görüntüsü kameraya girebilir, bu yüzden kalıcı kayıt yoktur.
- Akıcılık okul ağına bağlıdır; hedef, karenin telefondan tahtaya 1 saniyede ulaşmasıdır. Saha ölçümü laboratuvardan yapılır.
- Kamera iznini telefonun tarayıcısı ister; bu, öğretmenden ayar istemek sayılmaz (izin penceresi bir kez çıkar).
