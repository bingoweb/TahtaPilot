# ADR 0038: Yönetim ekranı mahzendeki bir terminaldir

- Tarih: 2026-12-20
- Durum: yerini ADR 0039 aldı (sahibin isteği: "tamamen hacker felsefesi ve gotik ürkütücü bir arayüz")
- Değiştirdiği: ADR 0037'nin 2. maddesi (renkler), 3. maddesindeki başlık yazısı ve düz köşeler; çizgiler, ağaç gezinti ve Iosevka kaldı

## Bağlam

ADR 0037'nin patlıcan moru ve fosforlu yeşili beğenilmedi. İstenen, baştan sona hacker ve gotik, ürkütücü bir ekrandı. Ekranı bir öğretmen her gün kullandığı için okunurluk ve uyarıların ayırt edilmesi korunmalıydı.

## Karar

1. **Siyah, kan, kemik.** Zemin simsiyahtır, yazılar kemik rengidir. Seçili olan ve dolu düğmeler kan kırmızısıdır; simgeler ve bağlantılar onun açık tonudur.
2. **Tehlike kırmızı bir yüzeydir.** Kırmızı artık süs rengi de olduğu için hata yalnız renkle anlatılmaz: en parlak kırmızı zemin üstünde siyah yazıyla, simgesi ve sözüyle durur. Kayıt ve olay listelerinde olağan satırların simgesi kemik rengidir. İyi olan yosun yeşili, bekleyen mum sarısıdır.
3. **Başlıklar gotiktir.** Marka ve sayfa adları noktalardan oluşan Jacquard 24 ile, yalnız 43 pikselde yazılır. Sayılar, düğmeler ve sorular okunsun diye Iosevka'da kalır. Yazı tipi SIL Open Font License ile dağıtılır; Departure Mono çıktı.
4. **Köşeler ısırılmıştır.** Bölümlerin, düğmelerin ve pencerelerin köşeleri içe oyuktur (`corner-shape: scoop`); desteklemeyen motorda düz kalır. `src/paint.rs` düğmelerde aynısını çizer.
5. **İmza bir gözdür.** Sol altta harflerden oluşan göz, bağlıyken fareyi izler ve ara sıra kırpar; bağlantı kopunca kapanır. Altındaki söz aynı bilgiyi verir. Bağlantı kopunca son görüntünün harfleri de aşağı akar. Üst çizgiden kan damlar, yalnız sayfa açılırken hareket eder.
6. **Haç ve dinî simge kullanılmaz.**

## Sonuçlar

- "Hareketi azalt" açıkken göz kıpırdamaz, damlalar durur.
- Göz 860 pikselden alçak pencerede gizlenir; yerini sayfa listesi alır.
- Telefon, laboratuvar ve tahta eski resmî görünüşlerini korur (ADR 0022).
