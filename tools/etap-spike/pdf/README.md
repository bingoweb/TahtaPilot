# pdf.js çevrimdışı denemesi (0.7a)

Bu klasör Faz 0 deneme sayfasıdır. PDF seçme, canvas çizimi ve ölçüm burada kalır; ürünün içerik sahnesi veya protokol niyeti eklenmez. `apps/sahne/src/dev/PdfSpike.tsx` yalnız Sahne ile pdf.js arasındaki adaptördür. `pdfjs-dist` 6.4.299, Sahne bağımlılıklarında kilitlidir. Legacy derleme ve aynı sürüm worker kullanılır.

Geliştirme çalıştırmasında veya `VITE_ETAP_SPIKE=1` ile üretilmiş pakette tutamaç menüsündeki **Geliştirme: PDF denemesi** sayfayı açar. **Derse dön** kaynakları bırakıp mevcut sahneye döner. Normal üretim derlemesinde bu menü, PDF modülü, worker ve PDF kaynakları yoktur. Bu ayrım Sahne'nin normal test kapısında iki gerçek Vite derlemesiyle doğrulanır.

## Geliştirme makinesinde doğrulama

Repo kökünden `pnpm --filter @tahtapilot/sahne dev`, sonra `http://localhost:5174/#pdf-spike`. Bu adres, Tauri API'si gerektirmeden aynı sayfayı açan tarayıcı test girişidir. Üretim çıktısını görmek için PowerShell:

```powershell
$env:VITE_ETAP_SPIKE = '1'
pnpm --filter @tahtapilot/sahne build
Remove-Item Env:VITE_ETAP_SPIKE
pnpm --filter @tahtapilot/sahne exec vite preview --host 127.0.0.1
```

Preview, Tauri yapılandırmasındaki CSP'yi uygular. Worker, CMap, standart fontlar, decoder kaynakları ve lisanslar paketten gelir; CDN kullanılmaz. CSP değiştirilmez. Wasm ve OffscreenCanvas bu denemede kapalıdır; ölçüm bu ayarlara aittir. PDF JavaScript'i, form ve link etkileşimi çalıştırılmaz; yalnız sayfa canvas'ı çizilir. Yerel dosya tarayıcı belleğinde açılır; yükleme API'si veya dosya içeriğini kaydeden günlük yoktur. İndirilen rapor PDF adı/içeriğini içermez.

## Tahtada ölçüm (0.7b — kullanıcı)

1. [Üst README §C](../README.md#c-pdfjs-performansı) ile deneme menüsü açık Debian paketini üret. `.deb` ve `.deb.sha256` dosyalarını USB ile tahtaya taşı; `sha256sum -c ./*.deb.sha256` ve `sudo apt install --reinstall ./"TahtaPilot Sahne_0.0.0_amd64.deb"` ile doğrula/kur. Deneme paketlerinin sürümü aynı olduğundan `--reinstall` kullanılır.
2. Önceki Sahne oturumunu kapat (gerekirse öğretmen oturumundan çıkıp yeniden gir). İnternet bağlantısını kapat. Normal öğretmen oturumunda uygulamayı başlat; tutamaç → **Geliştirme: PDF denemesi**. USB'den şifresiz, temsili bir **20 sayfalık PDF** seç. Dosya Git'e eklenmez.
3. İlk sayfanın gerçekten çizildiğini gör. **20 sayfayı ölç** düğmesine bir kez dokun; pencere boyutunu değiştirme, uygulamayı önde tut. İlk sayfa hazırlıktır; 1→2 … 19→20 geçişleri tek tek çizilir. Süre `getPage` isteği, canvas render ve iki `requestAnimationFrame` ile sonraki boyama fırsatını kapsar. PDF açma süresi ve ilk sayfa kabul ölçümüne dahil değildir. Çizimler üst üste bindirilmez.
4. **Raporu indir** ile `tahtapilot-pdf-olcum.txt` al. Tarih, tahta modeli, PDF'nin sayfa sayısı, ağın kapalı olduğuna dair not ve ekran fotoğrafıyla `RESULTS.md` §C'ye aktar. Rapor tüm 19 süreyi, en uzun süreyi, p95'i, çizim alanını, piksel oranını, tarayıcı ve pdf.js sürümünü içerir. Tarayıcı dosya indirmeyi kısıtlarsa rapor alanındaki metni seçip kopyala.
5. Kabul için **19 geçişin her biri < 300 ms** olmalı. Eşit 300 ms geçmez. 20 sayfa olmayan PDF görüntülenebilir ama toplu ölçüm düğmesi açılmaz. Başarısız PDF yerine geçerli bir dosya seçip tekrar dene. Masaüstü bilgisayardaki hafif test PDF'sinin sonucu saha kabulü değildir. Kapı 0 kararını kullanıcı verir.

Testler: `pnpm --filter @tahtapilot/sahne test`. Ölçüm sınırı, ilk çizimin dışlanması, hata sonrası yeniden deneme, eşzamanlı çizim kilidi, sayfa sınırları ve iki derlemenin kaynak bütünlüğü kontrol edilir. Tam kapı: `pnpm check`.
