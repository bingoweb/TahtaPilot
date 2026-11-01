# ADR 0013 — Pardus sistem güncellemeleri sessiz ve tam otomatik

- Durum: Kabul edildi (kullanıcı kararı, 2026-10-31)
- Genişlettiği: ADR 0009 (yalnız bağımlılıklar yerine bütün sistem paketleri), AGENTS.md §6.12

## Bağlam
Okuldaki tahtaların neredeyse hiçbirinde Pardus güncellemeleri yapılmamış. Öğretmenlerin çoğu güncelleme yapmayı bilmiyor; öğretmen hesabında yönetici parolası da yok. TahtaPilot zaten root olarak çalışan bir güncelleme hizmeti (`tahtapilot-update`) kuruyor ve Pardus/ETAP depolarına ulaşabiliyor (ADR 0009). Bugüne kadar bu hizmet yalnız kendi bağımlılıklarını (WebKitGTK, GStreamer, LibreOffice) güncelliyordu.

Kullanıcı (2026-10-31): "Pardus'a güncellemeler geldiğinde projemiz bu güncellemeleri sessizce, tam otomatik yapmalı." Kurulum zamanı için seçimi: **tahta boştayken her zaman** (telefon tahtayı kontrol etmiyorsa günün her saatinde).

## Karar
1. **Kapsam:** `tahtapilot-update`, Pardus/ETAP depolarındaki bütün paket güncellemelerini kurar (`apt-get upgrade --with-new-pkgs`). Yeni bağımlılık kurulabilir; **hiçbir paket kaldırılmaz** (`dist-upgrade`, `full-upgrade`, `autoremove` yok). Kaldırma gerektiren güncelleme bekletilir.
2. **Zaman:** Telefon tahtayı kontrol ederken başlamaz (D53/D56 ile aynı "kullanımda" bilgisi). Başka zaman penceresi yoktur. TahtaPilot'un kendi sürümleri bundan etkilenmez: ADR 0012 gereği ders sırasında da hemen kurulur (kullanıcı onayı, 2026-10-31). Başarılı turdan sonra 24 saat, başarısız turdan sonra 6 saat beklenir.
3. **Sessiz:** Ekranda soru, bildirim ya da parola yok. İndirme hızı okul ağını doldurmamak için sınırlanır (2 MB/sn); hizmet düşük öncelikle çalışır (mevcut `Nice=10`, `IOSchedulingClass=idle`).
4. **Asla kendiliğinden yeniden başlatmaz.** Yeni çekirdek tahtanın bir sonraki olağan açılışında devreye girer.
5. **Güvenlik payı:** Kökte 2 GiB'tan az boş yer varsa tur atlanır. Yarım kalmış dpkg işi önce `dpkg --configure -a` ile tamamlanır. Tur bitince indirilen paketler silinir (`apt-get clean`). Tur kendi üç saatlik süresiyle çalışır; uygulama güncellemesinin 30 dakikalık sınırı onu yarıda kesmez.
6. **Görünürlük:** Sonuç root dışı okunabilir bir dosyaya yazılır ve tahtanın öz test raporunda `system` kontrolü olarak görünür; böylece uzaktan izlenir.

## Sonuçlar
- Hiç güncellenmemiş bir tahtada ilk tur uzun sürebilir (yüzlerce paket). Bu sırada tahta kullanılabilir kalır, yalnız yavaşlayabilir.
- ETAP'a özgü bir paket güncellemesi tahtayı bozarsa geri alma yoktur; Pardus'un kendi güncellemesine güvenilir. Sorun öz test raporunda görünür.
- Pardus/ETAP depolarına erişim MEB ağında doğrulanmıştır (ADR 0009); başka host eklenmez.

## Değişiklik (kullanıcı kararı, 2026-11-01)
Denetimde iki sorun görüldü: tek parça `apt-get upgrade` turu üç saate kadar sürüp TahtaPilot'un kendi güncellemelerini bekletiyordu ve tahta bu sırada fişten çekilirse yüzlerce paketlik yarım bir kurulum sistemi açılmaz hâle getirebilirdi. Kullanıcı "güvenli adımlarla" seçeneğini seçti:
- Pardus güncellemeleri ayrı bir hizmette (`tahtapilot-system-update`) çalışır; TahtaPilot sürümleri hiç beklemez.
- Önce bütün paketler indirilir, sonra **paket paket** kurulur. Kapanma anında en fazla bir paket yarım kalır ve sonraki turda `dpkg --configure -a` ile tamamlanır.
- Telefon tahtayı kontrol etmeye başlarsa tur iki paket arasında durur ve sonra kaldığı yerden sürer.
Kapsam (bütün Pardus güncellemeleri, hiçbir paket kaldırılmaz, yeniden başlatma yok) aynen geçerlidir.
