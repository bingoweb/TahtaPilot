# Tahta ekranı

Sınıf tahtasının ekranını bilgisayarda bir pencerede gösterir; fare, klavye ve pano tahtada çalışır. Görüntü tahtadaki `x11vnc`'den SSH'nin içinden gelir (ADR 0023). Program port açmaz, adres ya da anahtar bilmez: `~/.ssh/config` içindeki `Host tahta` kaydını kullanır.

## Kurulum

```powershell
cargo install --locked --path computer/tahta-ekran
```

Ardından `tahta-ekran` komutu ya da masaüstüne konan kısayolu pencereyi açar.

## Kullanım

- F11 tam ekranı açar ve kapatır. Pencereyi kapatmak bağlantıyı bitirir.
- Bağlantı koparsa program kendiliğinden yeniden bağlanır; beklemeden denemek için "Şimdi dene" düğmesi ya da Enter kullanılır.
- Bilgisayarda kopyalanan metin, tahtada Ctrl+V'ye basınca gider. ı, ş, ğ gibi harfleri içeren metin harf harf yazılır.
- Tahtada kopyalanan metin bilgisayarın panosuna gelir.
- Bağlantının neden koptuğu `%LOCALAPPDATA%\TahtaPilot\tahta-ekran.log` dosyasına yazılır.
- Windows tuşu, Alt+Tab ve Alt+F4 bilgisayarda kalır.

## Deneme

`TP_EKRAN_COMMAND`, ssh komutunun yerine geçer: giriş ve çıkışından RFB konuşan herhangi bir program olabilir.

Yazı tipi IBM Plex Sans'tır (`assets/IBM-Plex-Sans-OFL.txt`).
