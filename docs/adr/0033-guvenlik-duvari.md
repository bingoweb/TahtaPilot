# ADR 0033: Güvenlik duvarı

- Tarih: 2026-12-19
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan "gerçek bir tam yönetim"i)
- Tamamladığı: ADR 0025 (yönetim ekranı), ADR 0030 (ağ ayarlarının kendiliğinden geri dönmesi)

## Bağlam

Tahtada hiçbir güvenlik duvarı açık değildi; `ufw` kurulu değil, `nftables` kurulu ama kullanılmıyordu. Okul ağındaki her aygıt, tahtada dışarıya açık duran programlara ulaşabiliyordu. Tahta uzaktan yönetildiği için yanlış bir kural, yönetimi de kesebilir.

## Karar

1. **Yalnız tahtaya gelen bağlantılar süzülür.** Tahtanın kendi başlattığı bağlantılar ve onların yanıtları hep geçer. Sunucu bağlantısı, uzaktan yönetim tüneli, güncellemeler ve yazıcılar bu yüzden etkilenmez.
2. **Kurallar kendi tablosunda durur** (`table inet tahtapilot`). Docker'ın ve başka programların tablolarına dokunulmaz, kural listesinin tamamı hiçbir zaman silinmez.
3. **Her zaman geçenler:** tahtanın kendi içi, Docker'ın iç ağları, ICMP, adres alma (UDP 68 ve 546) ile yazıcı ve aygıt bulma (UDP 5353). Geri kalan kapıları sahibi tek tek açar.
4. **Her değişiklik önce denenir.** Kurallar uygulanmadan önce systemd'ye 45 saniyelik bir geri alma görevi bırakılır. Bilgisayar yeni kurallar üzerinden hemen onay ister; tahta sunucusuna yeni bir bağlantı açabiliyorsa kurallar kalıcı olur. Onay gelmezse ya da sunucuya ulaşılamazsa önceki durum geri gelir. Kurallar ancak onaydan sonra diske yazıldığı için yeniden başlatma da eski duruma döndürür.
5. **Kalıcı kurallar `/etc/tahtapilot/duvar.nft` dosyasındadır.** `tahtapilot-duvar.service` onları açılışta, ağ gelmeden önce yükler. Dosya yoksa hizmet hiçbir şey yapmaz. Güvenlik duvarı kendiliğinden açılmaz.
6. **Paket kaldırılınca dosya, tablo ve hizmet birlikte gider.**

## Sonuçlar

- Docker'ın dışarıya açtığı kapılar bu süzgeçten geçmez; Docker onları kendi kurallarıyla yönlendirir. Sayfa bunu o kapıların yanında yazar.
- Yarıda kalan bir deneme (program o sırada durdurulursa) sonraki ayarda önce geri alınır. “Kapat” her zaman çalışır.
- Güvenlik duvarını tanımayan eski bir sürüme dönülürse kurallar ilk yeniden başlatmaya kadar yürürlükte kalır, sonra yüklenmez.
