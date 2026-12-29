// Numbers, dates and refusals as sentences.
import { Refused } from './bridge.ts'
import type { Account } from './types.ts'

const number = new Intl.NumberFormat('tr-TR', { maximumFractionDigits: 1 })
const day = new Intl.DateTimeFormat('tr-TR', { day: 'numeric', month: 'long', year: 'numeric' })
const exact = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit', second: '2-digit' })
const short = new Intl.DateTimeFormat('tr-TR', { day: '2-digit', month: '2-digit' })
const clock = new Intl.DateTimeFormat('tr-TR', { hour: '2-digit', minute: '2-digit' })

export function size(bytes: number | null | undefined): string {
  if (bytes == null) return ''
  let left = bytes
  for (const unit of ['bayt', 'KB', 'MB', 'GB']) {
    if (left < 1000 || unit === 'GB') return `${number.format(left < 10 || unit === 'GB' ? left : Math.round(left))} ${unit}`
    left /= 1024
  }
  return ''
}

export function percent(part: number): string {
  return `%${Math.round(Math.min(1, Math.max(0, part)) * 100)}`
}

export function date(of: Date, now = new Date()): string {
  // The board's files may say anything.
  if (Number.isNaN(of.getTime())) return ''
  const start = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime()
  const days = Math.round((start(now) - start(of)) / 86_400_000)
  const time = clock.format(of).replace(':', '.')
  if (days === 0) return `Bugün ${time}`
  if (days === 1) return `Dün ${time}`
  return `${day.format(of)} ${time}`
}

/** To the second, with the day when it is not today. */
export function moment(of: Date, now = new Date()): string {
  if (Number.isNaN(of.getTime())) return ''
  const time = exact.format(of)
  return of.toDateString() === now.toDateString() ? time : `${short.format(of)} ${time}`
}

/** "4 saat 15 dakikadır": for how long already. */
export function since(seconds: number): string {
  const minutes = Math.floor(seconds / 60)
  const [d, h, m] = [Math.floor(minutes / 1440), Math.floor(minutes / 60) % 24, minutes % 60]
  const parts = d ? [d && `${d} gün`, h && `${h} saat`] : [h && `${h} saat`, (m || !h) && `${m} dakika`]
  const text = parts.filter(Boolean).join(' ')
  return `${text}${text.endsWith('saat') ? 'tir' : text.endsWith('gün') ? 'dür' : 'dır'}`
}

/** "1 dk 6 sn", "9,6 sn": how long something took. */
export function duration(ms: number): string {
  const seconds = ms / 1000
  if (seconds < 59.95) return `${number.format(seconds)} sn`
  const whole = Math.round(seconds)
  return [`${Math.floor(whole / 60)} dk`, whole % 60 && `${whole % 60} sn`].filter(Boolean).join(' ')
}

/** "45 dakika", "2 saat": how long something waits. */
export function waits(seconds: number): string {
  const minutes = Math.round(seconds / 60)
  return minutes >= 60 && minutes % 30 === 0 ? `${number.format(minutes / 60)} saat` : `${minutes} dakika`
}

/** The board's day and time. Windows names its zones in its own way, which no browser knows. */
export function there(ms: number, zone: string | null, offset?: number): string {
  const how = { dateStyle: 'full', timeStyle: 'medium' } as const
  if (offset !== undefined) return new Date(ms + offset * 60_000).toLocaleString('tr-TR', { ...how, timeZone: 'UTC' })
  const known = zone !== null && !zone.endsWith(' Time')
  return new Date(ms).toLocaleString('tr-TR', { ...how, timeZone: known ? zone : 'Europe/Istanbul' })
}

/** The names ETAP gives its three accounts say more than what is in them. */
const ACCOUNTS: Record<string, string> = { etapadmin: 'Yönetici', ogretmen: 'Öğretmen', ogrenci: 'Öğrenci' }
export const account = (of: Account) => ACCOUNTS[of.user] ?? of.name
export const userName = (user: string) => ACCOUNTS[user] ?? `“${user}”`

/** For searching: small letters without the Turkish marks, so that "muzik" finds "Müzik". */
export function fold(text: string): string {
  return text.toLocaleLowerCase('tr-TR').normalize('NFD').replaceAll(/\p{M}/gu, '').replaceAll('ı', 'i')
}

export function quoted(names: string[]): string {
  return names.length === 1 ? `“${names[0]}”` : `${names.length} öğe`
}

const REFUSALS: Record<string, string> = {
  istek: 'İstek tahtada anlaşılamadı.',
  bilinmiyor: 'Tahtadaki TahtaPilot sürümü bunu henüz yapamıyor. Yeni sürüm kendiliğinden kurulur.',
  oturum: 'Tahtada açık oturum yok. Önce tahtada oturum açılmalıdır.',
  yok: 'Artık tahtada bulunmuyor.',
  izin: 'Tahta buna izin vermedi.',
  dolu: 'Diskte yeterli yer yok.',
  'salt-okunur': 'Bu diske yazılamıyor; yalnız okunabiliyor.',
  var: 'Bu adda bir öğe zaten var.',
  olmadi: 'İşlem tamamlanamadı.',
  program: 'Tahtadaki program işlemi tamamlayamadı.',
  masaustu: 'Tahtanın masaüstü yanıt vermedi.',
  kurulum: 'Tahtada bir kurulum sürüyor. Bitince yeniden deneyin.',
  sistem: 'Bu, tahtanın sistemine ait olduğu için kaldırılamaz.',
  depo: 'Pardus deposuna ulaşılamadı.',
  'winget-yok': 'Tahtada Windows’un program kurucusu (winget) yok.',
  'program-indirilemedi': 'Program indirilemedi. Tahtanın internet bağlantısını denetleyin.',
  'program-acik': 'Program tahtada açık. Kapatıp yeniden deneyin.',
  'yeniden-baslat': 'Tahta yeniden başlatılmalı; sonra yeniden deneyin.',
  'kaldirma-bitmedi': 'Kaldırıcı bitmedi ya da tahtada onay bekliyor. Tahtanın başında bakın.',
  'depoda-yok': 'Program Pardus deposunda bulunamadı.',
  gereksinim: 'Programın gerektirdiği paketler kurulamıyor.',
  'paket-bozuk': 'Bu dosya bir Pardus kurulum paketi değil ya da eksik inmiş.',
  'paket-mimari': 'Bu paket başka tür bir işlemci için hazırlanmış; tahtaya kurulamaz. “amd64” sürümünü indirin.',
  'paket-bizim': 'TahtaPilot kendini günceller; elle kurulmaz.',
  'paket-sistem': 'Bu paket tahtanın sistemine ait bir parçayı kaldırıyor; kurulmadı.',
  'paket-degisti': 'Dosya siz bakarken değişti; kurulmadı. Yeniden deneyin.',
  'kaynak-calismiyor': 'Bu depo yanıt vermiyor ya da imzası geçersiz. Güncellemeleri durdurmaması için açılmadı.',
  'kaynak-yavas': 'Deponun listesi on dakikada inmedi; depo açılmadı. Bağlantı hızlanınca yeniden deneyin.',
  'depo-biri': 'Depolardan birine ulaşılamadı ya da imzası geçersiz. “Depolar” sekmesine bakın.',
  'baglanti-dosyasi': 'Bu bir kısayol bağlantısı. İşlemi asıl dosyada yapın.',
  'haksiz-disk': 'Bu disk dosya izinlerini ve sahiplerini desteklemiyor.',
  'resim-degil': 'Bu dosya duvar kâğıdı olamıyor: resim değil ya da oturumdaki hesap onu açamıyor.',
  'yazi-tipi-degil': 'Bu dosya bir yazı tipi değil ya da bozuk.',
  'metin-degil': 'Bu dosya düz metin değil; burada düzenlenemez.',
  'metin-buyuk': 'Dosya 1 MB’tan büyük; burada düzenlenemez.',
  'metin-degisti': 'Dosya siz düzenlerken tahtada değişti; üzerine yazılmadı. Metninizi kopyalayıp dosyayı yeniden açın.',
  'arsiv-degil': 'Bu dosya tanınan bir arşiv değil.',
  'arsiv-bozuk': 'Arşiv işlenemedi. Dosya bozuk ya da eksik inmiş olabilir.',
  'arsiv-parolali': 'Arşiv parolalı; buradan açılamıyor. Tahtada arşiv yöneticisiyle açın.',
  'arsiv-araci': 'Arşiv işlenemedi: tahtadaki arşiv araçları eksik ya da çalışmıyor.',
  'arsiv-turu': 'Bu arşiv, tahtada açılamayan bir yöntemle sıkıştırılmış.',
  'sikismadi': 'Sıkıştırılamadı: dosyalardan biri bu sırada değişmiş ya da okunamıyor olabilir. Yeniden deneyin.',
  'arsiv-bos': 'Arşivin içi boş.',
  'gorev-sayfasi': 'Bu görev “Otomatik görevler” sayfasından ayarlanır.',
  'kaynak-degisti': 'Depo listesi bu arada değişmiş. Sayfayı yenileyip yeniden deneyin.',
  korunan: 'Bu klasör tahtanın çalışması için gereklidir; taşınamaz ve silinemez.',
  ad: 'Bu ad kullanılamaz. Ad boş olamaz ve “/” içeremez.',
  icine: 'Bir klasör kendi içine taşınamaz.',
  'kaynak-kaldi': 'Kopyalandı, ama eski yerinden silinemedi.',
  acilmadi: 'Tahtada bunu açacak bir program bulunamadı.',
  degisti: 'Bu klasör artık başka bir yeri gösteriyor. Klasörü yeniden açıp deneyin.',
  'ekran-kilitli': 'Tahtanın ekranı kilitli; şu anda bir şey gösterilemez. Önce kilidi açın.',
  'goruntu-yok': 'Tahtanın görüntüsü daha gelmedi. Biraz sonra yeniden deneyin.',
  'goruntu-yazilamadi': 'Görüntü bilgisayara kaydedilemedi. Diskte yer olduğuna bakın.',
  kilitli: 'Ekran kilitliyken görüntü değiştirilemez. Önce kilidi açın.',
  'geri-dondu': 'Süre dolduğu için tahta önceki görüntüye döndü.',
  'ekran-cok': 'Tahtaya birden çok ekran bağlı. Görüntü ayarı tahtanın başından yapılır.',
  'ekran-yanitsiz': 'Ekran yanıt vermedi. Biraz sonra yeniden deneyin.',
  giris: 'Tahta bu ayarı kabul etmedi; önceki ayar duruyor.',
  gerekli: 'Tahta ya da bu bağlantı buna ihtiyaç duyuyor; buradan durdurulamaz ve silinemez.',
  'uzun-surdu': 'Kayıtlarda arama çok uzun sürdü. Zamanı ya da önemi daraltıp yeniden deneyin.',
  'terminal-cok': 'Çok sayıda terminal açık. Birini kapatıp yeniden deneyin.',
  adres: 'Adreslerden biri doğru değil. IP adresi “192.168.1.50/24” biçiminde yazılır; ağ geçidi aynı ağda olmalı, sabit adreste DNS boş bırakılmamalıdır.',
  'ag-parola': 'Ağın parolası 8 ile 63 karakter arasında olmalıdır.',
  'ag-turu': 'Bu ağ kullanıcı adıyla giriş istiyor; buradan bağlanılamıyor.',
  'ag-denemesi': 'Bir ağ ayarı zaten deneniyor. Önce onu onaylayın ya da geri alın.',
  'ag-suruyor': 'Yeni ağ ayarı daha uygulanıyor. Birkaç saniye sonra yeniden deneyin.',
  'tarayici-baska': 'Tahtada tarayıcılar için başka bir yerden konmuş kurallar var. Üzerine yazılmadı.',
  'duvar-ulasmaz': 'Tahta bu ayarla sunucusuna ulaşamadı; önceki ayar geri geldi.',
  'duvar-geri-dondu': 'Ayar zamanında onaylanamadı ve geri alındı. Yeniden deneyin.',
  'ag-ulasmaz': 'Tahta yeni ayarla sunucusuna ulaşamıyor; ayar kalıcı yapılmadı. DNS ve ağ geçidi adreslerini denetleyin.',
  'ag-yazilmadi': 'Yeni ayar şu anda çalışıyor ama kalıcı olarak yazılamadı. Tahta yeniden başlarsa eski ayarına döner.',
  'ag-donmedi': 'Ağ kartlarından biri önceki ayarına dönemedi. Kayıtlı bağlantılardan birini yeniden kurun.',
  'ag-geri-dondu': 'Süre dolduğu için tahta önceki ağ ayarına döndü.',
  'degisti-disk': 'Bellek bu arada değişmiş. Sayfayı yenileyip yeniden deneyin.',
  'olcum-uzun': 'Bu klasörü ölçmek çok uzun sürdü. İçindeki daha küçük bir klasörü açın.',
  kullanimda: 'Şu anda kullanılıyor. Önce onu kullanan programı ya da bağlantıyı kapatın.',
  'disk-adi': 'Belleğin adı en çok 11 karakter olabilir; Türkçe harf ve işaret içeremez.',
  'son-yonetici': 'Tahtayı yönetebilen başka açık hesap yok. Önce başka bir hesabı yönetici yapın.',
  'acilis-hesabi': 'Tahta açılınca bu hesaba kendiliğinden giriliyor. Önce “Kilit ve güç” sayfasından açılış hesabını değiştirin.',
  'parola-yanlis': 'Parola bu hesabın parolası değil. Hiçbir şey değiştirilmedi.',
  'hesap-kilitli': 'Çok sayıda yanlış deneme yüzünden Windows bu hesabı kilitlemiş. Bir süre sonra yeniden deneyin.',
  'parola-suresi': 'Bu hesabın parolasının süresi dolmuş. Önce “Kullanıcılar” sayfasından yeni parola belirleyin.',
  'acilis-kapandi': 'Parola değişti ama yenisi açılış için saklanamadı. Otomatik giriş kapatıldı; “Kilit ve güç” sayfasından yeniden açın.',
  'microsoft-hesabi': 'Microsoft hesabıyla açılan hesaplarda bu henüz yapılamıyor.',
  'hesap-suruyor': 'Başka bir hesap işlemi sürüyor. Bitince yeniden deneyin.',
  'dosyalar-kaldi': 'Hesap silindi ama dosyalarının bir bölümü silinemedi ve tahtada kaldı.',
  'oturumu-acik': 'Bu hesabın tahtada açık oturumu ya da çalışan programı var. Önce oturumu kapatın.',
  'yazici-adresi': 'Adres 192.168.1.50 gibi yazılır.',
  'yazici-yok': 'Bu adreste yazıcı yanıt vermiyor. Adresi ve yazıcının açık olduğunu kontrol edin.',
  'yazici-tanimsiz': 'Yazıcı bulundu ama tahta onu tanıyamadı. Yazıcı eklenmedi.',
  'yazici-var': 'Bu adda bir yazıcı zaten var. Başka bir ad yazın.',
  'bluetooth-kapali': 'Önce Bluetooth’u açın.',
  'bluetooth-uzak': 'Aygıt artık görünmüyor. Eşleştirme moduna alıp yeniden arayın.',
  'bluetooth-eslesmedi': 'Aygıt eşleşmedi. Eşleştirme moduna alıp yeniden deneyin; yine olmazsa tahtanın başında eşleştirin.',
  'bluetooth-eslesti': 'Aygıt eşleşti ama bağlanamadı. Açık olduğundan emin olup “Bağlan” düğmesine basın.',
  'bluetooth-baglanmadi': 'Aygıta bağlanılamadı. Açık ve tahtaya yakın olduğundan emin olun.',
  'tahta-adi': 'Ad küçük İngilizce harf, rakam ve tireden oluşur; yalnız rakam olamaz, tireyle başlayıp bitemez.',
  'tahta-adi-uzun': 'Windows tahtada ad en çok 15 karakter olabilir.',
  'usb-disk': 'Bu tahta USB diskten çalışıyor. USB bellekler kapatılırsa tahta bir daha açılmaz.',
  'saat-esitlenmedi': 'Tahta internetteki saate ulaşamadı. Okulun ağı izin vermiyor olabilir; bu bilgisayarın saatini verebilirsiniz.',
  'saat-araligi': 'Başlangıç ile bitiş arasında en az 1, en çok 18 saat olmalıdır.',
  'saat-dogru': 'Tahtanın saati internetten ayarlanıyor ve doğru. Elle değiştirilmedi.',
  'hesap-kapali': 'Bu hesap kapalı. Önce “Kullanıcılar” sayfasında yeniden açın.',
  'hesap-parolasiz': 'Bu hesabın parolası yok. Açmadan önce parola belirleyin.',
  'eski-klasor': 'Tahtada bu adda silinmiş bir hesabın dosyaları duruyor. Başka bir hesap adı yazın.',
  'hesap-adi': 'Hesap adı küçük İngilizce harfle başlar; yalnız küçük İngilizce harf, rakam ve tire içerebilir.',
  'hesap-var': 'Bu ad tahtada zaten kullanılıyor. Başka bir hesap adı yazın.',
  'hesap-parola': 'Parola 6 ile 128 karakter arasında olmalıdır.',
  'hesap-gorunen': 'Görünen ad boş olamaz; iki nokta, virgül ve eşittir işareti içeremez.',
  'senaryo-suruyor': 'Tahtada bir senaryo çalışıyor. Bitince yeniden deneyin.',
  'senaryo-adi': 'Bu adda bir senaryo zaten var. Başka bir ad yazın.',
  'senaryo-degisti': 'Senaryolar bu arada değişmiş; üzerine yazılmadı. Yeni liste alındı, yeniden deneyin.',
  'acik-kaldi': 'Kaydedilmemiş çalışma olabileceği için açık kalan var.',
  mesgul: 'Önceki işlem sürüyor. Yarım dakika sonra yeniden deneyin.',
  baglanti: 'Tahtaya bağlı değilsiniz.',
  'tahta-sunucu': 'Tahtaların listesi alınamadı. Bilgisayarın internet bağlantısına bakıp yeniden arayın.',
  'tahta-arac': 'Bu bilgisayarda tahta eklemek için gereken bir program eksik.',
  'tahta-anahtar': 'Bu bilgisayarın tahta anahtarı bulunamadı; tahta eklenemiyor.',
  'tahta-ad': 'Ad 1 ile 40 karakter arasında olmalıdır.',
  'tahta-yaz': 'Tahtaların listesi bilgisayara kaydedilemedi.',
  'tahta-eski': 'Bu tahtadaki TahtaPilot eski. Tahta kendini güncelledikten sonra yeniden deneyin.',
  'tahta-paket': 'Gerekli programlar tahtaya kurulamadı. Tahtanın interneti yavaş ya da başka bir kurulum sürüyor olabilir; birkaç dakika sonra yeniden deneyin.',
  'tahta-kuruluyor': 'Gerekli programlar tahtaya hâlâ kuruluyor. Birkaç dakika sonra yeniden ekleyin; kurulum kaldığı yerden sürer.',
  'tahta-ekleniyor': 'Şu anda başka bir tahta ekleniyor. O bitince yeniden deneyin.',
  'tahta-kendi': 'Bu pencerenin tahtası listeden çıkarılamaz. Önce başka bir tahtaya geçin.',
  'tahta-acik': 'Tahtanın uzaktan giriş hizmeti sınıf ağına açık görünüyor; güvenlik için eklenmedi.',
  'tahta-hazir': 'Tahta hazırlanamadı. Açık ve internete bağlı olduğuna bakıp yeniden deneyin.',
  'tahta-ulasilmadi': 'Tahtaya ulaşılamadı.',
  'tahta-sorulamadi': 'Tahta şu anda yanıt vermiyor. Biraz sonra yeniden deneyin.',
  desteklenmiyor: 'Bu tahta bunu yapamıyor.',
  gecikti: 'Tahta zamanında yanıt vermedi. Biraz sonra yeniden deneyin.',
  'uyku-kablo': 'Bu tahtayı uzaktan uyandırabilecek bağlı bir ağ kablosu yok; uyursa yalnız başından açılır. Bu yüzden uyutulmadı.',
  'uyku-denenmedi': 'Bu tahta uyuyamıyor ya da uykudan iki kez uyanamadı. “Kilit ve güç” sayfasından tahtayı bir kez uyutup uyandırın; sorunsuz uyanırsa bu ayar açılır.',
  'uyandir-bilinmiyor': 'Bu tahtanın ağ kartı bilgisi henüz yok. Tahta açıkken bu programla bir kez bağlanınca kendiliğinden kaydedilir.',
  'uyandir-suruyor': 'Bu tahtaya açılma isteği zaten gönderildi; yanıtı bekleniyor.',
  'uyandir-kimse': 'Okulda ona seslenebilecek açık başka tahta yok. Aynı ağdaki tahtalardan en az biri açık olmalı.',
  'uyandir-gonderilmedi': 'Açık olan tahtalar isteği gönderemedi. Onlar güncellenmemiş olabilir; biraz sonra yeniden deneyin.',
  'uyandir-gelmedi': 'İstek gönderildi ama tahta bağlanmadı. Elektriği kesik, ağ kablosu çıkık ya da USB dönüştürücüye takılı, başka bir ağda ya da uzaktan açılma ayarı kapalı olabilir; tahtayı kendi düğmesinden açın.',
  'tahta-ulasma': 'Tahta hazırlandı ama bağlantı kurulamadı. Biraz sonra yeniden deneyin.',
  kesildi: 'Bağlantı kesildi. Tahtada başlamış bir dosya işlemi ya da senaryo orada tamamlanır.',
}
/** The board's own words help only with these. */
const WITH_DETAIL = new Set(['olmadi', 'program', 'acik-kaldi'])

export function refusal(code: string, detail = ''): string {
  const text = REFUSALS[code] ?? 'İşlem tamamlanamadı.'
  const more = detail.trim().split('\n').at(-1)
  return WITH_DETAIL.has(code) && more ? `${text} (${more})` : text
}

export function why(error: unknown): string {
  return error instanceof Refused ? refusal(error.code, error.detail) : refusal('olmadi')
}
