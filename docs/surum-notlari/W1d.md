# Windows tahta hizmeti, yüklü PowerShell sürümünden etkilenmiyor

Windows tahtalardaki hizmet, başka bir PowerShell sürümü açıkken de klasör yetkilerini okuyabiliyor; Pardus tahtalarda hiçbir şey değişmiyor.

- **Modül yolu temizleniyor.** Hizmet, Windows PowerShell'i başlatırken ana programdan gelen modül yolunu bırakıyor. Böylece yeni PowerShell 7 üzerinden çalışılan makinelerde klasör sahibini okuyan komut modül bulunamadı hatası vermiyor.
