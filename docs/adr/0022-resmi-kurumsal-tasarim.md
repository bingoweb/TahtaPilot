# ADR 0022 — Resmî, kurumsal tasarım dili

- Durum: Kabul edildi (Claude, 2026-12-16; kullanıcının kararı: "abartılardan, benzetmelerden, konseptlerden kaçın … oldukça kurumsal ve resmî, çok profesyonel bir uygulama görünümü olmalı"; taslağa onay: "tasarım güzel")
- Yerini aldığı: ADR 0021 ("Gece uçuşu")
- Değiştirdiği: `docs/DESIGN.md`, `docs/VISUAL.md`, AGENTS.md D10 ve §3 izinli paket listesi

## Bağlam
ADR 0021 telefonu bir kokpit, tahtayı bir uçak gibi gösteren kavramlı bir dil kurmuştu. Kullanıcı bunu reddetti: uygulamayı öğretmenler kullanacak, görünüş benzetme ya da konsept taşımamalı, resmî bir okul uygulaması gibi durmalı. Sorulan iki seçimde öğretmene "siz" diye seslenilmesini ve MEB uygulamalarına yakın, ciddi bir "resmî sistem" görünüşünü seçti. Bu karar yalnız TahtaPilot içindir.

## Karar
1. **Görünüş:** lacivert üst bant ve altında ince kırmızı çizgi; açık gri-mavi sayfa; beyaz paneller ve gri başlık şeritleri; ince çizgiler; köşeler 6 ve 4 piksel. Sahne, gökyüzü, damga, biniş kartı gibi benzetmeler yoktur.
2. **Renkler** `packages/theme/src/tokens.css` içindedir (palet `renk.py karsilastir` ile ölçüldü ve geçti). Metin kontrastı testle korunur.
3. **Yazı tipi: IBM Plex Sans Variable** (`@fontsource-variable/ibm-plex-sans` 5.3.1, uygulamayla gömülür). Başlıklar 600, metin 400; büyük harf yalnız küçük bölüm etiketlerinde. Playpen Sans yalnız geliştirici imzasında kalır.
4. **Dil:** bütün metinler öğretmene "siz" diye seslenir (telefon, tahta bildirimleri, QR sayfası).
5. **Hareket kısa ve işlevseldir;** animasyon kütüphanesi yoktur. GSAP ve Archivo kaldırıldı; `apps/kumanda/src/motion.ts` tarayıcının Web Animations API'siyle dört küçük işlev sunar. "Hareketi azalt" ayarında hepsi kapanır.
6. **Görseller kodla çizilir;** illüstrasyon ve üretilmiş resim yoktur. Boş ve hata durumları kare içinde bir ikondur (`StateMark.tsx`).
7. **Tahta:** QR sayfası resmî bir bilgi ekranıdır (aynı üst bant, üç numaralı adım, beyaz kartta lacivert QR). Menü simgeleri lacivert karede beyaz telefon ve küçük bir durum rozetidir. Uygulama ikonu lacivert karede beyaz bir ekran ve yukarı ok, altında kırmızı çizgidir.

## Sonuçlar
- Telefon paketi GSAP'tan kurtulur; hareket yalnız tarayıcının kendi API'sidir.
- `gsap` yeniden yasak bağımlılıklar listesine girdi (`scripts/guards.mjs`).
- Ajan kartları görünüşü yalnız `docs/DESIGN.md` ve token'lardan alır; yeni bir renk, yazı tipi ya da kütüphane yine ADR ister.
