# ADR 0057: Video, telefondan gelirken tahtada oynamaya başlar

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0019, ADR 0020 §4, `docs/PROTOCOL.md` §10, §12, §13

## Bağlam

Kullanıcı, telefondan gönderilen büyük videolarda çok beklendiğini bildirdi. Bekleme üç işin sırayla yapılmasından geliyordu: telefon dosyanın tamamını sunucuya yolluyor, tahta ancak ondan sonra indirmeye başlıyor, program da ancak dosya tamamlanınca açılıyordu. Yükleme tek istekti; bağlantı bir kez koparsa her şey baştan başlıyordu.

Ölçümler (2026-12-23): tahtalar saniyede yaklaşık 2,6 MB indiriyor. Pardus tahtalarda videoyu açan program VLC'dir. VLC ve mpv, dizini (`moov`) başta olan bir MP4'ü daha gelirken oynatıyor ve süresini doğru gösteriyor. VLC önce dosyanın son baytını okumak istiyor. Parçalı MP4 ve MPEG-TS gelirken oynamıyor; bitmemiş MKV'yi VLC süresiz ve konumsuz gösteriyor.

## Karar

1. **Dosya parça parça gider.** 2 MiB'tan büyük dosya 1 MiB'lık parçalarla, en çok üçü aynı anda gider (`PUT /v1/transfer/{ticket}?piece=N`). Kopan bağlantı yalnız o anda giden parçaları yeniden gönderir.
2. **Tahta gelen kısmı hemen indirir.** İlk parça sunucuya varınca tahta `system.stream` alır ve `GET /v1/board/stream?id=…&from=N` ile o ana kadar geleni çeker. Bütün dosya gelince boyut ve SHA-256 her zamanki gibi denetlenir. Bunu bilmeyen eski tahta sonunda gelen `system.incoming` ile eskisi gibi çalışır.
3. **Telefon videonun dizinini başa alır.** Telefonlar `moov`u sona yazar. Telefon sayfası onu öne taşıyıp içindeki yerleri düzeltir; görüntü yeniden kodlanmaz. Anlamadığı dosyayı olduğu gibi gönderir, o dosya tamamlanınca açılır.
4. **Video, kalanı yetişecekse başlar.** Tahta hızı ölçer; en az 4 saniyelik bölüm gelmişse ve kalan, beşte bir pay bırakılarak video bitmeden gelecekse dosyayı açar. Yetişmeyecekse yetişeceği âna kadar bekler. Böylece başlayan video olağan hızda takılmaz.
5. **Program yine Pardus'un kendi programıdır.** Masaüstü ajanı, oturum klasöründe (`$XDG_RUNTIME_DIR/tahtapilot`) salt okunur küçük bir FUSE klasörü bağlar ve dosyayı oradan `gio open` ile açar. Henüz gelmemiş yeri okuyan program bekletilir. Dosyanın uzaktaki son 64 KiB'ı istenirse sıfır döner; yalnız oynatıcının ilk yoklaması buna rastlar.

## Seçilmeyenler

- **Tahtada yerel bir HTTP adresinden oynatmak:** tahtada dinleyen kapı açmama kuralına aykırı.
- **Videoyu telefonda küçültmek:** küçülen dosyanın dizini ancak iş bitince yazılabildiği için erken oynatmayla birleşmiyor; hızı ve desteği telefona göre değişiyor.
- **Dosya sınırını (90 MB) büyütmek:** sunucunun diskine ve eski tahtaların kabul ettiği sınıra bağlı, ayrı bir karardır.

## Sonuçlar

- Yeni crate: `fuser` (MIT, saf Rust; sistemdeki `fusermount3` ile bağlanır). `fuse3` paketi önerilenlere eklendi; ETAP 23'te kuruludur. FUSE yoksa dosya eskisi gibi tamamlanınca açılır.
- Erken açılan videonun baytları o sırada SHA-256 ile henüz denetlenmemiştir; tahtanın sunucuyla kurduğu TLS bağlantısından gelir. Denetim tutmazsa dosya silinir ve telefon hatayı gösterir.
- `vault/.part` klasörü 0711 oldu: ajan yalnız kendisine adı söylenen dosyayı açabilir, klasörün içini göremez.
- Windows tahtalarda telefonla gönderme olmadığından değişiklik onları etkilemez.
