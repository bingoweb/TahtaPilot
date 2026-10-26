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

## 5. Kapı 0 ölçümü
Tahtada: `./tp-netprobe -urls "$TP_SERVER_URLS" > rapor.md` → `tools/etap-spike/RESULTS.md`'ye ekle.
