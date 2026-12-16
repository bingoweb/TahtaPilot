# ADR 0021 — "Gece uçuşu" tasarım dili, GSAP ve kodla çizilen görseller

- Durum: Yerini ADR 0022 aldı (2026-12-16, kullanıcı kavramlı tasarımı reddetti). Önceki durum: Kabul edildi (Claude, 2026-12-16; kullanıcının isteği: "tüm arayüzleri ui/ux olarak çok radikal olarak elden geçir … ChatGPT'de image oluşturma, tamamen Kalem içindeki güçlü kütüphaneleri kullan")
- Değiştirdiği: AGENTS.md D10'un animasyon kütüphanesi yasağı, `docs/DESIGN.md` ("Sınıf Defteri"), `docs/VISUAL.md` §1, §3, §4, AGENTS.md §3 izinli paket listesi
- Dayandığı: ADR 0019 (Pardus ile bütünleşme), ADR 0020 (yönetim protokolü, QR resim görüntüleyicide)

## Bağlam
ADR 0019 ile TahtaPilot tahtada kendi ekranını çizmeyi bıraktı; telefon artık tahtanın kumandasıdır. "Sınıf Defteri" dili (kareli defter, beyaz tahta, mıknatıs, damga) tahtadaki sahneler için kurulmuştu ve bu sahneler kalktı; telefonda kalan kâğıt dokusu, boyalı laboratuvar resimleri ve düz siyah-beyaz QR yeni ürünle konuşmuyordu. Kullanıcı bütün arayüzlerin kökten yenilenmesini, hiçbir görselin ChatGPT'de üretilmemesini, her şeyin Kalem'in kod kütüphaneleriyle yapılmasını istedi.

Kalem akışıyla üç uzak yön çizildi ve ölçüldü (`renk.py karsilastir`, 2026-12-16): A "Gece uçuşu" (vişne alacakaranlığı, Riso mürekkepleri), B "Pudra mürekkep", C "Kiremit atlas". İlk ölçüm A'yı başka bir projeye çok benzer buldu; renkler Riso sarısı, floresan pembe ve limon yeşiline kaydırılınca kapı GEÇTİ dedi. A seçildi.

## Karar

1. **Fikir: telefon kokpit, tahta uçak.** Zemin vişne rengi bir alacakaranlıktır (üstte gece, altta ufuk ışığı); paneller bu göğün önünde cam gibidir; düğmeler Riso mürekkebidir. Asıl hareket "gönder"dir: telefondan çıkan dosya bir yay çizerek tahtanın ekranına uçar ve ekran ışığı alır.
2. **Renkler** `packages/theme/src/tokens.css` içindedir ve her okul için aynıdır. Metin kontrastı testle korunur (`packages/theme/src/contrast.test.ts`).
3. **Yazı tipi: Archivo Variable** (genişlik ve kalınlık eksenli, `@fontsource-variable/archivo` 5.3.1, uygulamayla birlikte gömülür). Başlıklar dar ve büyük harf, metin normal genişlikte. İmza ve cihaz adı Playpen Sans ile yazılır.
4. **Düzen:** dört sekme ve ortada büyük pembe "Gönder" düğmesi alt doktadır. Gönder, sekmeden bağımsız bir sayfa açar (dosya, fotoğraf, web adresi, kopyalanan). Gönderim durumu her sekmede görünür.
5. **Hareket: GSAP 3.15.1** (`gsap` paketi, ücretsiz standart lisans) yalnız telefonda ve yalnız `apps/kumanda/src/motion.ts` üzerinden: sayfa açılışında öğelerin sırayla gelmesi, Gönder sayfasının yükselişi, dosyanın tahtaya uçuşu (MotionPathPlugin), yeni ekran görüntüsünün "pozlanması". Kısa geri bildirimler CSS'tedir (`packages/assets/animations/index.css`). Her hareket "hareketi azalt" ayarında kapanır, DOM yoksa hiçbir şey yapmaz, durum değiştirmez.
6. **Görseller kodla çizilir.** Boş ve hata sahneleri SVG bileşenidir (`SkyScene.tsx`); illüstrasyon dosyası, boyalı doku ya da üretilmiş resim yoktur. Laboratuvar sayfasının boyalı resimleri (`src/lab/sanat`) kaldırıldı; sayfa aynı gökyüzünde bir kule konsoludur.
7. **Tahta:** "Telefonla bağlan" artık düz QR değil, tasarlanmış bir afiştir: `board/tahtapilot-masaustu/assets/baglan-afis.html` bir kez 1600 × 900 PNG'ye çizilir, ikili dosyaya gömülür; `qr.rs` kodu afişin beyaz kartına çizer (en az 8 piksel modül, sessiz bölge korunur). Menüdeki üç kısayolun kendi simgeleri vardır (`menu/icons`, paket `hicolor` altına kurar).
8. Yeni bir animasyon, ikon ya da UI kütüphanesi eklemek hâlâ ADR ister; bu ADR yalnız `gsap` ve `@fontsource-variable/archivo`'yu izinli yapar.

## Sonuçlar
- Telefon paketi GSAP ile büyür (gzip ile yaklaşık 38 KB: çekirdek 28,6 KB, MotionPathPlugin 9,8 KB; 2026-12-16 ölçümü); karşılığında tek bir imza anı ve tutarlı bir hareket dili gelir.
- Ajan kartları görünüşü yine yalnız `docs/DESIGN.md` ve token'lardan alır (AGENTS.md kural 9–10); hareket yazacak kart `motion.ts`'deki işlevleri kullanır, yenisini Claude ekler.
- "Sınıf Defteri" ilkel bileşenleri (`packages/scenes/src/school`), illüstrasyonlar ve kullanılmayan ikonlar silindi.
