# ADR 0036: Olaylar ve uzaktan yapılanların kaydı

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan tam yönetimi)
- Tamamladığı: ADR 0025 (yönetim ekranı)

## Bağlam

"Tahta dün neden kapandı?", "ağ ne zaman kesildi?", "belleği kim taktı?" sorularının yanıtı tahtanın günlüğünde var ama binlerce satırın içinde. Yönetim ekranından yapılan değişiklikler ise hiçbir yere yazılmıyordu.

## Karar

1. **Yeni bir kayıt tutulmaz; systemd günlüğü okunur.** Oturumlar, takılan USB aygıtları, ağ kesintileri, hata veren hizmetler, bellek yetmediği için kapatılan programlar, güç düğmesi ve tahtanın açılıp kapanması oradan seçilir. Paket kurulumları `apt` geçmişinden gelir.
2. **Yönetim ekranından yapılan her değişiklik günlüğe bir satır yazar:** isteğin adı ve sonucu (`did sound.set tamam`). **İsteğin içeriği yazılmaz**; içinde parola, dosya adı ya da mesaj olabilir. Yalnız bakan istekler ve terminal yazılmaz.
3. **Gürültü ayıklanır.** Açılışın ilk dakikasında bulunan USB aygıtları, çoklayıcılar, giriş ekranının kendi oturumu ve bir hesabın kendi hizmetleri gösterilmez. On dakika içinde yinelenen aynı olay tek satırda sayılır.

## Sonuçlar

- Ne kadar geriye gidilebileceği günlüğün boyuna bağlıdır; gece temizliği 30 günden eskisini siler.
- Kapanış kaydı olmayan açılış "birden kapandı" diye gösterilir; elektrik kesintisi ile donma günlükten ayırt edilemez.
- Yalnız çekirdeğin ve yönetici yetkisiyle çalışan programların satırları alınır; başka bir hesap bu listeye olay ekleyemez.
- Kayıt bir denetim izi değildir: tahtada yönetici olan biri günlüğü değiştirebilir.
