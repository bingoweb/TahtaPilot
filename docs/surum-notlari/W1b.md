# Windows kurulum betiği düzeltildi

Windows tahtalar için kurulum ve güncelleme betiğinde, indirilen paketin yolunu bozan bir hata giderildi; Pardus tahtalarda hiçbir şey değişmiyor.

- **Betik günlük satırlarını ayrı yazıyor.** Önceden günlük satırları işlevin dönüş değerine karışıyor, kurulumda paketin yolu bozuk çıkacaktı. Artık satırlar ekrana ayrı yazılıyor ve indirilen paketin özeti doğrulandıktan sonra yolu temiz kalıyor.
- **Deneme kipi eklendi.** `-Deneme` ile betik hiçbir şeyi değiştirmeden paketi indirip özetini doğruluyor; yanlış özet verilirse paketi silip hata veriyor.
