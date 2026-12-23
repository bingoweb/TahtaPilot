# ADR 0050: Windows tahtada dosya aktarımı oturum yardımcısından geçer

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0045, ADR 0046

## Bağlam

Bilgisayardaki program dosyaları SSH üzerinden kabuk betikleriyle taşır. Windows tahtada o kabuk yoktur; hizmetin içindeki SSH sunucusu komutu reddettiği için sürükleyip bırakma, gönderme ve indirme çalışmıyordu.

## Karar

1. **Betiğin ilk satırı ne istendiğini söyler** (`# tahtapilot-koy [klasör]`, `# tahtapilot-al`). Pardus'ta açıklama satırıdır; Windows hizmeti yalnız bu satırı okur, betiği çalıştırmaz.
2. **Dosyaları oturum yardımcısı okur ve yazar**, ekranın başındaki kullanıcının yetkisiyle. Hizmet (SYSTEM) yalnız baytları taşır: SYSTEM olarak dosya yazılmaz, bağlantı noktalarıyla yetki aşılamaz. Oturum yoksa aktarım yapılmaz.
3. **Yardımcının ikinci borusu kullanılır**; iki yöndeki akış uzunluk ve bayt parçalarıyla gider, çünkü boru tek yönlü kapatılamaz.
4. **Üstüne yazılmaz.** Gelenler önce gizli bir klasöre açılır, sonra boş bir adla yerine konur; akış yarım kalırsa hiçbir şey kalmaz.

## Sonuçlar

- Bilgisayardaki programın aktarım yolu iki sistemde aynıdır.
- Oturum açık değilken Windows tahtaya dosya gönderilemez.
