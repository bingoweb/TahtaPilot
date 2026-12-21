# ADR 0042 — Windows hizmetinde sistem proxy desteği

- Tarih: 2026-12-21
- Durum: Kabul edildi; Claude kotası doluyken kullanıcının verdiği devralma yetkisiyle
- Dayanak: ADR 0006, ADR 0041; kullanıcının bu sohbette Windows bağlantı yollarını ilk öncelik yapması

## Sorun

Windows paketi Pardus ile aynı üç adresi taşır ve aynı uç nokta seçicisini kullanır. Buna rağmen `cargo tree`, Windows hizmetindeki reqwest 0.13.5 için yalnız `__rustls,__tls,rustls-no-provider,stream` özelliklerini gösterir. Çalışma alanında varsayılan özellikler kapalıdır. Reqwest'in Windows sistem proxy ayarlarını okuyan `system-proxy` varsayılan özelliği bu nedenle derlemeye girmemiştir.

Bu eksiklik proxy gereken bir ağda etkili olabilir. Okul ağındaki kaydolmama nedeninin bu olduğu kanıtlanmış değildir; LocalSystem hesabının gördüğü ayarlar etkileşimli kullanıcının ayarlarıyla aynı sayılmaz.

## Karar

Yalnız `cfg(windows)` altında reqwest'in mevcut `system-proxy` özelliği etkinleştirilir. Özelliğin gerektirdiği geçişli bağımlılıklar mevcut reqwest sürümü üzerinden Cargo tarafından çözümlenir ve kilit dosyasında sabitlenir. Yeni bir proxy uygulaması ya da servis eklenmez.

Pardus bağımlılık özellikleri ve kodu değişmez. Üç sunucu adresi ve sıraları, TLS sertifika doğrulaması, sabit sunucu anahtarı, uygulama imzaları, yönlendirme yasağı ve zaman aşımı sınırları korunur. Proxy kimlik bilgisi eklenmez; kullanıcının veya sistemin proxy ayarı değiştirilmez. WinHTTP/PAC ve okul sertifikalarının gerçek LocalSystem oturumundaki davranışı doğrulanmış sayılmaz.

Cargo'nun eklediği sürümler: Windows için windows-registry, windows-link, windows-result ve windows-strings 0.101.0; aynı üst bağımlılığın macOS hedef metaverisi için system-configuration 0.8.0 ve system-configuration-sys 0.6.0. Bunlar yalnız ilgili hedefte derlenir. Mevcut paketlerin sürümü yükseltilmedi; eski windows-result/windows-strings sürümleri gereken yerlerde korundu.

## Doğrulama

Önce özellik grafiğinde `system-proxy` yokluğu hata olarak gösterilir; değişiklikten sonra Windows grafiğinde bulunduğu, Linux grafiğinin değişmediği doğrulanır. Mevcut Windows uç nokta testleri, hizmet testleri, tam kapı ve yayın CI sonucu izlenir. Windows paketinin dört yayın dosyası denetlenir. Gerçek okul ağı kabulü açık kalır.
