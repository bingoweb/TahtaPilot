# ADR 0051: Windows tahtada programlar winget ile, sabit bir listeden kurulur

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0045

## Bağlam

Pardus tahtalarda yeni program, Pardus'un mağazasından apt ile kurulur. Windows tahtada bunun karşılığı Windows'un kendi program kurucusu winget'tir. Hizmet SYSTEM olarak çalışır; uzaktan gelen her kimliği kurmak, depodaki herhangi bir kurulum programını SYSTEM yetkisiyle çalıştırmak olurdu.

## Karar

1. **Kurulacak programlar hizmetin içindeki sabit listedir.** Listede olmayan kimlik reddedilir; her biri tüm kullanıcılar için kurulumu olan bilinen bir programdır. Depo yalnız `winget` topluluk deposudur; indirilen dosyanın özeti winget'e doğrulatılır.
2. **Kaldırma, winget'in o depodan tanıdığı kurulu programlar içindir.** Kimliği `Microsoft.` ile başlayanlar Windows'un kendi parçaları sayılır ve kaldırılmaz. Kaldırmadan önce programın kurulu olduğu yeniden sorulur.
3. **Aynı anda tek iş** yürür ve bağlantı kapansa da sürer; durumu tahtanın durum bilgisinde söylenir. Kurma bir saatte, kaldırma yirmi dakikada bitmezse başlattığı her şeyle birlikte sonlandırılır.
4. Kurucu kabuk üzerinden çağrılmaz; kimlik harf, rakam ve `+ . - _` dışında bir şey taşıyamaz ve harf ya da rakamla başlar.

## Sonuçlar

- İş sürerken (winget çalışırken) akşam kapanması ve kendiliğinden güncelleme bekler.
- Listeye program eklemek yeni bir sürüm ister.
- Yalnız tek kullanıcı için kurulmuş programlar (hizmetin göremediği kurulumlar) listede kurulu görünmez.
- Programın lisans koşulları, kurma onayıyla birlikte kabul edilmiş olur; onay penceresi bunu söyler.
