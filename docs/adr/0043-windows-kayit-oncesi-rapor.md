# ADR 0043 — Windows kayıt öncesi hata bildirimi

- Tarih: 2026-12-21
- Durum: Kabul edildi; Claude kotası doluyken kullanıcının devralma yetkisiyle, W.10b kapsamında.

Windows hizmeti sunucuya kaydolmadan durduğunda kimlik doğrulamalı laboratuvar komutları hata nedenini okuyamıyor. İndirme sayısı hizmetin çalıştığını kanıtlamıyor. Eksik veya okunamayan varsayılan board.env için paket içindeki mevcut üç sunucu adresi ve mevcut açık anahtar kullanılır; dosya, kimlik ve kayıt makbuzu değiştirilmez. Açıkça belirtilen TP_ENV_FILE ve hatalı okunabilir ayarlar hata olmaya devam eder.

POST /v1/board-report yalnızca hata raporu kabul eder. Kayıt, komut veya yetkilendirme sağlamaz; bildirilen her kayıt güvenilmezdir. Gövde en çok 1024 bayt, okuma süresi 5 saniye, eşzamanlı kabul sayısı 8, bağımsız istemci sınırı dakikada 10 istektir. Mevcut sınırlayıcının 4096 istemci sınırı korunur. Bilinmeyen alanlar reddedilir. Yalnızca windows platformu, doğrulanan sürüm, sabit aşama/hata kodları ve dosyaların varlığına ilişkin boole değerleri kabul edilir. Ham hata, günlük, yol, kullanıcı adı, anahtar, kimlik, parola veya öğrenci verisi gönderilmez.

Sunucu en çok 256 raporu bellekte, en çok 24 saat tutar; süreç yeniden başladığında kayıtlar kaybolur. Sunucunun kabul zamanı eklenir. GET /v1/lab/board-reports mevcut laboratuvar belirteciyle korunur ve trusted:false döndürür. Hiçbir rapor boards veritabanını değiştirmez.

Windows göndericisi hata kodu başına süreçte bir kez, mevcut üç üretim adresini sırayla dener. Her istek en çok 2 saniyedir; yönlendirme izlenmez. Hata iletisi hiçbir zaman serileştirilmez. Geliştirme ve birim testleri üretime rapor göndermez. Ağ erişimi yoksa rapor da ulaşamaz; başarı veya rapor yokluğu kurulum kanıtı sayılmaz. TLS, imza, kayıt ve erişim kontrolleri değişmez. LocalSystem kullanıcı profiliyle aynı proxy/kök sertifika ortamını kullanmayabilir; kullanıcı proxy ayarları kopyalanmaz, güven deposu değiştirilmez.
