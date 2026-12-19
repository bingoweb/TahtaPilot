# ADR 0035: Senaryolar

- Tarih: 2026-12-20
- Durum: kabul edildi (sahibin isteği: Pardus'un bilgisayardan tam yönetimi)
- Tamamladığı: ADR 0025 (yönetim ekranı)

## Bağlam

Derse başlarken, sunumda ya da sınavda her seferinde aynı birkaç iş art arda yapılıyor: pencereleri kapatmak, sesi ve parlaklığı ayarlamak, bir programı ya da sayfayı açmak. Hepsi yönetim ekranında var ama ayrı sayfalarda duruyor.

## Karar

1. **Senaryo, adı olan bir adım listesidir.** Adımlar tahtanın bildiği on iki işle sınırlıdır: kilidi aç, pencereleri kapat, program, web sayfası, dosya, mesaj, ses, sessiz, parlaklık, gece ışığı, bekle, kilitle. Serbest komut adımı yoktur; terminal sayfası bunun içindir.
2. **Senaryolar tahtada durur ve orada çalışır** (`/etc/tahtapilot/senaryolar.json`). Bağlantı koparsa başlamış senaryo yarım kalmaz, başka bir bilgisayardan da aynı senaryolar görünür. Son senaryo silinince ve paket kaldırılınca dosya da silinir. Okunamayan dosya "senaryo yok" sayılmaz, hata olarak gösterilir.
3. **Yapılamayan adım ötekileri durdurmaz.** Sonunda hangi adımın neden yapılamadığı yazılır.
4. **Pencereler zorla kapatılmaz.** Kaydetmeyi soran program açık kalır ve adı söylenir. Bu yüzden çalıştırırken ayrıca onay sorulmaz.
5. **Aynı anda tek senaryo çalışır.** İkincisi geri çevrilir.
6. **Zamanlama yoktur.** Kendiliğinden yapılan işler "Otomatik görevler" sayfasında kalır; orada tahtanın kullanımda olup olmadığına da bakılır.

## Sonuçlar

- En çok 24 senaryo, senaryo başına 20 adım ve adım başına 60 saniye bekleme vardır.
- Gece ışığı adımı ışığın sıcaklığını değiştirmez, son seçileni kullanır.
- "Tahtanın şimdiki hâlinden oluştur" yalnız açık programları, sesi ve parlaklığı alır; programların içindeki belgeleri bilemez.
