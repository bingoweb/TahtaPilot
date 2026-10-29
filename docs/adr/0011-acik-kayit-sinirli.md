# ADR 0011: Gizli aktivasyon kodu olmadan sınırlı açık tahta kaydı

- Durum: Kabul edildi
- Tarih: 2026-10-29
- İlgili: ADR 0005 (sahip öğretmen, fiziksel onay), ADR 0009 (açık sürüm deposu)

## Bağlam
Sunucu yeni bir tahtayı yalnız `TP_ACTIVATION_CODE` doğruysa kaydeder. Kod tahtaya `board.env` ile ulaşmalıydı. Ancak üç şey bunu imkânsız kılıyor:
- Paketler artık herkese açık GitHub deposundan dağıtılıyor (ADR 0009). Pakete konan her kod da herkese açık olur.
- Paketlere gizli bilgi konması zaten yasak.
- Kurulum öğretmenden terminal ya da ayar istememeli (§6.19).

Derin denetim (2026-10-29) bu yüzden yeni kurulan bir tahtanın hiç kaydolamayacağını buldu.

## Karar
- Sunucuya iki kayıt kipi eklenir: `TP_ENROLLMENT_MODE=code` (bugünkü davranış) ve `open`. Üretim sunucusu `open` kullanır.
- `open` kipinde aktivasyon kodu karşılaştırılmaz. Yeni tahta yalnız şu sınırlar içinde kabul edilir:
  - toplam tahta sayısı `TP_MAX_BOARDS`'u (varsayılan 200) aşmamalı;
  - mevcut IP başına dakikada 5 deneme sınırı aynen kalır.
- Tahta paketi gizli olmayan `TP_ACTIVATION_CODE=open` değerini taşır.

## Sonuçlar
- Öğretmen paketi kurar ve tahta kendiliğinden kaydolur; ayar ya da kod girilmez.
- Kayıt sahte bir tahta açılmasına izin verir, ama bu tahta gerçek bir tahtayı kontrol edemez. Bir telefonun bir tahtayı kontrol etmesi için o tahtada QR okutulması ve tahtadan fiziksel onay verilmesi gerekir (ADR 0005).
- Kötüye kullanım yüzeyi:
  - tahta sayısını doldurarak yeni kayıtları engellemek;
  - spool'u kendi sahte tahtası için dosya aktarımına kullanmak.
  
  Bunlar şu önlemlerle sınırlanır: tahta sınırı, IP hız sınırı, spool'da tahta başına kota (Adım 2.2) ve yöneticinin tahtayı silebilmesi (Faz 4.3).
- `code` kipi kalır; daha sıkı bir dağıtım gerekirse geri açılabilir.

## Değerlendirilen seçenekler
- **Gizli kodu ayrı bir özel paketle dağıtmak:** Kullanıcı her tahtaya ikinci, gizli tutulması gereken bir dosya taşımak zorunda kalır; "tek tık" ilkesine aykırı.
- **Kodu herkese açık pakete koymak:** Kod herkese açık olur ve gizli olduğu yanılsaması yaratır; bu açık kayıtla aynı şeydir. Bunun yerine kural açıkça yazıldı.
- **Okulun MEB çıkış IP'siyle sınırlamak:** MEB çıkış adresleri paylaşımlı ve değişken olabilir; sahada ölçülmeden güvenilmez.
