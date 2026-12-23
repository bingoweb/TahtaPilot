# ADR 0054: Windows tahtada otomatik oturum açma

- Durum: kabul edildi (2026-12-23)
- İlgili: ADR 0031, ADR 0053 (4. maddenin kendiliğinden giriş kısmının yerine geçer)

## Bağlam

ADR 0053 kendiliğinden girişi, hesabın parolasının tahtada saklanması gerektiği
için sunmamıştı. Kullanıcı bu bedeli görerek özelliğin eklenmesini istedi:
tahta açılınca giriş ekranı çıkmadan masaüstü gelsin.

## Karar

1. Açılış hesabı “Kilit ve güç” sayfasından seçilir ve hesabın parolası bir
   kez yazılır. Parola SSH tüneliyle hizmete gider; betiğe, komut satırına ve
   kayıtlara yazılmaz.
2. Hizmet parolayı önce Windows'a doğrulatır (`LogonUserW`). Yanlışsa hiçbir
   şey değişmez.
3. Parola Windows'un kendi gizli deposunda (`LsaStorePrivateData`,
   `DefaultPassword`) saklanır; kayıt defterinde düz metin değer bırakılmaz.
4. Kapatıldığında gizli depodaki kayıt, eski değeriyle birlikte silinir.
5. Otomatik girişi olan hesabın parolası yönetim ekranından değiştirilirse
   gizli depodaki parola da güncellenir; güncellenemezse otomatik giriş
   kapatılır ve bu söylenir.
6. Seçilen hesabın parolasının süresi artık dolmaz; dolan parola tahtayı
   açılışta parola değiştirme ekranında bırakırdı.
7. Değiştirme sırasında otomatik giriş kapalıdır, en son açılır.
8. Microsoft hesabıyla açılan hesaplar ve hesap değiştirme (“şimdi bu hesapla
   gir”) kapsam dışıdır.

## Sonuçlar

- Tahtayı açan herkes parola yazmadan o hesabı kullanır; hesap yöneticiyse
  bilgisayarda her şeyi değiştirebilir. Ekran bunu seçimden önce söyler.
- Gizli depodaki parolayı bilgisayarın yöneticileri okuyabilir. Bu, Windows'un
  kendi otomatik giriş yolunun sınırıdır.
