# Windows tahta kurulumunda klasör izinleri tam sıfırlanıyor

Windows tahtada hizmet klasörü, yönetici olarak kurulduğunda da yalnızca sistem hesabına ve yöneticilere açık kalıyor; Pardus tahtalarda hiçbir şey değişmiyor.

- **Klasör izinleri baştan kuruluyor.** Yönetici yetkisiyle açılan bir klasör, kurulumu yapan hesaba ait ek bir izin taşıyabiliyordu ve kurulum bunu "klasör başkalarına açık" diye reddedebiliyordu. Kurulum artık önce var olan bütün izinleri sıfırlıyor, sonra yalnızca sistem hesabına ve yöneticilere tam yetki veriyor.
