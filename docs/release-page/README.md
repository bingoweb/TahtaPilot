<p align="center">
  <img src="assets/tahtapilot-simge.png" width="120" alt="TahtaPilot simgesi">
</p>

<h1 align="center">TahtaPilot</h1>

<p align="center"><b>Telefonundaki ders materyalini tek dokunuşla akıllı tahtaya gönder.</b><br>
Pardus ETAP akıllı tahtalar için ücretsiz öğretmen yardımcısı.</p>

<!-- AUTO:LATEST -->
<p align="center"><i>Henüz ürün sürümü yayımlanmadı. İlk okul sürümü hazırlanıyor.</i></p>
<!-- /AUTO:LATEST -->

---

## Bir ihtiyaçtan doğdu

Her öğretmen aynı sahneyi yaşamıştır: Derse bir çalışma kâğıdı, bir sunum ya da kısa bir video hazırlamışsındır. Dosya telefonundadır ama ders tahtadadır. Dosyayı USB belleğe aktarmak, tahtada bir hesaba giriş yapmak ya da dosyayı kendine e-postayla göndermek dersin ilk dakikalarını alır.

TahtaPilot bu küçük ama her gün tekrarlanan sorunu çözmek için bir sınıf öğretmeninin ihtiyacından doğdu. Amaç tek: **telefondaki dosya, birkaç saniyede tahtada açılsın.**

## Nasıl çalışır?

```mermaid
flowchart LR
    T["📱 Öğretmenin telefonu<br/>tarayıcıda açılır, uygulama kurulmaz"]
    S["☁️ TahtaPilot"]
    B["🖥️ Sınıftaki akıllı tahta<br/>Pardus ETAP"]
    T -- "dosya, fotoğraf ya da web adresi" --> S
    S -- "güvenli ve doğrulanmış aktarım" --> B
    B -. "sayfa, durum, onay" .-> T
```

1. **Bir kez tanıştır:** Tahtanın kenarındaki menüden “Telefonla bağlan”a dokun, ekranda çıkan kodu telefonunun kamerasıyla okut ve tahtada “Onayla”ya bas.
2. **Gönder:** Telefonda “Dosya gönder”e dokun, dosyanı seç. Dosya tahtada kendiliğinden açılır.
3. **Yerinden yönet:** Sayfayı çevir, yakınlaştır, videoyu oynat ya da kapat. Tahtaya yürümene gerek yok.

Ertesi gün tahtadaki kodu okutman yeterli; telefonun hatırlanır, yeniden onay gerekmez.

## Neden kolay?

| | |
|---|---|
| **Giriş yok, şifre yok** | Hesap açılmaz, e-posta ya da şifre sorulmaz. Telefonun, tahtada bir kez onayladığın anda tanınır. |
| **Uygulama kurulmaz** | Telefonun tarayıcısında çalışır; Android ve iPhone'da aynı. |
| **Kendi internetin yeter** | Telefonun kendi mobil verisini kullanır; okulun kablosuz ağına bağlanman gerekmez. Fotoğraflar gönderilmeden önce küçültülür, aynı dosya ikinci kez yüklenmez. |
| **Tahtada ayar yok** | Paketi bir kez kur; tahta gerisini kendisi yapar ve kendini güncel tutar. |

## Neler gönderilebilir?

| Tür | Örnek |
|---|---|
| PDF | Çalışma kâğıdı, kitap sayfası |
| Word, PowerPoint, Excel | Ders sunumu, etkinlik, tablo |
| Fotoğraf ve görsel | Defterden çekilen bir sayfa, bir resim |
| Video ve ses | Kısa ders videosu, dinleme etkinliği |
| Web adresi | Bir eğitim sitesi ya da video bağlantısı |

## Şu anki durum

TahtaPilot geliştirme aşamasında. İlk sürüm, geliştiricinin kendi sınıfındaki tahtada denenerek hazırlanıyor.

<!-- AUTO:STATUS -->
| Özellik | Durum |
|---|---|
| Tahtanın sunucuya güvenli bağlantısı | ✅ Hazır |
| Telefonu tahtaya QR kodla tanıtma | 🔧 Geliştiriliyor |
| Tahtayı telefondan kontrol etme | 🔧 Geliştiriliyor |
| Okul logosu ve tahtaya özel görünüm | ✅ Hazır |
| Kendi kendini güncelleme | 🔧 Geliştiriliyor |
| PDF, Word, PowerPoint, Excel, görsel, video ve ses gönderme | 📅 İlk sürümde |
| Web adresini tahtada açma | 📅 İlk sürümde |
<!-- /AUTO:STATUS -->

## Gelecekte

- **Ders çantası:** Derste gönderdiğin dosyaları tek dokunuşla yeniden açma.
- **Sınıf araçları:** Sayaç, “Bana bakın” ekranı, adil öğrenci seçici ve takım puanları.
- **Yönetim ekranı:** Okuldaki tahtaları ve tanıtılmış telefonları tek yerden görme.

## Ekran görüntüleri

Ekran görüntüleri, telefon ve tahta arayüzleri tamamlandıkça buraya eklenecek.

<!-- AUTO:SCREENSHOTS -->
<!-- /AUTO:SCREENSHOTS -->

## Gizlilik

- Öğrencilere ait hiçbir bilgi (ad, numara, fotoğraf, not) saklanmaz ya da tahtanın dışına çıkmaz.
- Gönderdiğin dosyalar aktarım için en çok 8 saat tutulur, sonra silinir; tahtada da 7 gün sonra kendiliğinden silinir.
- Dosya adları hiçbir yerde saklanmaz.
- Hesap olmadığı için kişisel bilgi de istenmez.

## Kurulum

İlk ürün sürümü yayımlandığında:

1. Bu sayfadaki [Sürümler](../../releases) bölümünden son `.deb` dosyasını indir.
2. Dosyaya tahtada çift tıkla. Pardus Paket Yükleyici, gereken bütün yazılımlarla birlikte kurar (yönetici parolası istenir).

Bundan sonra tahta yeni sürümleri kendiliğinden kurar. Güncellemeler yalnız tahta kullanılmıyorken yapılır; ders hiçbir zaman bölünmez.

## Sürüm geçmişi

<!-- AUTO:HISTORY -->
| Sürüm | Tarih | Yenilikler |
|---|---|---|
| — | — | İlk ürün sürümü hazırlanıyor. |
<!-- /AUTO:HISTORY -->

## Geliştiren

<p>
  <img src="assets/gelistirici.gif" width="320" alt="Geliştiren: Taylan Soylu">
</p>

**Taylan Soylu** — TahtaPilot, Şahin Sevin İlkokulu'ndaki bir sınıfta, gerçek bir ders ihtiyacından doğdu ve orada denenerek gelişiyor.

<img src="assets/okul-logosu.png" width="96" alt="Şahin Sevin İlkokulu logosu">

## Kullanım koşulları

TahtaPilot ücretsizdir. Her okul ve her öğretmen tarafından ücretsiz kurulabilir ve kullanılabilir. Ayrıntılar: [LICENSE.md](LICENSE.md).
