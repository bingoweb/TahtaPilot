# Pardus ETAP 23 paketi

Tek paket: `tahtapilot` → hizmet (`tahtapilotd`) + kabuk (`tahtapilot-sahne`) + `tp-netprobe`.
Paket üretim betiği **Faz 1 sonunda** yazılır (ROADMAP Adım 1.12). Bu dizindeki dosyalar onun girdileridir.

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
