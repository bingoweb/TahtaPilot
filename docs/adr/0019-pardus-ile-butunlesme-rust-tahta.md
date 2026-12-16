# ADR 0019 — Pardus ile tam bütünleşme; tahta tarafı Rust

- Durum: Kabul edildi (kullanıcı kararları, 2026-12-14: "pardus ile tamamen entegre olmasını istiyorum … tahtapilot birnevi pardus yönetimi uzaktan yönetim gibi bir şey olmalı"; seçimler: "Tam uzaktan yönetim", "Pardus'un varsayılanı", "Tamamen kaldırılsın", "Bildirim ile", "Hepsi kaldırılsın", "Tahta tarafı tamamen Rust", "Tahtanın gerçek ekranı")
- Yerini aldığı: ADR 0002 (Tauri sahne kabuğu, PDF'in pdf.js ile kabukta açılması), ADR 0016 (tutamaç), ADR 0017 (belge kamerası), ADR 0018 (içerik üstüne çizim)
- Daralttığı: ADR 0001 (Go yalnız sunucuda kalır), ADR 0014 (laboratuvar kalır; ekran görüntüsünü yeni masaüstü ajanı alır)

## Bağlam
TahtaPilot bugün gönderilen dosyayı kendi tam ekran penceresinde (Tauri + WebKit, pdf.js) gösteriyor; dikkat, sayaç, karartma, QR ve onay kartı da kendi ekranları. Kullanıcı bunun yerine dosyaların Pardus'un kendi programlarında açılmasını, telefonun bu programları ve tahtanın masaüstünü uzaktan yönetmesini istiyor. ETAP 23 tahtada LibreOffice, OnlyOffice, VLC, Celluloid, Belge Görüntüleyici ve Firefox kurulu gelir; masaüstü Cinnamon, oturum X11.

## Karar
1. **Dosya Pardus'un varsayılan programında açılır.** Tahta, dosya türünün o tahtadaki varsayılan programını kullanır (`xdg-mime`/GIO); TahtaPilot'un kendi görüntüleyicisi kalmaz, Office dosyaları artık PDF'e çevrilmez.
2. **Telefon o programı yönetir:** sayfa, slayt, oynatma, yakınlaştırma, kapatma. Yol programa göre seçilir: medya için MPRIS (D-Bus), diğerleri için etkin pencereye XTEST ile tuş; bilinen programların tuş haritası tahtada tutulur.
3. **Telefon masaüstünü ve sistemi yönetir:** açık pencereler (listele, öne getir, kapat), ses, ekran kilidi, program başlatma (yalnız tahtada kurulu `.desktop` listesinden), kapatma ve yeniden başlatma (logind). Sistem eylemlerinin her biri telefonda ayrıca onaylanır. Rastgele komut çalıştırma yoktur.
4. **TahtaPilot tahtada hiçbir ekran çizmez.** Dikkat, sayaç, karartma/dondurma, QR görünümü, onay kartı, tutamaç ve son açılanlar kalkar. Sınıf araçları (seçici, takımlar, teneffüs, sesler, belge kamerası, çizim) ürün kapsamından çıkar.
5. **Eşleşme Pardus bildirimiyle olur.** QR, masaüstünün bildirim balonunda ve menüdeki "Telefonla bağlan" kısayolunda görünür; telefon, bildirimdeki 4 haneli kodla onaylanır.
6. **Telefon tahtanın gerçek ekranını görür:** her komuttan sonra yenilenen, istenince canlı akan küçük, sıkıştırılmış görüntü (mobil veri için kare başına yaklaşık 20 KB).
7. **Tahta tarafı tamamen Rust.** Go tahta hizmeti (`internal/board`, `cmd/tahtapilotd`, tahtadaki güncelleyici) ve Tauri/WebKit kabuğu Rust ile değişir. İki süreç kalır, güvenlik modeli aynıdır: sistem hizmeti (`tahtapilot` kullanıcısı; ağ, kasa, güncelleme, laboratuvar) ve oturumdaki masaüstü ajanı (öğretmenin X11/D-Bus oturumu); aralarında bugünkü Unix soketi ve eş kimliği denetimi. Sunucu, telefon uygulaması ve laboratuvar sayfası yerinde kalır.
8. **Geçiş sırası güvenliği önde tutar.** Önce gerçek tahtada ölçüm (5.1), sonra Rust iskeleti, protokol, hizmet, ajan, telefon, paket; **güncelleyici en son** taşınır ve Rust güncelleyici sahada kendini birkaç kez güncelleyene kadar Go güncelleyici yedek olarak pakette kalır.

## Sonuçlar
- Öğretmen tanıdığı Pardus programlarını görür; dosya sadakati programınki kadardır (Office dosyası LibreOffice'te düzenlenebilir açılır).
- Tahta paketi WebKit ve Tauri bağımlılığından kurtulur, çok küçülür.
- Uzaktan yönetim gücü artar; her sistem eylemi telefonda onay ister, laboratuvar ve sunucu niyetleri yine izin listesiyle sınırlıdır.
- Program davranışı Pardus'a bağlıdır: varsayılan program değişirse yönetim tuş haritasına düşer; haritası olmayan programda yalnız ortak tuşlar (sonraki/önceki sayfa, yakınlaştır, kapat) çalışır.
- Go tahta kodu ve `apps/sahne` geçiş bitince silinir; sözleşme fikstürleri iki dilin aynı davrandığını gösterir.

## Değerlendirilen seçenekler
- Kendi görüntüleyiciyi tutup Pardus programını yalnız yedek yapmak — kullanıcı tam bütünleşme istedi.
- Go hizmetini tutup yalnız kabuğu Rust yapmak — kullanıcı tahta tarafının tamamen Rust olmasını seçti.
- Tauri kabuğunu görünmez bırakmak — WebKit ve büyük paket boşuna kalırdı.
- QR ve onay için küçük bir TahtaPilot penceresi — kullanıcı bildirimi seçti.

## Ek (2026-12-16, Adım 5.9a)

Tauri kabuğu ve Go tahta hizmeti depodan kaldırıldı. `scripts/guards.mjs` buna uyar: dış kaynak kuralı yalnız `packages/scenes` ve `packages/assets` dosyalarına bakar; `xdg-open` kuralındaki kabuk ve yoklama istisnaları kalktı; "tahta ağdan dinlemez" kuralı (§6.2) artık `board/` altındaki Rust kaynaklarını, test modülüne kadar okur. Go tahtasını süren uçtan uca yük sınaması (`internal/e2e`) da gitti; bir niyetin iki kez uygulanmaması Rust hizmetinin kendi sınamalarında kalır, uçtan uca gecikme ölçümü bilerek bırakıldı.
