# TahtaPilot uzaktan laboratuvar

Bu araç, açık olan sınıf tahtalarında okulun MEB ağına yerel bağlantı kurmadan geliştirici testleri yapar. Tahta, mevcut imzalı bağlantısı üzerinden komutları alır. Görüntü almak veya komut çalıştırmak için tahtada yeni bir ağ portu açılmaz. Testler ekranda bir laboratuvar işareti göstermez.

## Erişim

Laboratuvar erişim anahtarı yalnızca geliştirici bilgisayarında `%USERPROFILE%\.tahtapilot\lab-token.txt` dosyasında (Linux/macOS: `~/.tahtapilot/lab-token.txt`) veya `TP_LAB_TOKEN` ortam değişkeninde tutulur. Sunucudaki anahtar ile aynı olmalıdır. Anahtarı komut satırında yazmayın, raporlara, ekran görüntülerine veya depoya eklemeyin. Sunucu değiştirilecekse `TP_LAB_URL` kullanılabilir; aksi hâlde `https://tahtapilot.taylansoylu.tech` seçilir.

Komutlar proje kökünden `go run ./cmd/tp-lab` ile kullanılır. `--board` değeri listede görünen tam tahta kimliği veya ilk sekiz karakteridir. Verilmezse en son görülen **çevrimiçi** tahta seçilir. Aşağıdaki `12345678` örnektir; kendi tahta kodunuzla değiştirilir. `--json` sunucu yanıtını JSON olarak gösterir; erişim anahtarını göstermez.

## Komutlar

```powershell
go run ./cmd/tp-lab boards
go run ./cmd/tp-lab --board 12345678 info
go run ./cmd/tp-lab --board 12345678 logs --lines 200
go run ./cmd/tp-lab --board 12345678 journal --lines 200
go run ./cmd/tp-lab --board 12345678 field --hours 24
go run ./cmd/tp-lab --board 12345678 state
go run ./cmd/tp-lab --board 12345678 selftest
go run ./cmd/tp-lab --board 12345678 intent screen.view '{"live":false}'
go run ./cmd/tp-lab --board 12345678 send tools/etap-spike/fixtures/content/ornek.docx
go run ./cmd/tp-lab --board 12345678 shot -o shots/tahta.jpg
go run ./cmd/tp-lab --board 12345678 live --seconds 60 -o shots/canli
go run ./cmd/tp-lab --board 12345678 run tools/lab/scenarios/smoke.json
go run ./cmd/tp-lab --board 12345678 root -- systemctl status tahtapilotd
go run ./cmd/tp-lab --board 12345678 root --timeout 300 -- apt-get -y install paket
```

`root`, komutu tahtada yönetici (root) olarak `bash -c` ile çalıştırır. Önce çıktıyı, sonra hata çıktısını yazar ve komutun kendi çıkış koduyla biter. Seçenekler komuttan önce gelir; `--` sonrası olduğu gibi komuttur. Süre varsayılan olarak 60 saniyedir, en fazla 300 saniye olabilir. Süre dolarsa komutun bütün süreç grubu durdurulur. Daha uzun bir iş için komut `systemd-run` ile arka plana verilir. Her komut tahtanın sistem günlüğüne yazılır (`journal`).

`journal`, tahta servisinin ve güncelleyicilerin bu açılıştaki sistem günlüğünü getirir; servis yeniden başlasa da önceki çalışmanın satırları buradadır.

`field`, sunucunun son saatlerde ölçtüğü onay sürelerini, kopmaları ve öz sınamaları özetler; Kapı 1 ölçümleri buradan okunur.

`shot` tam ekran JPEG'ini, `live` en fazla 10 dakika boyunca her 3 saniyede gelen farklı kareleri kaydeder. `live --seconds 0` canlı izlemeyi durdurur. Ekran görüntüleri diske **yalnızca geliştiricinin belirlediği çıktı klasöründe** yazılır. Başarısız bir komut kendiliğinden ikinci kez gönderilmez.

## Hazır senaryolar ve raporlar

- `tools/lab/scenarios/smoke.json`: Tahta bilgisi, ekran görüntüsü, masaüstü ajanının yanıtı (model 2) ve günlükler.
- `tools/lab/scenarios/content.json`: Word ve video örnekleri Pardus programlarında; sonraki sayfa, oynatma ve kapatma.
- `tools/lab/scenarios/pardus.json`: Sununun tam ekran gösterimi, öndeki programı kapatma ve uygulama açma.
- `tools/lab/scenarios/kapi2.json`: PDF, fotoğraf, Word, PowerPoint ve video için onar gönderim; her türde en az dokuz başarılı deneme.

`run` komutu her adımı sırayla çalıştırır; normal bir adım başarısız olduğunda durur ve yine de `report.md` üretir. `repeat` adımı, belirtilen deneme sayısını tamamlar; başarı eşiğine ulaşamazsa senaryo başarısız sayılır ancak sonraki bloklar çalışır. Çıktılar varsayılan olarak `var/lab/<yyyyMMdd-HHmmss>-<senaryo-adı>/` içine yazılır; `run … -o <klasör>` ile yer seçilebilir. Görüntüler `NN-<ad>.jpg` biçiminde kaydedilir.

`report.md` dosyasında tahta kodu, sürüm, Türkiye saati, her adımın **geçti/kaldı** sonucu ve süresi, görüntü dosyaları ve başarısızlık durumunda son 50 günlük satırı bulunur. `until` adımı tahta durumunu 500 milisaniyede bir denetler; `no_state` yanıtında süresi dolana kadar bekler. `expect` aynı yanıtı başarısız sayar. Süre belirtilmeyen `until` adımları için varsayılan 30 saniyedir.

Eksik anahtar çıkış kodu 2; çevrimiçi tahta bulunamaması çıkış kodu 3; diğer hatalar ve başarısız senaryolar çıkış kodu 1 üretir.

`kapi2.json` senaryosunda PDF 5 MiB, video 20 MiB boyutuna tamamlanır. Gönderilen dosyalar her denemede benzersizdir; geçici kopyalar gönderimden sonra silinir. `$sent` yalnızca son gönderilen içerik kimliğiyle eşleşir; `maxMs` bekleme süresinin kabul sınırıdır. Rapor, her tekrar bloğu için başarı sayısı ve p50/p95 sürelerini gösterir. Bu ölçüm sunucudan tahtaya olan yolu kapsar; telefonun mobil veri bağlantısı ayrıca sınanır.
