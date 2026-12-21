# Windows tahta hizmeti ek program kurmadan açılıyor

Windows tahta hizmeti artık Microsoft'un Visual C++ kütüphanesini ayrıca kurmaya gerek duymuyor; Pardus tahtalarda hiçbir şey değişmiyor.

- **Kütüphane programın içine alındı.** Yeni kurulmuş bir Windows tahtada `vcruntime140.dll bulunamadı` hatası çıkıyordu. Windows paketi artık bu kütüphaneyi kendi içinde taşıyor, bu yüzden temiz bir Windows'ta da doğrudan açılıyor.
