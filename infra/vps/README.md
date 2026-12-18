# VPS kurulumu (kullanıcı yapar)

Sunucu yalnız `127.0.0.1:8080`'de dinler; internete yalnız **Cloudflare Named Tunnel** ile açılır (ADR 0006).
Ajan bu dosyaları hazırlar ve günceller; VPS'e **bağlanmaz**, komut çalıştırmaz.

## 1. Sunucu
```sh
sudo useradd --system --home /var/lib/tahtapilot-server --shell /usr/sbin/nologin tahtapilot
sudo install -m 0755 tahtapilot-server /usr/local/bin/
sudo install -m 0644 tahtapilot-server.service /etc/systemd/system/
sudo install -m 0640 -o root -g tahtapilot server.env.example /etc/tahtapilot/server.env   # değerleri düzenle
sudo systemctl enable --now tahtapilot-server
curl -s http://127.0.0.1:8080/healthz
```

## 2. Cloudflare Named Tunnel
```sh
cloudflared tunnel login
cloudflared tunnel create tahtapilot
cloudflared tunnel route dns tahtapilot tahta.<alan-adın>
sudo install -m 0644 cloudflared-config.yml.example /etc/cloudflared/config.yml   # tunnel id ve hostname'i düzenle
sudo cloudflared service install
```

## 3. Yedek giriş (workers.dev)
`infra/edge-forwarder/wrangler.jsonc` içindeki `TP_ORIGIN`'i Tunnel adresine ayarla:
```sh
pnpm --filter @tahtapilot/edge-forwarder run deploy
```

## 4. Tahtalara verilecek adres listesi
`/etc/tahtapilot/board.env` → `TP_SERVER_URLS=https://tahta.<alan-adın>,https://tahtapilot-edge.<hesap>.workers.dev`

## 6. Sunucunun imzalı sürümlerle otomatik güncellenmesi (1.20)

Bu bölüm bir kez uygulanır. Uygulayıcı ajan VPS'e bağlanmaz; kurulum kullanıcı veya izin verdiği Claude tarafından yapılır. İlk kurulumdan önce `bingoweb/tahtapilot-releases` deposunda sunucu ve web dosyalarını taşıyan imzalı bir sürüm bulunmalıdır.

Güncelleme aracı imzalı listeyi tahtapilot-releases deposundan, sunucu ve web dosyalarını tahtapilot-sunucu deposundan alır; başka bir depo için TP_SERVER_ASSET_REPO ortam değişkeni kullanılır.

Depodaki kaynaklardan Linux güncelleme aracını derle, ardından bu dosyayı, `packaging/debian/release-key.pub` dosyasını ve `infra/vps/tahtapilot-server*.service`, `infra/vps/tahtapilot-server-update.timer`, `infra/vps/tahtapilot-server-update.path` dosyalarını VPS'e aktar:

```sh
CGO_ENABLED=0 GOOS=linux GOARCH=amd64 go build -o tahtapilot-server-update ./cmd/tahtapilot-server-update
```

VPS üzerinde:

```sh
sudo install -d -m 0755 /opt/tahtapilot-server/releases /etc/tahtapilot-server
sudo install -m 0755 tahtapilot-server-update /usr/local/bin/tahtapilot-server-update
sudo install -m 0644 release-key.pub /etc/tahtapilot-server/release-key.pub
sudo install -m 0644 tahtapilot-server.service /etc/systemd/system/
sudo install -m 0644 tahtapilot-server-update.service /etc/systemd/system/
sudo install -m 0644 tahtapilot-server-update.timer /etc/systemd/system/
sudo install -m 0644 tahtapilot-server-update.path /etc/systemd/system/
```

`/etc/tahtapilot/server.env` içindeki `TP_WEB_DIR` değerini `/opt/tahtapilot-server/current/web` olarak ayarla. Sunucu servisi bundan sonra `/opt/tahtapilot-server/current/tahtapilot-server` programını çalıştırır. İlk sürümü kurup `current` bağlantısını oluşturmadan sunucu servisini ayrıca yeniden başlatma.

```sh
sudo systemctl daemon-reload
sudo systemctl start tahtapilot-server-update.service
curl -fsS http://127.0.0.1:8080/healthz
sudo systemctl enable --now tahtapilot-server-update.timer tahtapilot-server-update.path
```

Güncelleme aracı her iki dakikada bir son imzalı sürümü kontrol eder; geçerli sürüm bildirimi geldiğinde de tetiklenir. Yeni sunucu ve telefon arayüzü birlikte kurulur. Sağlık kontrolü 30 saniye içinde geçmezse önceki sürüme dönülür; veritabanı geçişleri geri alınmaz. Son üç sürüm saklanır.

## 7. Uzaktan öz test

Sunucuda yeniden öz test istemek için:

```sh
sudo -u tahtapilot touch /var/lib/tahtapilot-server/selftest-request
```

Tahta bir sonraki imzalı yoklamada isteği alır. Sonuçları sunucu günlüğünden okumak için:

```sh
journalctl -u tahtapilot-server | grep field
```

## 8. Uzaktan laboratuvar (ADR 0014)

- Laboratuvar `TP_LAB_TOKEN` ile açılır (en az 43 karakter, örneğin `openssl rand -base64 33`). Değişken boşsa laboratuvar kapalıdır.
- Aynı değer yalnız geliştiricinin bilgisayarında `%USERPROFILE%\.tahtapilot\lab-token.txt` dosyasında durur; depoya, tahtaya ve telefona girmez.
- **Anahtarı değiştirmek:** `/etc/tahtapilot/server.env` içindeki `TP_LAB_TOKEN` satırına yeni değeri yazın, `systemctl restart tahtapilot-server` ile sunucuyu yeniden başlatın ve geliştirici bilgisayarındaki dosyayı da güncelleyin. Eski anahtar o anda geçersiz olur.
- Kayıtları okumak: `journalctl -u tahtapilot-server | grep "field lab"`.

## 8. Rust sunucu ve tahta tüneli (ADR 0023)

Rust sunucu (`server/tahtapilot-sunucu`) `127.0.0.1:8090`'da Go sunucusunun önünde durur. Tüneli, telefon ve laboratuvar sayfalarını (`TP_WEB_DIR`) ve güncelleme aynasını kendisi yanıtlar, kalan her isteği Go'ya iletir. Güncellemelerini imzalı sürümle `tahtapilot-server-update` kurar. İlk kurulum elle yapılır:

```sh
install -D -m 0755 tahtapilot-sunucu /opt/tahtapilot-sunucu/tahtapilot-sunucu
install -m 0644 tahtapilot-sunucu.service /etc/systemd/system/
systemctl daemon-reload && systemctl enable --now tahtapilot-sunucu
curl -fsS http://127.0.0.1:8090/v2/front/health && curl -fsS http://127.0.0.1:8090/healthz
```

Ardından `/etc/cloudflared/tahtapilot/config.yml` içindeki servis `http://127.0.0.1:8090` yapılır ve `systemctl restart tahtapilot-tunnel` çalıştırılır. Geri dönmek için yine 8080 yazılır.

Bilgisayarda `~/.ssh/config`:

```text
Host tahta
    HostName tahta
    User root
    IdentityFile ~/.ssh/tahta_ed25519
    IdentitiesOnly yes
    UserKnownHostsFile ~/.ssh/known_hosts_tahta
    # The full id: a prefix could match a second board someone enrolls.
    ProxyCommand tp-tunel 063a03a2853d8881eecd69e5e8a2f7cc863ba7eb1fd3242ecbdb6e83ee57d9c3
    ServerAliveInterval 30
```
