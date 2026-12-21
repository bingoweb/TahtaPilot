# Windows tahtalar kendiliğinden güncelleniyor

Windows tahtalar artık GitHub'daki yeni sürümleri kendileri buluyor ve kuruyor; Pardus tahtalarda hiçbir şey değişmiyor.

- **Her sürümle Windows paketi de çıkıyor.** Yayın hattına bir Windows aşaması eklendi: her sürümde tahta hizmeti Windows'ta derlenip özet dosyasıyla birlikte aynı GitHub sürümüne ekleniyor. Böylece Windows paketini elle yüklemeye gerek kalmıyor.
- **Tahta kendi kendine güncelleniyor.** Kurulumla birlikte tahtaya her 6 saatte bir çalışan bir görev kuruluyor. Görev yeni sürümü indiriyor, özetini doğruluyor, hizmeti değiştirip yeniden başlatıyor. Kapalı kalan tahta açılınca kaçırdığı denetimi hemen yapıyor.
- **Bozuk sürümde geri dönüş.** Yeni sürüm 45 saniye içinde sağlıklı açılmazsa tahta eski sürüme dönüyor ve o sürümü bir daha kendiliğinden denemiyor; elle `-Guncelle` ile yine denenebilir.
- **Betik de güncelleniyor.** Kurulum betiği her sürümle birlikte yenileniyor ve tahta kendi kopyasını doğrulayıp değiştiriyor.
