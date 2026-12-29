# VPS kurulumu (kullanıcı yapar)

Sunucu yalnız `127.0.0.1:8080`'de dinler; internete **nginx** ile açılır (ADR 0060, bölüm 5). Cloudflare Named Tunnel geri dönüş için durur (ADR 0006).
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

## 5. Doğrudan giriş (ADR 0060)

Sertifika, ad henüz tüneli gösterirken alınır: önce `nginx-tahtapilot.conf` dosyasının yalnız 80 numaralı kapıdaki bölümü kurulur, tünelin ayarına `cloudflared-config.yml.example` içindeki sertifika satırları eklenir ve tünel yeniden başlatılır (bağlantı yaklaşık 30 saniye kesilir).

```sh
sudo install -d -m 0755 /var/www/tahtapilot-acme
sudo certbot certonly --webroot -w /var/www/tahtapilot-acme -d tahta.<alan-adın> --deploy-hook "systemctl reload nginx"
sudo install -m 0644 nginx-tahtapilot.conf /etc/nginx/sites-available/tahta.<alan-adın>
sudo ln -s /etc/nginx/sites-available/tahta.<alan-adın> /etc/nginx/sites-enabled/
sudo nginx -t && sudo systemctl reload nginx
```

Ardından tahtadan `curl --resolve tahta.<alan-adın>:443:<sunucunun IP'si> https://tahta.<alan-adın>/healthz` ile denenir ve DNS kaydı sunucunun IP'sine, Cloudflare'in aracılığı kapalı olarak çevrilir. Geri dönmek için kayıt yeniden `<TUNNEL-ID>.cfargotunnel.com` adresini gösteren, aracılığı açık bir CNAME yapılır.

## 6. Sunucunun imzalı sürümlerle otomatik güncellenmesi (1.20)

Bu bölüm bir kez uygulanır. Uygulayıcı ajan VPS'e bağlanmaz; kurulum kullanıcı veya izin verdiği Claude tarafından yapılır. İlk kurulumdan önce `bingoweb/tahtapilot-releases` deposunda sunucu ve web dosyalarını taşıyan imzalı bir sürüm bulunmalıdır.

Güncelleme aracı imzalı listeyi tahtapilot-releases deposundan, sunucu ve web dosyalarını tahtapilot-sunucu deposundan alır; başka bir depo için TP_SERVER_ASSET_REPO ortam değişkeni kullanılır.

Güncelleme aracını VPS'in Debian sürümünde derle (`server-update/` klasörüne çıkar), ardından bu dosyayı, `packaging/debian/release-key.pub` dosyasını ve `infra/vps/tahtapilot-server*.service`, `infra/vps/tahtapilot-server-update.timer`, `infra/vps/tahtapilot-server-update.path` dosyalarını VPS'e aktar:

```sh
docker run --rm -v "$PWD:/src:ro" -v "$PWD/server-update:/out" -e CARGO_TARGET_DIR=/tmp/target rust:1.100-slim-trixie \
  sh -euc 'cargo build --release --locked --manifest-path /src/server/Cargo.toml -p tahtapilot-server-update
    install -m 0755 /tmp/target/release/tahtapilot-server-update /out/'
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

## 9. Tahta tüneli (ADR 0023)

Tahtaya SSH ile ulaşan tünel de aynı sunucudadır ve laboratuvarın anahtarıyla açılır.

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
