# ADR 0007: Sunucu açık anahtarı paketle gelir

- Durum: Kabul edildi (kullanıcı kararı 2026-10-17, denetim 2026-10-17-03 D4)
- Tarih: 2026-10-17

## Bağlam

MEB proxy'si TLS'i açabilir (ADR 0006). İlk kayıt yanıtından gelen bir sunucu açık anahtarını kontrol etmeden güven kaydı olarak saklamak, araya giren tarafın kendi anahtarını yerleştirmesine izin verir. Sonraki yanıt imzaları bu yanlış anahtara bağlanmış olur. Öğretmenden anahtar girmesi veya bir dosya düzenlemesi istenemez.

## Karar

1. Güvenilen Ed25519 **açık** anahtarı `packaging/server-pubkey.txt` dosyasından paketle gelir. Dosyada yorumlar ve tek kanonik base64url (padding yok) 32 baytlık anahtar bulunur. Açık anahtar gizli değildir ve commit edilir; özel anahtar pakete/repoya girmez.
2. `.deb` üretimi bu dosyayı doğrular ve `TP_SERVER_PUBKEY` değerini `/etc/tahtapilot/board.env` içine otomatik yerleştirir. Eksik, boş veya geçersiz dosyada paket üretimi başarısız olur. Mevcut Tauri paketleme kancası ve saha üretim betiği bu kontrolü kullanır; son ürünün Adım 1.12 paketlemesi de aynı hazırlayıcıyı kullanmalıdır.
3. Tahta hizmeti `TP_SERVER_PUBKEY` olmadan çalışmaz. Kanonik olmayan/yanlış boyutlu değer yapılandırma hatasıdır; `TP_DEV` bu kuralı gevşetmez. `Enroll` doğrudan çağrıldığında da aynı kontrol ağ/disk işlemlerinden önce yapılır.
4. Kayıt yanıtındaki `serverPublicKey`, paketle gelen anahtarın **ham 32 baytıyla sabit zamanlı** karşılaştırılır. Eşit değilse kayıt reddedilir ve `server_key.json` yazılmaz. Mevcut yerel kayıt yeniden açılışta da aynı anahtarla eşleşmelidir; dosyadaki değer yeni güven kaynağı değildir.
5. Uyuşmazlık otomatik yeniden kayıt, eski kaydı silme veya yeni anahtarı benimseme başlatmaz. Anahtar değişimi geliştiricinin yönettiği ayrı bir dağıtım/migrasyon işidir; öğretmene ayar işi bırakılmaz.
6. Doğrulanmış Adım 0.2 sunucusu hazır olduğunda geliştirici gerçek **açık** anahtarı yetkili, yalnız okunur kanaldan alır ve paket girdisini günceller (AGENTS §6.18). O zamana kadar dosya ve üretilen ortam dosyası **GELİŞTİRME** uyarısı taşır. Geliştirme anahtarı gerçek sunucu kimliği veya üretime hazır dağıtım sayılmaz.
7. TLS güveni sistem deposunda kalır. Sertifika pinning, özel CA veya doğrulamayı kapatma eklenmez. Bu karar uygulama imza anahtarının güven kaynağını belirler; TLS politikasını değiştirmez.

## Sonuçlar

- Sunucu açık anahtarı ilk ağ yanıtından öğrenilmez; yanıt yalnız önceden dağıtılmış değerle eşleşirse kaydedilir.
- Kanonik yerel kayıt ve doğru paket anahtarıyla çevrimdışı açılış korunur; aktivasyon kodu veya yeni kayıt isteği gerekmez.
- HTTP kayıt alanları değişmez. Yanıt imzalarının uygulanması Adım 1.4'tedir; bu karar kayıt yanıtına yeni bir imza/alan eklemez.
- Paketlemenin güvenilir geliştirici dağıtımı olması gerekir; kötü niyetle değiştirilmiş pakete karşı bu anahtar tek başına koruma sağlamaz.

## Değerlendirilen seçenekler

- İlk yanıtın anahtarını koşulsuz saklamak — MEB proxy'si anahtarı değiştirebilir.
- TLS sertifikasını sabitlemek/özel CA eklemek — ADR 0006 ve AGENTS §6.13 ile çelişir.
- Öğretmene anahtar kopyalatmak — tek uygulama/ayarsız saha standardını ihlal eder.
