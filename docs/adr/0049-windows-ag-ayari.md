# ADR 0049: Windows tahtada ağ adresi, kendiliğinden geri dönüşlü

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0046, ADR 0048

## Bağlam

Windows tahtalarda da ağ ayarı uzaktan değiştirilebilsin isteniyor. Tahtaya elle erişim yok; tahtaya giden tek yol değiştirilen ağdır.

## Karar

1. **Kapsam kablolu bağlantının adresidir** (kendiliğinden ya da sabit IPv4, ağ geçidi, DNS). Wi-Fi ağına katılma, unutma ve kablosuzu kapatma şimdilik yok; sayfada düğmeleri görünmez.
2. **Her değişiklik denemedir.** ADR 0048'deki geri dönüş düzeni kullanılır: eski ayarı kuran betik ve SYSTEM görevi önce kaydedilir, 90 saniyede onay gelmezse ayar geri döner; yeniden başlatmada da döner.
3. **Onay yeni bir bağlantı ister.** `net.keep` gelince hizmet sunuculardan birine yeni bir bağlantıyla ulaşmayı dener.
4. **Betiğe yalnız sayılar girer.** Kart GUID'i ve adresler ayrıştırılıp yeniden yazılır; sayfadan gelen metin betiğe konmaz.
5. **Bağlantı denetimi** Pardus ile aynı adımları ölçer: ağ geçidi, ad çözme, eba.gov.tr, TahtaPilot sunucuları ve hız.

## Sonuçlar

- Sayfa Pardus ile aynıdır.
- Ayar `netsh` ile yazılır: çalışan ve kalıcı ayar tek adımda değişir. Geri dönüş elle verilmiş bütün adresleri geri koyar.
- Hizmet açılışında yanıt bekleyen bir deneme bulursa hemen geri alır.
- **Ayar değiştirme gerçek bir tahtada denenene kadar sayfada görünmez** (`net.set`, `net.keep`, `net.back` `can` listesinde yok): yanlış bir ayar yalnız tahtanın başında düzeltilebilir.
- O denemede bakılacaklar: kendiliğinden→sabit (aynı adres), sabit→sabit, onay, geri dönüş, süre dolması, deneme sırasında yeniden başlatma ve kendiliğinden adrese dönünce eski ağ geçidinin kalmaması.
