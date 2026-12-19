# ADR 0034: Tarayıcı kuralları

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan tam yönetimi)
- Tamamladığı: ADR 0025 (yönetim ekranı)

## Bağlam

Tahtayı birçok öğretmen ve öğrenci aynı hesapla kullanıyor. Açık unutulan hesaplar, derste açılmaması gereken siteler ve her derste yeniden yazılan adresler tek tek tarayıcıdan düzeltilemiyor. Chrome ve Firefox, bilgisayarın yöneticisinin koyduğu kural dosyalarını okuyor.

## Karar

1. **Tarayıcıların kendi kuralları kullanılır**; vekil sunucu, DNS süzgeci ya da `hosts` dosyası kullanılmaz. Ağ ayarlarına dokunulmadığı için uzaktan yönetim bundan etkilenmez.
2. **Chrome ve Chromium** için kendi dosyamız yazılır: `policies/managed/tahtapilot.json`. O klasördeki başka dosyalara dokunulmaz.
3. **Firefox** için `/etc/firefox/policies/policies.json` yazılır. Firefox bu dosya varken paketin dosyasını okumaz; bu yüzden paketteki MEB sertifikaları içine alınır. Paketin öteki kuralları alınmaz; ETA Kısıt kendi geçici kurallarını oraya yazar. Paketin dosyası okunamıyorsa hiçbir şey yazılmaz. Dosyayı başka biri koymuşsa üzerine yazılmaz ve silinmez; bizim yazdığımız, seçimlerin yanına not edilir.
4. **Seçimler `/etc/tahtapilot/tarayici.json` dosyasında durur.** Hiç seçim kalmayınca bütün dosyalar silinir. Paket kaldırılınca da silinirler.
5. **Kapanınca temizlik parolaları silmez**, yalnız yenisinin kaydedilmesini durdurur. Temizlik Chrome'un kendi hesabını açık bıraktığı için Chrome'a girişe izin verilmez (`BrowserSignin`).
6. **Yarım kalan değişiklik geri alınır.** Dosyalardan biri yazılamazsa önceki kurallar yeniden yazılır; ekran tarayıcıların bildiğini gösterir. Geçici dosya, Chrome'un okuduğu klasörün dışında tutulur.

## Sonuçlar

- Kural yalnız tarayıcıyı bağlar; başka bir program ya da ağ ayarı engellenmez.
- Pardus'un ETA Kısıt programı Firefox'un paket dosyasını değiştirir. Bizim dosyamız varken onun Firefox'a yazdığı kural okunmaz; siteleri asıl engelleyen DNS süzgeci çalışmayı sürdürür. ETA Kısıt açıkken sayfa bunu yazar.
- Chrome yalnız kendi penceresi kapatılınca temizler. Tahta Chrome açıkken kapatılırsa ya da Chrome çökerse o sefer temizlik yapılmaz (tahtada ölçüldü).
- Paketteki sertifika listesi bir güncellemeyle değişirse yeni hâli, bir sonraki kayıtta alınır.
