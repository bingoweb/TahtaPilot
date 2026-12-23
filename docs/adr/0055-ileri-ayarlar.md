# ADR 0055: İleri ayarlar

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0025, ADR 0046, ADR 0053

## Bağlam

Kullanıcı, Tahta ekranı programından hem Windows hem Pardus tahtalarda daha
ileri ayarların yapılabilmesini istedi. Tahtanın kendi başına yaptıkları
(ekranın kararması, uyku, güç düğmesi, bildirimler) yalnız tahtanın başından
değiştirilebiliyordu; Windows tahtanın adı ve saati de öyleydi.

## Karar

1. “Ayarlar” alanına iki sistemde de aynı olan tek bir “İleri ayarlar” sayfası
   eklenir. Tahta bir ayarı bilmiyorsa değeri boş gelir ve satırı görünmez.
2. **Boşta kalınca ve güç düğmesi:** Pardus'ta oturumdaki hesabın Cinnamon
   ayarları, Windows'ta etkin güç planının prize takılı değerleri değişir.
   Uyku seçilmeden önce, uyuyan tahtaya uzaktan ulaşılamayacağı söylenir.
3. **USB bellekler (yalnız Pardus):** bir udev kuralı, takılan aygıtın
   depolama arayüzüne (sınıf 08) çekirdekte izin vermez. Klavye, fare ve ses
   etkilenmez. O anda takılı bellek, yarım kalan dosya olmasın diye
   çıkarılana ya da tahta yeniden başlayana kadar çalışır. USB diskten çalışan
   tahtada engel açılmaz: tahta bir daha başlayamazdı. Tahtalardaki USB ağ
   kartı, elektrik kesilince önce kurulum diski gibi görünebilir (0bda:8151);
   kural ona dokunmaz, yoksa tahtanın bağlantısı geri gelmezdi. Kural, paket
   kaldırılınca silinir.
4. Windows'ta USB kapatma sunulmaz: gerçek bir tahtada bellekle denenmedi.
5. **Güncelleme saatleri (yalnız Windows):** etkin saatler yazılır, Windows'un
   bunları kendiliğinden kaydırması kapatılır. Aralık en çok 18 saattir.
6. **Windows'ta ad ve saat:** ad en çok 15 karakterdir ve yeniden başlatınca
   geçerli olur. Saat eşitlemesi, `w32tm` çıktısının dile bağlı olmayan
   sayılarından okunur; komutun “başarılı” demesi yetmez, saatin gerçekten
   eşitlendiği aranır. Microsoft'un saat sunucusu okul ağında her zaman yanıt
   vermediği için yanına Cloudflare'in sunucusu eklenir; elle seçilmiş bir
   sunucuya ve etki alanına bağlı bir tahtanın saatine dokunulmaz. Windows'un saat dilimi adlarını tarayıcı tanımadığı
   için tahta, UTC farkını da gönderir.

## Sonuçlar

- Pardus'ta hesaba bağlı ayarlar her hesap için ayrı yapılır.
- USB engeli, sanal makinede çekirdeğin kendi USB yoluyla (sanal bellek ve
  klavye) denendi: bellek açılmadı, klavye çalıştı, izin verilince bellek
  çıkarılmadan geldi; yeniden başlatmadaki olaylar da yinelendi. Gerçek tahtada gerçek bellekle denenmedi.
- USB engeli, depolama arayüzünü gizleyen özel aygıtlara karşı bir güvenlik
  sınırı değildir; sınıftaki gündelik kullanım içindir.
