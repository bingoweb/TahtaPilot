# Pardus ETAP 23 paketi

Tek paket: `tahtapilot` → hizmet (`tahtapilotd`) + kabuk (`tahtapilot-sahne`) + `tp-netprobe`.
Paket üretim betiği **Faz 1 sonunda** yazılır (ROADMAP Adım 1.12). Bu dizindeki dosyalar onun girdileridir.

D4/ADR 0007 için sunucu güven anahtarını hazırlayan `server-key.mjs` şimdiden ortaktır: `packaging/server-pubkey.txt` dosyasındaki tek kanonik 32 bayt açık anahtarı doğrular ve `board.env.example` içindeki `TP_SERVER_PUBKEY` alanına otomatik koyar. Eksik/boş/bozuk anahtarda paket üretimi başarısızdır. Tauri `beforeBundleCommand` kancası dosyayı üretir; `.deb` dosya eşlemesi `/etc/tahtapilot/board.env` içine alır. Saha derleme betiği ayrıca en başta anahtarı doğrular. Son ürünün 1.12 paketleyicisi aynı hazırlayıcıyı kullanmalıdır; bu ekleme henüz Go hizmetini paketleyip etkinleştirmez.

Gerçek Adım 0.2 sunucusunun açık anahtarı yalnız okunarak doğrulanana kadar kaynak ve üretilen dosyada **GELİŞTİRME** uyarısı bulunur. Doğrulanmış anahtara geçiş ve paket üretimi geliştiricinin işidir; öğretmen anahtar/URL/ayar girmez. Özel anahtar bu dosyaya yazılmaz. Önceden kaydedilmiş farklı anahtar yeni paketle otomatik değiştirilmez.

Geliştirici kontrolleri: `node --test packaging/debian/server-key.test.mjs`; gerçek `.deb` kurulum testleri üretilen dosyadaki anahtarı paket girdisiyle karşılaştırır. Saha paket testi varsayılan `tools/etap-spike/dist/field-app` yolunu veya yalnız geliştirici testinde `TP_FIELD_PACKAGE_DIR` yolunu kullanır.

| Dosya | Hedef |
|---|---|
| `tahtapilotd.service` | `/lib/systemd/system/tahtapilotd.service` |
| `tahtapilot-sahne.desktop` | `/etc/xdg/autostart/` ve `/usr/share/applications/` |
| `board.env.example` | `/etc/tahtapilot/board.env` (conffile) |
| `postinst` | Hizmeti etkinleştirir |

Kurallar:
- `DynamicUser=yes`; kimlik `/var/lib/tahtapilot/identity.json` (0600).
- Soket `/run/tahtapilot/sahne.sock`, mod 0666 (dizin 0755). Dosya izni kapı **değildir**: her bağlantıda `SO_PEERCRED` + logind etkin grafik oturum kontrolü yapılır (docs/SECURITY.md §5). Kullanıcıları gruba eklemek gibi çözümler kullanılmaz.
- Paket kurulum/kaldırmada `/var/lib/tahtapilot` korunur (purge hariç).
- `.deb` Docker'da Debian 12 ile üretilir ve temiz Debian 12 container'da kurulum smoke testinden geçer.
