# Fly.io yedek girişi

Tahtanın sunucuya ulaştığı üçüncü adres: `https://tahtapilot-edge.fly.dev` (ADR 0006 Ek). `workers.dev` yönlendiricisi gibi mantıksızdır: her isteği, WebSocket yükseltmeleri dahil, `TP_ORIGIN` adresine (Tunnel alan adı) yalnız `Host` başlığını değiştirerek iletir. Kimlik doğrulama tahta ile sunucu arasında uçtan uca imzalıdır. `/__edge/health` yalnız Fly.io'nun sağlık denetimine yanıt verir.

## Yayımlama

```powershell
cd infra/fly-edge
fly deploy --remote-only --ha=false
```

Derleme Fly.io'nun uzak derleyicisinde yapılır; üretimde TLS sağlayıcısı aws-lc-rs'tir. Windows'ta geliştirme ve sınama ring ile derlenir. Uygulama `tahtapilot-edge` adıyla kişisel hesapta, Frankfurt bölgesinde tek makinede sürekli çalışır ve 1000 bağlantıya kadar kabul eder. Yayımlama sırasında açık bağlantılar bilerek beklenmeden kesilir; tahta o birkaç saniyede listedeki diğer iki adresten devam eder.

## Sınama

```powershell
cargo test --manifest-path infra/fly-edge/Cargo.toml
```
