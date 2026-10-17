# TahtaPilot ağ ölçümü — 5 adım

Pardus ETAP 23, 64 bit x86 tahta için. Öğretmenin normal oturumunda çalıştırılır.

Başlamadan önce proje sorumlusundan yayımlanmış **Tunnel adresini** ve **workers.dev adresini** al (Adım 0.2 ve 0.3). Aşağıdaki örnek adresler gerçek adreslerle değiştirilmelidir. Ölçüm sırasında tahta kendi MEB internetini kullanır.

1. **USB'den kopyala.** Ev klasöründe `TahtaPilot-Ag-Testi` adlı bir klasör oluştur. USB'deki `tp-netprobe`, `tp-netprobe.sha256` ve bu kartı o klasöre kopyala.

2. **Dosyayı doğrula.** Terminali açıp şu komutları çalıştır:

   ```sh
   cd "$HOME/TahtaPilot-Ag-Testi"
   sha256sum -c tp-netprobe.sha256
   ```

   `tp-netprobe` için `OK` / `TAMAM` sonucu gelmelidir. Doğrulama başarısızsa dosyaları USB'den yeniden kopyala; doğrulanmadan devam etme.

3. **Çalıştırma izni ver.** Aynı terminalde:

   ```sh
   chmod +x ./tp-netprobe
   ```

4. **Ölçümü başlat.** Örnek adresleri aldığın gerçek HTTPS adresleriyle değiştir; önce Tunnel, sonra workers.dev adresi gelsin:

   ```sh
   ./tp-netprobe -urls "https://tahta.example.org,https://ornek.workers.dev" > rapor.md
   ```

   İmleç geri gelene kadar bekle. Sonuçlar ekrana değil `rapor.md` dosyasına yazılır. İki adresin 10, 25, 55 ve 90 saniyelik denemeleri yaklaşık 6 dakika sürer; ağ hataları süreyi uzatabilir. İşlem kesilirse aynı komutu baştan çalıştır.

5. **Raporu geri getir.** `rapor.md` dosyasını USB'ye kopyala; ölçüm tarihi ve tahta modeliyle birlikte proje sorumlusuna ver. İçerik `tools/etap-spike/RESULTS.md` → **A. Ağ** bölümüne eklenir. Raporda başarısız ölçüm varsa onu da ilet. `/healthz` ve 25 saniyelik long-poll sonuçları sahada değerlendirilmeden ağ ayarları ve uç nokta sırası değiştirilmez.
