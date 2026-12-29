# ADR 0040 — Kapalı tahtayı uzaktan açma

- Tarih: 2026-12-20
- Durum: Kabul edildi; tam kapalı tahta USB ağ kartından uyanmıyor, kapatmak yerine uyutulur (ADR 0061)
- Karar veren: Sahibi ("uzaktan wakeonlan ile tahtayı açma özelliği de ekleyelim")

## Sorun

Kapalı tahta internetten hiçbir şey duymaz. Ağ kartı yalnız kendi yerel ağında yayımlanan "sihirli paketi" (Wake-on-LAN) tanır. Okul ağına dışarıdan bağlantı da açılamaz.

## Karar

1. Paketi, aynı okulda açık duran başka bir TahtaPilot tahtası gönderir. Bilgisayardaki program o tahtaya her zamanki SSH tünelinden ulaşır; sunucuya yeni bir iş düşmez, yeni bir kapı açılmaz.
2. Her tahta, programa bağlanınca kablolu ağ kartlarını söyler (`wake.ready`) ve kartlarını paketi dinlemeye ayarlar. Adresler bilgisayarda `tahtalar.json` içinde, tahtanın kaydında (`cards`) durur; çünkü gerektiğinde tahta kapalıdır.
3. Ayar yeniden başlatmada kaybolur. Paketteki udev kuralı (`90-tahtapilot-uyandirma.rules`) her açılışta `ethtool -s <kart> wol g` ile yeniden verir. NetworkManager'a dokunulmaz: onun ayarı bağlantı başınadır ve kablosu takılı olmayan karta işlemez.
4. "Tahtayı aç" düğmesi "Tahtalar" penceresindedir; tahta çevrimdışıysa ve kart bilgisi kayıtlıysa görünür. İstek listedeki bütün açık tahtalardan ve bilgisayarın kendisinden gönderilir. Hangi tahtaların aynı ağda olduğu sorulmaz: yanlış ağa giden paket kimseyi uyandırmaz.
5. Paketin yanıtı yoktur. Program en çok üç dakika tahtanın sunucuya bağlanmasını bekler ve ancak o zaman "açıldı" der.

## Ölçüm (sahibinin tahtası, 2026-12-20)

| Kart | Kablo | Destek |
|---|---|---|
| Tahtanın kendi girişi, RTL8168h (`enp1s0`) | takılı değil | var, kapalıydı |
| USB ağ dönüştürücüsü, RTL8152 | takılı, ağ buradan geliyor | kart destekliyor; tahta kapalıyken USB'ye elektrik gelip gelmediği bilinmiyor |

Tahtanın ACPI tablosunda USB denetleyicisi (XHCI) için en derin uyanma durumu S4'tür; tam kapalı (S5) tahtanın USB dönüştürücüden uyanması beklenmez. Kendi girişine kablo almak için tahtayı duvardan sökmek gerekir (sahibi, 2026-12-20). Bu tahta için aday yol, kapatmak yerine uyutmaktır (S3): denetleyici, çoklayıcı ve dönüştürücü uyandırmayı destekliyor. Yedek yol, tahtanın saatinin (RTC, S4'e kadar) belirli saatte uyandırmasıdır. İkisi de denenmedi; "Uyut" düğmesi ancak deneme başarılı olursa eklenir.

Kural ve `wake.ready` iki kartta, `wake.send` bağlı ağda denendi; üç paket ağa çıktı. BIOS'un (Insyde 103) ayarı işletim sisteminden okunamıyor: kesin yanıtı yalnız kapalı bir tahtayla yapılan deneme verir. Deneme için aynı ağda ikinci bir açık tahta gerekir.

## Sonuçlar

- Okuldaki bütün tahtalar kapalıysa hiçbiri açılamaz; en az biri açık kalmalıdır.
- Okul ağı tahtaları birbirinden ayırıyorsa paket ulaşmaz.
- Fişi çekilen ya da elektriği kesilen tahta uyanmaz.
- `ethtool` ve `etherwake` pakete "Recommends" olarak girer. `etherwake` paketi doğrudan kabloya yazar; kendi UDP soketimiz, yalnız göndermek için bile, tahtada bir kapı açardı (AGENTS §6).
