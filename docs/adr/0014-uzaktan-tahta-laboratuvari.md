# ADR 0014 — Uzaktan tahta laboratuvarı

- Durum: Kabul edildi (kullanıcı kararı, 2026-11-01)
- Genişlettiği: ADR 0004 (long-poll taşıma), ADR 0010 madde 5–6 (tahtada uzaktan test), D54 (öz testi yeniden isteme)

## Bağlam
Kullanıcı (2026-11-01): "Uygulamayı geliştirirken hemen o an açık olan bir tahtada uzaktan denemeler yapabilmeli, ekran görüntüleri ve geri dönütler alabilmeliyiz. Amaç sürekli okula gidip tahtada deneme yapmak zahmetinden kurtulmak." Tahtalar MEB ağındadır: TLS araya girilerek açılır, ilk kez görülen adresler bir süre 503 "MEB Erişim Engeli" döndürür, workers.dev üzerinden WebSocket çalışmaz. Tahtanın dışarıdan bağlantı kabul etmesi mümkün değildir.

Bugün tahta sunucuya yalnız kendisi bağlanır: imzalı long-poll ile komut alır, imzalı POST ile olay ve öz test raporu gönderir (ADR 0004, 1.19, D54). Bu yol MEB ağında sahada çalışmaktadır.

## Karar
1. **Aynı yol, yeni komutlar.** Laboratuvar yeni bir bağlantı açmaz. Sunucu, tahtanın zaten açık tuttuğu imzalı long-poll yanıtına `lab` komutları ekler; tahta sonuçları ve görüntüleri imzalı POST ile geri yollar. Tahtada dinleyen port, uzak kabuk ya da serbest komut çalıştırma **yoktur**; yalnız sabit bir komut listesi vardır: `shot` (ekran görüntüsü), `live` (canlı izleme), `info` (tahta bilgisi), `logs` (son kayıtlar), `selftest`, `intent` (sözleşmedeki bir niyet), `press` (TahtaPilot penceresindeki izinli bir düğmeye basma), `reload` (sahneyi yeniden yükleme), `journal` (yalnız Linux'ta, tahta servisinin ve iki güncelleyicinin bu açılıştaki sistem günlüğünden en fazla 500 satır; komut ve seçenekleri sabittir, yalnız satır sayısı değişir; 2026-12-14 denetiminde eklendi, D109).
2. **Ekran görüntüsü tam ekrandır.** Sınıfın gördüğü her şey (TahtaPilot, tahtada açılan tarayıcı, başka uygulamalar) yakalanır. Görüntüyü öğretmen oturumunda çalışan kabuk (Rust) X11 kök penceresinden alır, JPEG'e çevirir ve parçalar hâlinde daemon'a verir; daemon imzalı olarak yükler. Bunun için kabuğa iki küçük Rust kütüphanesi eklenir: `x11rb` (saf Rust X11 istemcisi) ve `jpeg-encoder` (bağımlılıksız JPEG kodlayıcı). Başka kütüphane eklenmez.
3. **Kullanıcı kararları (2026-11-01):**
   - Tahtada **hiçbir işaret görünmez** (rozet yok).
   - Görüntüyü değiştiren testler **her zaman** çalışabilir; öğretmenin telefonu bağlı olsa da. Laboratuvar niyetleri sunucu kuyruğuna telefon niyetiyle aynı biçimde girer; kira (lease) kuralı yalnız telefonlara uygulanır, laboratuvara uygulanmaz.
   - Görüntü isteğe bağlı alınır; **canlı izleme** açıkken 3 saniyede bir küçük bir kare gelir ve en geç 10 dakikada kendiliğinden kapanır.
   - Ekran görüntüleri sunucuda **24 saat**, test sonuçları ve kayıtlar **30 gün** saklanır.
4. **Erişim yalnız geliştiricidedir.** Laboratuvar API'si (`/v1/lab/…`) yalnız sunucudaki `TP_LAB_TOKEN` ile açılır (en az 32 rastgele bayt, sabit zamanlı karşılaştırma). Değişken boşsa laboratuvar tamamen kapalıdır. Anahtar yalnız VPS'teki ortam dosyasında ve geliştiricinin bilgisayarında (`%USERPROFILE%\.tahtapilot\lab-token.txt`) durur; depoya, tahtaya ve telefona girmez. Her laboratuvar komutu sunucu günlüğüne `field lab` satırıyla yazılır.
5. **İki kullanım yüzü.** (a) Tarayıcıda açılan bir laboratuvar paneli (`/lab`): tahtalar, canlı görüntü, düğmeler, kayıtlar. (b) Geliştiricinin bilgisayarında komut satırı aracı `tp-lab`: tek komutla görüntü, bilgi, kayıt ve hazır senaryolar (`tools/lab/scenarios/*.json`); senaryo sonunda görüntülerle birlikte bir rapor klasörü üretir. Claude da bu aracı kullanarak geliştirme sırasında tahtada kendisi deneme yapar.
6. **MEB ağı:** Yeni yollar (`/v1/board/lab/…`) ilk görüldüklerinde 503 alabilir; tahta mevcut yeniden deneme ve yedek uç (workers.dev) mantığını kullanır. Görüntü boyutu sınırlıdır (tam görüntü ≤ 4 MiB, canlı kare ≤ 200 KiB) ki okul ağı yorulmasın.

## Sonuçlar
- Okula gitmeden: sürüm kurulumu (ADR 0012) + öz test (1.19) + görüntü, bilgi, kayıt ve senaryolarla tam bir uzaktan deneme döngüsü kurulur.
- Tahtada işaret olmadığı ve testler her zaman çalışabildiği için laboratuvar anahtarı en hassas sırdır; kaybolursa sunucudaki değer değiştirilerek hemen geçersiz kılınır.
- Wayland oturumunda X11 yakalama çalışmaz; ETAP 23 X11 kullandığı için bu kabul edilir, olursa `shot` açık bir hata döndürür.
- Kabuk için Rust izin listesi genişler (AGENTS.md §3): `x11rb`, `jpeg-encoder`, yalnız `apps/sahne/src-tauri`.
