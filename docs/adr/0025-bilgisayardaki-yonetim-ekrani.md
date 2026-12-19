# ADR 0025: Bilgisayardaki yönetim ekranı

- Tarih: 2026-12-19
- Durum: kabul edildi (kullanıcı kartları, 2026-12-19)
- Değiştiren: ADR 0026 (madde 2: sayfalar React yerine Preact ile çizilir)
- Tamamladığı: ADR 0023 (tünel ve uzak masaüstü), ADR 0024 (zamanlanmış görevler)

## Bağlam

Tahtayı uzaktan yönetmek için gereken parçalar ayrı ayrı vardı: canlı ekran, dosya gönderme, ses, kayıt ve görüntünün yanında açılan dar bir panel. Sahibi, tahtanın başındaymış gibi her şeyi yapabilen, ama sıradan bir kullanıcının da kullanabileceği tek bir yönetim ekranı istedi. Kart cevapları: ekran "Bilgisayardaki programda" olacak (internet sayfası değil), ilk yeni yetenek "Dosya yöneticisi".

## Karar

1. **Yer:** `computer/tahta-ekran` penceresi. Solda sayfaların listesi, sağda seçilen sayfa durur. Yeni bir sunucu, adres ya da port yoktur; her şey `ssh tahta` içinden gider.
2. **Sayfalar web teknolojisiyle çizilir** (`computer/tahta-ekran/ui`, Preact, ortak tema ve simgeler). Windows'un kendi WebView2 bileşeni gösterir; tarayıcı motoru programla gelmez. Derlenen dosyalar programın içine konur, sayfa dışarıdan hiçbir şey yükleyemez (`default-src 'none'`) ve başka adrese gidemez. Canlı ekran eskisi gibi doğrudan çizilir; o sayfada web bölümü yalnız listeye daralır.
3. **Tahtada tek program:** `board/tahtapilot-yonetim`. Servis değildir, hiçbir yeri dinlemez. Pencere açılınca `ssh tahta` onu root olarak başlatır, bağlantı bitince program da biter. Önceki panelin her açılışta gönderdiği kabuk betiğinin yerini alır.
4. **Konuşma satır satır JSON'dur.** Soru `{"id":7,"do":"files.list","with":{…}}`, cevap `{"id":7,"ok":…}` ya da `{"id":7,"error":"yok","detail":"…"}`. Durum üç saniyede bir kendiliğinden gelir (`{"tell":"status",…}`). Hatalar kod olarak gelir, Türkçe cümlesini ekran yazar. Tahtada eski sürüm varsa ekran bunu söyler ve canlı ekran çalışmayı sürdürür.
5. **Dosyalar:** hiçbir işlem var olan dosyanın üstüne yazmaz, yeni gelen "ödev (2).pdf" olur. Silmek çöp kutusuna taşımaktır; tahtadaki dosya yöneticisi aynı çöp kutusunu görür. Kalıcı silme yalnız çöp kutusunda, seçilen öğeler için ve onayla yapılır; "hepsini boşalt" düğmesi bilerek yoktur. Oluşan dosyaların sahibi, konuldukları klasörün sahibidir. `/usr` gibi kök klasörler ve kullanıcıların ev klasörleri taşınamaz ve silinemez; sistem klasörlerindeki değişiklikler ayrıca sorulur.
   - Korumalar yolun yazılışına değil, klasörün gerçekte olduğu yere bakar; bir bağlantı (kısayol klasör) korumayı aşamaz. İşlem boyunca klasör açık tutulur, araya konan bağlantı izlenmez.
   - Kopya önce yalnız root'un yazabildiği gizli ve geçici bir klasöre yazılır, tamamlanınca adını alır; klasörün sahibi araya bağlantı koyup başka bir dosyanın üstüne yazdıramaz. Bağlantı kesilirse başlamış dosya işlemi tahtada sonuna kadar yapılır.
   - Sistem klasöründen silinen, root'un çöp kutusuna gider ve aynı sayfada görünür. Root, başkasının hazırladığı bir USB bellekteki bağlantıları izlemez.
6. **Yeniden başlatma, kapatma, zorla kapatma, kaldırma ve silme onay ister.** Bir kurulum ya da güncelleme sürerken tahta kapatılmaz.

## Sonuçlar

- Yeni yetenekler (ses ve ekran ayarları, işlemler ve hizmetler, kullanıcılar, komut satırı) aynı programa yeni istekler ve yeni sayfalar olarak eklenir.
- Program root yetkisiyle her dosyaya ulaşır. Bu yeni bir yetki değildir: `ssh tahta` anahtarı olan zaten root'tur. Anahtar yalnız sahibin bilgisayarında durur.
- Programı kurmadan önce sayfaların derlenmesi gerekir (`pnpm --filter @tahtapilot/yonetim build`).
- WebView2 olmayan bir bilgisayarda pencere yalnız canlı ekranı gösterir.
