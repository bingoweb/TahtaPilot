# ADR 0016 — Tam ekran uygulamada tutamaç gizlenir

- Durum: Kabul edildi (kullanıcı isteği, 2026-11-12: "tam ekran bir uygulamada otomatik gizlenmesi gerekirken sürekli ekranda kalıp yer kaplıyor… bunu hemen sen düzelt")
- Genişlettiği: ADR 0014 (`x11rb` yalnız ekran görüntüsü için), AGENTS.md §3 Rust izin listesi, docs/UX.md §2 kenar tutamacı

## Bağlam
Tahtanın sağ kenarındaki tutamaç her zaman üstte duran 48 × 160 px bir penceredir. Öğretmen tahtada video, sunum ya da tarayıcıyı tam ekran açtığında tutamaç içeriğin üstünde kalıyor ve yer kaplıyordu; kapatma ya da küçültme yolu da yoktu.

## Karar
1. **Tam ekran algısı.** Kabuk (Rust, `apps/sahne/src-tauri/src/fullscreen.rs`) 700 ms'de bir X11'den yalnız **okur**: kök penceredeki `_NET_ACTIVE_WINDOW`; o pencerenin `_NET_WM_STATE`, `_NET_WM_WINDOW_TYPE`, `_NET_WM_PID` özellikleri ve ekrandaki yeri. Etkin pencere `_NET_WM_STATE_FULLSCREEN` taşıyorsa ya da ekranın tamamını kaplıyorsa "tam ekran" sayılır. Masaüstü (`_NET_WM_WINDOW_TYPE_DESKTOP`) ve panel (`_DOCK`) hiçbir zaman sayılmaz; TahtaPilot'un kendi pencereleri etkin olduğunda önceki yanıt korunur. Yanıt değiştiğinde "handle" penceresine `tp://fullscreen` (true/false) gönderilir; tutamaç açıldığında `tp://fullscreen-request` ile güncel yanıtı ister.
2. Tam ekran sürerken kapalı tutamaç gizlenir; açık menü kapatılır. Tam ekran bitince tutamaç geri gelir. Sahne penceresi (sayaç, dikkat, içerik) bu karardan etkilenmez; telefon her zaman çalışır.
3. **Elle gizleme.** Menüde "Tutamacı 15 dakika gizle" vardır; süre bitince tutamaç kendiliğinden döner.
4. **İnce tutamaç.** Kapalı tutamaç 28 × 120 px, %60 opak; dokununca ve telefon bağlıyken tam opak.
5. `x11rb` kullanımı bu salt okunur sorgularla genişler. Pencereye girdi gönderilmez, başka pencere değiştirilmez, yeni crate eklenmez. X11 yoksa ya da bağlantı koparsa tutamaç görünür kalır (eski davranış).

## Sonuçlar
- Tam ekran içerikte tahtada TahtaPilot'tan hiçbir piksel kalmaz; menüye tam ekrandan çıkınca ya da telefondan ulaşılır.
- X11'e bağlı bir davranıştır (D7: hedef X11). Wayland'de çalışmaz, zararsızca kapanır.
- Saha doğrulaması: gerçek ETAP tahtasında tam ekran video/tarayıcıyla tutamacın kaybolup döndüğü görülmelidir.
