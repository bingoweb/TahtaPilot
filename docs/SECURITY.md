# Güvenlik ve Gizlilik

Güven üç şeye dayanır: tahtanın kayıtlı kimliği, öğretmen telefonunun cihaza bağlı anahtarı, sınıfta fiziksel olarak bulunma. **6 haneli kod tek başına hiçbir zaman yetki vermez.**

## 1. Tehdit modeli

| Saldırgan | İstediği | Önlem |
|---|---|---|
| Tahtada öğrenci hesabındaki bir süreç | Eşleştirme bilgisini okuyup kontrolü almak | Loopback HTTP yok; Unix soket + `SO_PEERCRED` + logind etkin oturum kontrolü |
| İnternetteki herhangi biri | Kod tahmini | Kod yalnız tahta onayıyla; IP başına dakikada 5 deneme |
| QR fotoğrafını çeken biri | Sonradan bağlanmak | Davet 60 sn, tek kullanımlık; ilk kez görülen cihaz tahta onayı ister |
| Ağ dinleyicisi | Niyet taklidi | Tüm yollar TLS; tahta tarafında ayrıca Ed25519 imzası |
| Çalınan telefon | Tahtayı yönetmek | Tahtadaki rozet her an görünür, tek dokunuşla düşer; sahip cihaz tahtadan veya yönetim ekranından silinir |
| MEB proxy'si (TLS'i açabilir) | Trafiği okumak/değiştirmek | Öğrenci verisi buluta çıkmaz; zarflar Ed25519 imzalı, değiştirilirse reddedilir (§4.1) |
| Sunucu ele geçirilirse | Öğrenci verisi | Sunucuda öğrenci verisi yok; materyaller teslimden sonra silinir |

## 2. Eşleştirme (ADR 0005: bir tahta = bir sahip öğretmen)

**İlk kez (bir kere):**
1. Tahta, `POST /v1/board/invite` (imzalı) ile 60 sn ömürlü tek kullanımlık davet alır, QR olarak gösterir. Jeton 16 rastgele bayttır; sunucu yalnız SHA-256 özetini saklar; yeni davet aynı tahtanın kullanılmamış davetlerini geçersiz kılar.
2. Telefon ilk açılışta WebCrypto ile **non-extractable** P-256 anahtar çifti üretir, IndexedDB'de tutar.
3. `POST /v1/pair/redeem { invite, devicePublicKey, deviceName }` → `pending_approval`; tahtaya `system` kaynaklı onay kartı gider. Davet tek işlemde tüketilir; bilinmeyen/kullanılmış/süresi geçmiş davet aynı 410'u alır. Onay 5 dk içinde verilmezse eşleştirme düşer. Kayıtlı cihaz yeniden davetle gelirse onaysız `approved` olur.
4. Öğretmen tahtada "Onayla"ya dokunur → cihaz bu tahtanın **sahip cihazı** olur, lease verilir.

**Her gün:** PWA son tahtasını hatırlar. `GET /v1/controller/ws` + cihaz anahtarıyla imzalı meydan okuma (challenge) → lease. QR ve onay yok.

**Kod yolu** (QR okunamazsa): 6 hane + **her zaman** tahta onayı + IP başına dakikada 5 deneme.

**Sahiplik sıfırlama:** yalnız tahtada fiziksel işlem veya yönetim ekranı.

**Telefon yetkisini iptal etme (D35):** Yalnız kayıtlı tahtanın Ed25519 ile imzaladığı, gövdesiz `POST /v1/board/devices/forget` isteği bütün etkin cihazların satırlarını silmeden `revoked_at` alanını doldurur; aynı veritabanı işleminde açık lease `board` nedeniyle sonlandırılır, bekleyen eşleştirmeler reddedilir ve kullanılmamış davetler kaldırılır. Bağlı telefon 4401 ile düşürülür; yeniden bağlanan iptal edilmiş cihaz da 4401 alır. Daemon yalnız doğrulanmış sunucu yanıtından sonra yerel `owner.json` sahiplik işaretini siler. Telefon bu ucu çağıramaz; yeniden eşleşme için tahtada tekrar onay gerekir.

## 3. Tahta istek imzası

Her tahta isteği (enroll hariç) şu başlıkları taşır:

```
X-TP-Board: <boardId>
X-TP-Time:  <unix saniye>
X-TP-Sig:   base64url(ed25519_sign( METHOD "\n" PATH "\n" TIME "\n" hex(sha256(body)) ))
```

Sunucu: saat farkı ≤ 180 sn, imza geçerli, `TIME` sunucunun bu açılışından önce değil ve aynı (boardId, TIME, imza) tekrar edilmemiş.

Adım 1.2 uygulaması:
- `TIME` Unix saniyesine, imza ham 64 bayta dönüştürülerek tekrar anahtarı oluşturulur. Başında `+`/`0` bulunan saat veya alternatif base64 padding bitleri yeni istek sayılmaz. Yolun ham query string'i de imzalanır (`docs/PROTOCOL.md` §9).
- Başlıkların her biri tam bir kez bulunmalıdır. Kayıtsız tahta, hatalı açık anahtar boyu, bozuk/yanlış imza, ±181 sn ve tekrar 401 üretir. Geçerli istek `last_seen_at` alanını günceller; hatalı istek değiştirmez ve geçerli imzanın tekrar kaydını tüketmez.
- Tekrar denetimi eşzamanlı istekler için mutex ile atomiktir; imzalar **6 dakika, son an dahil** bellekte tutulur. 16.384 canlı kayıt dolunca eskisini düşürmek yerine 503 ile reddeder. D2 düzeltmesiyle son kullanma zamanına göre min-heap tutulur: yeni kayıt O(log n), süresi dolanların temizliği kayıt başına bir kez O(log n), yinelenen/dolu önbellek kontrolü temizlik dışında O(1)'dir. Her istekte bütün tablo taranmaz. Doğrulaması daha geç biten eski zaman örnekleri de doğru sırayla temizlenir. Yinelenen istek ömrü uzatmaz veya yeni heap kaydı oluşturmaz. Önbellek süreç ömrüyle sınırlıdır; kalıcı güven kaydı değildir.
- **D2 açılış eşiği:** `Server.New` başında alınan açılış zamanı bu sunucu örneğinde değişmez. İmza doğrulandıktan sonra `time.Unix(TIME, 0)` bu andan önceyse, bellekte kayıt bulunmasa bile 401 verilir; `last_seen_at` veya önbellek değişmez. Açılış zamanı saniye altı hassasiyetiyle karşılaştırılır: aynı saniye içindeki hızlı yeniden başlatmada da eski damga geçmez. Tam saniyeye denk gelen açılışta eşit damga kabul edilebilir; kesirli saniyede istemci sonraki tam saniyede **yeni zaman damgasıyla yeniden imzalayarak** dener. ±180 sn penceresi büyütülmez; açılıştan önceye düşen yavaş istemci saati geçici ret üretebilir.
- **D46 saat düzeltmesi (denetim 2026-10-31-13):** İmzası geçerli fakat ±180 sn dışında kalan istek, sunucu anahtarıyla imzalı 401 `{"error":"clock_skew","serverTime":<ms>}` alır; imzası geçersiz istek eskisi gibi imzasız 401 alır. Bu yanıt tekrar kaydı oluşturmaz ve `last_seen_at`'i değiştirmez. Tahta `clock=1` ile poll ettiğinde imzalı yanıt `serverTime` (ms) taşır. Tahta sistem saatini değiştirmez; farkı yalnız bellekte tutar, isteklerini `şimdi + fark` ile imzalar ve sahneye `clock` çerçevesiyle bildirir. Pencere (±180 sn), tekrar önbelleği ve açılış eşiği değişmez; ağdaki bir saldırgan imzalı zamanı değiştiremez, yalnız yanıtı geciktirebilir.
- **Açılış eşiğinin sınırı:** Önceki sunucu örneğinde kabul edilmiş bir istek, izin verilen ileri saat farkı nedeniyle yeni açılıştan sonraya damgalanmış olabilir. Eşik bu isteği önceki örnekte görülmemiş bir istekten ayıramaz; saat geri alınırsa da benzer sınır vardır. Bu yüzden D2 eşiği bütün yeniden başlatma tekrarlarını kapatmış sayılmaz. Tam koruma için kalıcı replay kaydı veya imzaya sunucu örneği bağlayan bir tasarım kararı gerekir; bu D2 mekanizmasına eklenmedi ve STATUS'ta açık sorudur.
- Yeni tahta kaydı ADR 0011 gereği iki kiptedir: `TP_ENROLLMENT_MODE=code` (varsayılan) veya `open`. `code` kipinde `TP_ACTIVATION_CODE` gerekir; boşken kayıt 503 `enrollment_disabled` ile kapalıdır. Kodun kendisi değil, sabit boylu SHA-256 özetleri karşılaştırılır; kod loglanmaz veya DB'ye yazılmaz. `open` kipinde kod karşılaştırılmaz fakat istek şeması (1–256 karakter kod) korunur; yeni açık anahtar yalnız toplam kayıtlı tahta sayısı `TP_MAX_BOARDS` (varsayılan 200, izinli 1–100000) altındaysa kabul edilir, doluysa 503 `enrollment_full` döner. Mevcut açık anahtar aynı kimlikle yeniden kaydedilebilir. Tahta tarafındaki `TP_ACTIVATION_CODE=open` gizli değildir; üretim sunucusunun açık kipi kullanıcı/Claude tarafından dağıtımda etkinleştirilir. İstekler `CF-Connecting-IP` başına dakikada 5 denemeyle sınırlıdır. IPv4-mapped IPv6 aynı kovadır; eksik/bozuk başlık ortak kova kullanır. `RemoteAddr` ve `X-Forwarded-For` kullanılmaz. Bu güven yalnız loopback dinleyicisi + Named Tunnel düzeni içindir ([Cloudflare başlık belgesi](https://developers.cloudflare.com/fundamentals/reference/http-headers/#cf-connecting-ip)). IP yalnız o dakika için bellekte tutulur; loglanmaz ve saklanmaz.
- Sunucu kendi Ed25519 anahtarını `TP_DB` yanındaki `server_key.json` içinde **0600** saklar. İlk yazma fsync edilmiş geçici dosyanın atomik hard link yayınıdır; eşzamanlı başlangıç mevcut anahtarı değiştiremez. Yeniden başlatmada aynı anahtar yüklenir. Bozuk dosya, sembolik bağ, Linux'ta farklı izin veya DB hatasında sunucu başlamaz; sessiz anahtar yenileme yoktur.

### Sunucu yanıt imzası (Adım 1.4)

Sunucu 200 (poll), 204 (events) ve 409 (`cursor_ahead`) yanıtlarında tek `X-TP-Server-Sig` başlığı gönderir. Kanonik dize:

`"tahtapilot-response-v1\n" + METHOD + "\n" + REQUEST_URI + "\n" + X-TP-Board + "\n" + X-TP-Time + "\n" + X-TP-Sig + "\n" + STATUS + "\n" + hex(sha256(body))`

`METHOD` büyük harflidir; `REQUEST_URI` ham query'yi içerir; `X-TP-Board`, `X-TP-Time` ve `X-TP-Sig` imzalı isteğin başlıklarıdır. İsteğin imzası yanıta bağlandığı için (denetim 2026-10-28, D6) aynı saniyede aynı imleçle poll yapan başka bir tahtanın yanıtı araya giren bir vekil tarafından bu tahtaya verilemez. Bu baytlar kalıcı sunucu Ed25519 özel anahtarıyla imzalanıp padding'siz base64url olarak sunulur. Farklı yol, imleç, zaman veya gövdeye ait yanıt yeniden kullanılamaz. Tahta paketle gelen güvenilir açık anahtarla imzayı doğrular; eksik, birden fazla veya yanlış imzada imleç ilerlemez. Diğer 4xx/5xx yanıtları (409 hariç) imzasızdır; proxy HTML hata gövdesi güvenilir sayılmaz. Tüm yanıtlar `Cache-Control: no-store` taşır; TLS pinning eklenmez.

## 4. Lease

- Lease yalnız tahtanın **sahip cihazlarından** birine verilir. Aynı anda tek lease; ikinci sahip cihaz bağlanınca ilki düşer ve bilgilendirilir.
- Kalp atışı 30 sn; 2 dk sessizlikte düşer; cihaz dönünce otomatik yeniden alınır. Zamanla bitmez.
- Sabitler: `LeaseHeartbeat = 30 * time.Second`, `LeaseTimeout = 2 * time.Minute`, `LeaseSweepInterval = 15 * time.Second`. Devir ilk lease'i `replaced` ile kapatır; ilk cihaz Adım 1.10a'da bilgilendirilir. Diğer bitiş nedenleri `timeout`, `phone`, `board`.
- Lease durumu `BoardState.controller` ile tahtada **her zaman görünür**; rozete dokunmak lease'i düşürür.

## 4.1 MEB ağı ve TLS (ADR 0006)

- Tahta yalnız kendi sunucusuna çıkar: önce doğrudan (ADR 0060), olmazsa Cloudflare üzerinden; uç noktalar `TP_SERVER_URLS` sırasıyla denenir.
- TLS **pinning yapılmaz**; sistem güven deposu kullanılır (MEB kök sertifikası araya girebilir).
- Bu yüzden TLS gizlilik ve bütünlük için **yeterli sayılmaz**: tahta istekleri Ed25519 ile imzalı (§3), sunucunun tahtaya yanıtları sunucu anahtarıyla imzalı (Faz 1). Güvenilen sunucu açık anahtarı **paketle gelir** (ADR 0007); enroll yanıtındaki değer yalnız onunla eşleşirse diske yazılır.
- Proxy'nin görebileceği şeyler: ders materyali, niyet tipleri. Göremeyeceği/değiştiremeyeceği: imzalı zarfların içeriği (değiştirirse imza bozulur).

Adım 1.3/D4 tahta istemcisi, enroll yanıtındaki `boardId` değerinin kendi kalıcı açık anahtarının SHA-256 özeti olduğunu, sunucu açık anahtarının ortak sözleşmeye uyduğunu ve **paketle gelen `TP_SERVER_PUBKEY` ile ham 32 baytta `subtle.ConstantTimeCompare` kullanılarak eşleştiğini** kontrol eder. Eksik/bozuk/kanonik olmayan beklenen anahtar, ağ isteği veya kimlik dosyası yazımı öncesinde yapılandırma hatasıdır; geliştirme modu istisna değildir. Yanlış sunucu anahtarı yapılandırma/güven hatasıdır ve kayıt dosyası oluşturulmaz.

`server_key.json` içinde yalnız bu iki açık alan bulunur; aktivasyon kodu ve özel anahtar yazılmaz. Çevrimdışı açılışta da kaydın sunucu anahtarı paket anahtarıyla eşleşmelidir. Linux'ta kayıt dosyası 0600 olmalı ve normal dosya olmalıdır; sembolik bağ, bozuk kayıt veya kayıp/uyuşmayan yerel kimlik hatadır. Böyle bir hata otomatik yeniden kayıt, eski kaydı silme veya güven anahtarı değişimi başlatmaz.

Paket girdisi `packaging/server-pubkey.txt`, açık anahtar olduğu için commit edilir. Derleyici bunu otomatik `board.env` içine gömer; kullanıcıdan anahtar/ayar istenmez. Gerçek sunucu anahtarı Adım 0.2'de doğrulanmış sunucudan geliştirici tarafından yalnız okunarak alınana kadar paket girdisi **GELİŞTİRME** uyarılıdır. Geliştirme anahtarıyla üretilen paket gerçek sunucunun kimliğini doğrulamış veya üretime hazır sayılmaz. Kayıt yanıtının alanları değişmedi; yanıt imzasını doğrulayan taşıyıcı Adım 1.4'tedir.

Kayıttan önce seçilen sağlık yanıtı TahtaPilot ürün işaretini taşımalıdır; bu kontrol kriptografik sunucu doğrulaması yerine geçmez. İstekler yönlendirme izlemez; URL içinde kullanıcı bilgisi, yol, query veya fragment kabul edilmez. HTTP yalnız geliştirme loopback adreslerinde mümkündür. TLS sertifika denetimi sistem güven deposundadır; pinning/özel CA/denetimi kapatan kod eklenmedi. Kayıt için sağlık yoklaması ve POST toplam 10 sn ile, yanıtlar 4096 bayt ile sınırlıdır. Upstream hata gövdeleri koda/loga yansıtılmaz; kodu geri yansıtan bir hata yanıtı da kimlik bilgisini sızdırmaz.

## 5. Hizmet ↔ masaüstü ajanı

- `/run/tahtapilot/sahne.sock`, sahibi hizmet, mod `0666`. Ajan oturumu açan masaüstü kullanıcısı olarak çalıştığı için dosya izni kapı **olamaz**; kapı aşağıdaki kontroldür.
- Hizmet bağlanan sürecin uid'ini `SO_PEERCRED` ile alır; logind'den **etkin grafik oturumun** uid'i ile karşılaştırır. Eşleşmezse bağlantıyı kapatır ve loglar. Etkin oturum `loginctl show-seat seat0` → `show-session` ile okunur; yalnız `Type=x11`, `Class=user`, `Active=yes`, `Remote=no`, `State=active` kabul edilir; her hata (komut yok, zaman aşımı 2 sn, beklenmeyen çıktı) reddedir.
- Aynı anda tek ajan bağlantısı.

## 6. Dosyalar (Faz 2)

- İzin listesi: `contracts/README.md` ve `MATERIAL_EXTENSIONS` (Adım 2.1) — PDF; Office (`docx doc odt rtf txt pptx ppt ppsx odp xlsx xls ods`); görsel (`jpg png webp gif`); video (`mp4 webm mov`); ses (`mp3 m4a wav ogg`). İçerik imzası (sniff) **ve** uzantı birlikte kontrol edilir.
- Boyut akış sırasında sayılır; `Content-Length`'e güvenilmez.
- İndirme SHA-256 ile doğrulanır; uyuşmazsa dosya silinir, açılmaz.
- Ajan yalnız kasa dizinindeki dosyaları açar; bağlantıyı tarayıcıya verir, kendisi içerik çekmez.
- Materyal kasası `/var/lib/tahtapilot/vault/` 0755, içindeki tamamlanmış dosyalar 0644 izinlidir. Daemon `tahtapilot` kullanıcısıyla çalışır; kimlik ve kayıt dosyaları 0600 kalır.

## 7. Veri ilkeleri

| Sınıf | Örnek | Nerede |
|---|---|---|
| Bulutta kalıcı | Tahta açık anahtarı, cihaz açık anahtarı ve görünen adı, teslim kayıtları | Sunucu SQLite |
| Bulutta geçici | Aktarılan dosya | Spool, teslim sonrası veya TTL ile silinir |
| Yalnız tahtada | Materyaller (7 gün) | `/var/lib/tahtapilot` |
| Hiç tutulmaz | Soyad, öğrenci numarası, fotoğraf, not | — |

Loglar: kişi adı, dosya adı, IP'nin tamamı loglanmaz. Cihaz ve tahta kimlikleri kısaltılmış (ilk 8 karakter) yazılır.

## 8. Signed automatic board releases (1.17)

- The updater runs as a separate root `Type=oneshot` systemd unit. The board daemon and the desktop agent have no package-install privileges of their own (the lab's root command, §11, is the one exception). No password prompt, polkit invocation or shell command is used during updates (ADR 0012).
- `/usr/share/tahtapilot/release-key.pub` is a packaged, single-line, canonical base64url Ed25519 trust anchor. A missing, malformed or wrong key prevents an update. The updater checks the Ed25519 signature of the exact raw `manifest.json` bytes before JSON decoding; unknown fields and invalid version/package names are rejected.
- Only a SHA-256-matching package with the exact signed filename and size can reach `apt-get install`. Manifest and signature responses are limited to 4 KiB and 256 bytes, packages to 300 MiB. HTTP failures or invalid signatures fall back to the next configured source without disabling TLS verification. No GitHub token, API endpoint or remote command is trusted.
- System commands are limited to fixed `dpkg-query`, `apt-get` and `systemctl is-active tahtapilotd` invocations; `DEBIAN_FRONTEND=noninteractive` and a fixed PATH are used. System packages are upgraded by the separate `--system` round, only while the board is not in use.
- The daemon's atomic 0644 status file contains only the current build version and Unix timestamp. After an update, the updater requires a running service and matching fresh daemon version. A failed version is persisted in a root-owned 0600 state file; rollback uses the cached previous package if available. The updater never considers an unreported or stale daemon version healthy.
- The update wake-up file only triggers a new manifest check; it does not carry a command or trusted URL. After an update the package's `postinst` replaces the running desktop agent.

## 9. GitHub release webhook authentication (1.17b)

- `TP_UPDATE_HOOK_SECRET` is optional; when absent, `POST /v1/update/hook` returns 404. When configured it must contain at least 32 characters and is kept exclusively in the external server environment, never in source control or logs. The webhook that was configured separately remains disabled until the new server build is deployed.
- The webhook verifies HMAC-SHA256 against the exact raw request body with `hmac.Equal` and requires a lowercase 64-hex `X-Hub-Signature-256` value. An invalid or missing signature returns 401 without triggering any update; body reads stop at 1 MiB; the per-IP limiter allows 30 requests per minute. Logs contain only the event type, action and release tag, not the secret, signature or payload.
- A verified published, released or edited `vA.B.C` tag increments an atomic in-memory value and wakes existing signed board polls; the webhook never writes a DB row and has no authority to supply a command, URL or file. Every board independently verifies its signed poll response, atomically writes only the decimal update value to its runtime wake-up file, and delegates package verification and installation to the separate root updater. The daemon service preserves its runtime directory across restarts (`RuntimeDirectoryPreserve=yes`).

## 10. Board self-test reports and GitHub commit status (1.19)

- `POST /v1/board/report` requires the existing signed board request authentication and replay prevention. The body is limited to 16 KiB and strictly validated; report details are capped at 120 characters and include no personal data, paths, addresses or secrets. The server retains at most 50 reports per board in the SQLite database.
- The self-test runs inside the board service and asks the desktop agent; it starts no other program and does not itself authorize package rollback.

## 11. Uzaktan laboratuvar (ADR 0014, Adım 1.31)

- **Erişim:** `/v1/lab/*` yalnız `TP_LAB_TOKEN` (en az 43 karakter) ile açılır; karşılaştırma iki tarafın SHA-256 özeti üzerinde sabit zamanlıdır. Değişken boşsa laboratuvar tamamen kapalıdır (404). Deneme sayacı yoktur (sahibin kararı, ADR 0023); 43 karakterlik rastgele bir anahtar denenerek bulunamaz. Anahtar hiçbir zaman günlüğe yazılmaz; her yetkili çağrı yalnız `field lab` satırını (işlem, tahtanın ilk 8 karakteri, tür) yazar.
- **Yönetici komutu (karar 2026-12-17):** Tahta sahibinin kararıyla laboratuvar tahtada her komutu yönetici (root) olarak çalıştırabilir: `root` türü `{cmd, timeoutS}` (en fazla 4096 bayt, 1–300 sn) taşır. Bir izin listesi yoktur. Ağa açık tahta hizmeti yetkisiz çalışır, ama `tahtapilot` kullanıcısı olarak çalışan her kod artık root yetkisine eşdeğerdir (ADR 0009'un ayrı yetki sınırı bu yol için bilerek kaldırıldı). Komutu, `tahtapilot-root.socket` üzerinden her bağlantı için başlayan ayrı `tahtapilot-root` yardımcısı çalıştırır. Soket 0660 root:tahtapilot'tur, yardımcı da karşı tarafın root ya da `tahtapilot` kullanıcısı olduğunu denetler. Sunucu `root` komutunu bir kez teslim eder, hiç yeniden göndermez. Her komut çalışmadan önce sistem günlüğüne yazılır. Süresi dolan komutun bütün süreç grubu durdurulur. Bu yetkinin bedeli şudur: laboratuvar anahtarını ele geçiren kişi tahtada tam yetki kazanır. Anahtar yalnız geliştirici bilgisayarında ve sunucuda durur.
- **Başka bilgisayarlar (ADR 0059):** sahibinki dışındaki bir bilgisayar laboratuvar anahtarını bilmez. Kendi Ed25519 anahtarını üretir; sahibi, ekrandaki kodla onu içeri alana kadar yalnız `POST /v1/computer/hello` yanıtı alır. İçeri alınınca `/v1/lab/*` ve tünel isteklerini §3'teki gibi imzalar; saat farkı ve tekrar koruması aynıdır, sunucu yanıtlarını da imzalar. `computers` yolları ve dosya yükleme ona kapalıdır, tahtalardaki yetkisi tamdır. `tp-lab computer remove` erişimini keser ve açık tünellerini kapatır. Onaysız istekler adres başına dakikada 10, toplam 5000 bekleyen ve 24 saat ile sınırlıdır; imzaları tahtaların tekrar belleğine girmez.
- **Diğer türlerde serbest komut yok:** Sunucu yalnız sabit tür listesini kabul eder; `intent` yalnız telefonun niyetlerine izin verir (`lease.end`, `power.*`, `screen.lock` ve `system.*` yasaktır; tahtayı kapatmak ya da ekranı kilitlemek telefonda öğretmenin onayıyla kalır). `screen.tap` ekranda görünen düğmelere basabildiği için bu yasak bir yetki sınırı değildir; laboratuvar tahtada zaten yöneticidir. Laboratuvar telefonun kirasına dokunmaz.
- **Görüntü yükleme sınırı (P-27):** Yalnız `POST /v1/board/lab/shot` 4 MiB gövde kabul eder; tahta kimliği gövde okunmadan önce doğrulanır, imza, saat farkı ve tekrar koruması değişmez.
- **Saklama:** Ekran görüntüleri 24 saat, laboratuvar komut kayıtları 30 gün tutulur; saatlik temizlik ve sunucu açılışında silinir. Görüntüler başka hiçbir yere gönderilmez.
- **Tahta tüneli (ADR 0023):** Bilgisayar `/v2/tunnel/lab/{tahta}` yolunu aynı lab anahtarıyla açar. Bu yolda deneme sayacı yoktur, çünkü sahip anahtardan başka engel istemedi. Tahtanın tünel bağlantıları öteki tahta istekleri gibi imzalıdır. Sunucu, başlamadan önce atılmış imzaları da reddeder. Tahta bir akışı yalnız sunucu anahtarıyla imzalı, kendi kimliğine bağlı, saati geçerli ve daha önce görülmemiş bir `open` iletisiyle açar. Akış yalnız tahtanın kendi SSH sunucusuna (`127.0.0.1:22`) gider. SSH parolasız, yalnız anahtarla girilir. Bilgisayar tahtanın ana makine anahtarını sabit tutar. Böylece MEB vekil sunucusu TLS'i açsa da yalnız şifreli SSH görür. Uzak masaüstü bir port açmaz: `x11vnc`, yalnız kökün bağlanabildiği bir Unix soketinde dinler ve oraya SSH'nin içinden ulaşılır. Bilgisayardaki görüntüleyici (`computer/tahta-ekran`) de port açmaz; bilgisayarın panosunu yalnız kullanıcı yapıştırınca gönderir.
- **Yönetim ekranı (ADR 0025):** `tahtapilot-yonetim` root olarak çalışır, ama yalnız `ssh tahta` başlatınca; ağ dinlemez ve bağlantıyla birlikte biter. Yetkisi SSH anahtarınınkinden fazla değildir. Bilgisayardaki sayfalar programın içindedir, dışarıdan hiçbir şey yükleyemez ve başka adrese gidemez. İçindeki terminal `root` kabuğudur (ADR 0029): bu programı açabilen kişi tahtada her şeyi yapabilir; bilgisayarın oturumu kilitli tutulur.
- **Ağ ve bellekler (ADR 0030):** kablosuz ağın parolası yalnız `root`un okuduğu dosyadadır, kayıtlara ve komut satırına yazılmaz. Biçimlendirme yalnız takılıp çıkarılan bellektedir. Hesapların açılış dosyaları o hesabın yetkisiyle okunur.
- **Hesaplar (ADR 0031):** parola yalnız `chpasswd` programının girişine yazılır; kayıtlarda, komut satırında ve hata iletilerinde yer almaz. `root` ve hizmet hesapları buradan değişmez, son yönetici hesabı korunur.
- **Otomatik giriş (ADR 0028):** kapalı gelir. Açıkken tahtayı açan herkes seçilen hesabın dosyalarına parolasız ulaşır; parola hiçbir yere yazılmaz, `sudo` sormayı sürdürür.
- **Zamanlanmış görevler (ADR 0024):** `tahtapilot-gorev` root olarak çalışır, ağ dinlemez ve ayarını yalnız root değiştirebilir. Kullanıcı klasörlerinde silmeyi klasörün sahibinin yetkisiyle yapar, sembolik bağlantıları izlemez. Akşam kapanması (ADR 0027) kapalı gelir ve tahta kullanılırken, telefon bağlıyken ya da kurulum sürerken tahtayı kapatmaz.
- **Tahta ayarları (ADR 0027):** Ses ve görüntü ayarları ekrandaki oturumun yetkisiyle yapılır, root o kullanıcının dosyalarına kendisi yazmaz. Yalnız tahtanın bildirdiği aygıt, çözünürlük ve güç biçimi adları kabul edilir.

## 12. HTTP güvenlik başlıkları (D127)

- Tüm HTTP yanıtları `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cross-Origin-Opener-Policy: same-origin` ve `Permissions-Policy: camera=(self), microphone=(), geolocation=(), payment=(), usb=()` başlıklarını taşır.
- Yalnız HTML yanıtları `Content-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; font-src 'self'; connect-src 'self'; worker-src 'self'; manifest-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'` başlığını taşır.
