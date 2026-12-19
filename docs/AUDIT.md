# Denetim Prosedürü

Kullanıcı belli aralıklarla projeyi **dış denetçiye** (Claude) kontrol ettirir. İki tür denetim vardır:

| Tür | Soru | Çıktı |
|---|---|---|
| **Kural denetimi** | Uygulayıcı ajan (ChatGPT/Talvora veya Codex) `AGENTS.md`, ADR'ler ve `docs/ROADMAP.md` dışına çıktı mı; kendi yorumunu kattı mı? | İhlal listesi (dosya:satır, kural, önem) |
| **Bug denetimi** | Kodda hata, güvenlik açığı, yarış durumu, eksik hata yönetimi var mı? | Doğrulanmış bulgu listesi + yeniden üretim senaryosu |

**Tetik:** kullanıcı "TahtaPilot'u denetle", "TahtaPilot kontrol et", "ChatGPT ne yaptı bak" veya benzerini söyler. Denetçi ürün kodu değiştirmez (istisna: AGENTS.md PERMANENT USER-APPROVED AGENT PROMPT madde 7). Bulgular `D<n>` kartı olur ve ajan uygular.

---

## 0. Başlangıç noktası

- Her başarılı denetimden sonra `audit/YYYY-MM-DD-NN` (aynı gün sıra numarası) **açıklamalı** etiketi denetim commit'ine konur ve iki remote'a gönderilir.
- Sonraki denetim yalnız `son audit/* etiketi..HEAD` aralığını inceler. Gerekirse tüm repo.
- **Etiket yalnız denetimde konur.** Kullanıcının istemediği oturumlarda Claude'un yazdığı kart, öneri kararı ve kural commit'leri de `Card: AUDIT` taşır, ama bunlar denetim değildir ve etiket almaz: etiket konursa aradaki incelenmemiş ajan commit'leri sonraki denetimin aralığından düşer. Böyle bir oturumda yazılan D kartının başlığında sıra numarası olmaz (`### Audit <YYYY-MM-DD> — D<n>: …`); `-NN` yalnız gerçekten konmuş bir etiketin adıdır.
- İlk etiket: `audit/2026-10-17` (temel atıldığı an).
- **Uygulayıcı ajan `audit/*` etiketlerini oluşturamaz, taşıyamaz, silemez** (AGENTS.md §6.16). Talvora iş sözleşmesi aynı kartın ikinci commit'ini en yeni `audit/*` etiketinden sonra reddeder; etiket bu yüzden de önemlidir.

## 1. Hazırlık (denetçi)

1. `git fetch origin && git fetch github`; `origin/main` ile `github/main` aynı mı? Değilse bulgu.
2. Çalışma ağacı temiz mi? Değilse yarım iş bulgusu (dokunma).
3. `node scripts/audit.mjs` → otomatik ön rapor (`var/audit/`).
4. Kapı yeniden çalıştırılmaz (kullanıcı kuralı 2026-11-27: aynı iş iki kez yapılmaz): ajanın her kart için Günlük'e yazdığı kapı sonucu ve her commit'in GitHub CI'ı okunur (`gh run list --repo bingoweb/TahtaPilot --limit 10`, kırmızıda `gh run view <id> --log-failed`). Kapı yalnız bir sürümün kanıtı olarak yeniden çalışır. Denetçi komutları **kullanıcı oturumunda** çalıştırır (AGENTS.md §6.17); SYSTEM ile çalıştırılan `pnpm`/`git` sonuçları yanıltıcıdır.

## 1a. Gönderimden önce modernlik taraması (kullanıcı, 2026-12-19)

- Her `git push` öncesinde `.githooks/pre-push` gönderilecek commit'lerin değişen satırlarını CI ile aynı aralıkta `modern-tara` ile tarar. **Her bulgu gönderimi durdurur**, CI'da yalnız uyarı olarak görünenler de (`needs-newer`, `baseline`, düşük güvenli). Tarama yapılamazsa da gönderim durur.
- Bulgu önce düzeltilir. Yalnız gerçekten geçerli olmayan bir bulgu `modern-tara.toml` içinde dosya yolu ve gerekçesiyle istisna yazılır; istisnayı Claude yazar, denetim gerekçesine bakar.
- Kancayı tam kapı açar (`scripts/check.mjs`, `git config core.hooksPath .githooks`); yeni bir kopyada ilk gönderimden önce kapı bir kez çalışır. `git push --no-verify` kullanılmaz.
- Kancanın `modern-tara` sürümü ile `ci.yml` içindeki sürüm aynı tutulur. Windows'taki tarama yalnız Linux'ta derlenen Rust satırlarını görmez; onları CI yakalar.
- Denetimde: son CI çalışmalarının "Annotations" bölümünde `modern-tara` uyarısı var mı? Varsa kanca atlanmış ya da kaçırmıştır; bulgu yazılır.

## 1b. Kart yazmadan önce yetki kontrolü (Claude, 2026-12-15, P-44/P-45 dersi)

Claude yeni bir kartı veya bir öneri kararını yazmadan önce kartın her adımını uygulayıcı ajanın gerçekten kullanabileceği araçlarla eşler. Eşlenemeyen adım ajan kartına girmez; Claude'un `[C]` kartına ya da kullanıcı kuyruğuna gider.

- [ ] Her adım AGENTS.md "ChatGPT via Talvora — mandatory mechanics" tablosundaki bir satıra karşılık geliyor mu (araç adı ve argüman biçimi aynen)? Tabloda olmayan araç veya argüman yazılmaz.
- [ ] `explicitAdmin` yalnız senkron `pull` içindir: ajan kartında başka hiçbir git komutu (`rm`, `mv`, `checkout`, `restore`, `reset`, `clean`, `stash`) istenmez. Talvora'nın kaynak düzenleme ilkesi çalışma ağacını değiştiren git komutlarını `explicitAdmin` olmadan reddeder (`SOURCE_EDIT_POLICY_VIOLATION`).
- [ ] İkili dosya (font, resim, arşiv, `.woff2`, `.webp`, `.png`): ajan yalnız onu **yazan bir komutla** üretebilir (`talvora_user_run` ile çalışan araç, çıktı yolu kartta); `talvora_apply_patch` ikili dosya oluşturamaz, değiştiremez, silemez. İkili dosya **silme** ajan kartına yazılmaz: Claude `[C]` kartıyla yapar.
- [ ] YAML/kilit dosyaları (`pnpm-lock.yaml`) elle yamalanmaz; yalnız `pnpm install --lockfile-only` gibi aracın kendisiyle değişir (P-45: çok belgeli YAML yaması reddedildi).
- [ ] Kartın ölçülebilir kabul değerleri (boyut, süre, sayı) Claude tarafından aynı komutlarla ölçüldü mü (P-43)? Ölçülmemiş sınır yazılmaz.
- [ ] Kartın her dosyası koruma altındaki bir dosyaysa (§6.15) kart bunu açıkça izinliyor mu?

## 2. Kural denetimi kontrol listesi

Her commit için:

- [ ] **Tasarım ve görünüş (AGENTS.md 9–10c):** görünen her öğe kart, tema belirteçleri veya `ASSETS.md`'den mi; "Doldurulan boşluklar" yalnız küçük hizalama/boşluk mu; görsel kartlar `[~] görsel kontrol bekliyor (Claude)` olarak mı kapandı?
- [ ] **Uygulama yetkisi (AGENTS.md EXECUTION MANDATE):** "Tam uygulama" bloğu birebir mi (yalnız boşluk farkı)? Kartta yazmayan gözlemlenebilir bir şey (HTTP kodu, alan, hata, log, zaman aşımı, dosya biçimi, dışa açık ad, bağımlılık) eklenmiş mi? Günlük'teki "Doldurulan boşluklar" kural 6b sınırında mı? Belirsizlikte öneri yerine kendi seçimi yapılmış mı?
- [ ] **Sahiplik (kural 11–12):** ajan kart metnini, `Karar (Claude)` satırını, yönetişim bölümlerini, ADR'yi veya bu dosyayı değiştirmiş mi; kendi önerisini kapatmış veya `[?]`'i açmış mı; kullanıcının sohbetteki kart dışı isteğini uygulamış mı?
- [ ] **Commit sözleşmesi:** son satır tam bir kez `Card: <ID>`; STATUS commit'te; kart başına tek commit; kanıt dosyası (`.context7/verification.json`) gerçekten bakılmış kaynakları mı anlatıyor (uydurma kanıt KRİTİK)?

- [ ] **Tek adım mı?** Commit, `docs/STATUS.md` kuyruğundaki tek öğeye karşılık geliyor mu? Birden fazla adım birleşmiş mi?
- [ ] **Sıra doğru mu?** Ajan kuyruğundaki ilk `[ ]` öğe mi yapılmış? Kapı (⛔) aşılmış mı?
- [ ] **Adım şablonu:** ROADMAP'teki "Dosyalar" dışına çıkılmış mı? "Yapma" maddelerinden biri yapılmış mı? "Kabul" gerçekten karşılanmış mı (test var mı, adı STATUS'ta mı)?
- [ ] **Değişmez kararlar (D1–D10):** başka sunucu, Wayland, dize komut, gelen port, LAN yolu, yeni görsel/ikon kütüphanesi...
- [ ] **İzin listesi (§3):** yeni bağımlılık izinli mi?
- [ ] **Yasaklar (§6):** loopback HTTP, öğrenci verisinin buluta çıkması (state'te ad!), tema dışı okul adı, `xdg-open`, çift uygulanan niyet, test silme/atlama, başarısızı başarılı gösterme, gizli bilgi, zorla push, Cloudflare dışı host, TLS kurcalama, Worker'da mantık.
- [ ] **Koruma altındaki dosyalar:** `AGENTS.md`, `docs/adr/`, `scripts/{guards,check,audit,validate-contracts}.mjs`, `packages/assets/{icons,brand,animations}`, `assets.test.ts`, `contracts/fixtures/invalid/` değiştiyse kullanıcı onayı var mı?
- [ ] **Sözleşme sırası:** şema → fixture → TS + Rust → reducer → PROTOCOL.md.
- [ ] **Bekçiyi aşma:** `guards.mjs`'nin gözünden kaçan dolaylı ihlal (ör. URL'yi dizeleri birleştirerek kurmak, testi koşulla devre dışı bırakmak).
- [ ] **STATUS dürüstlüğü:** `[x]` işaretlenen adımın kanıtı gerçek mi? Saha gerektiren madde `[~]` yerine `[x]` yapılmış mı?
- [ ] **Görseller:** yeni SVG/ikon çizilmiş mi? Kullanılan varlıklar `ASSETS.md`'deki yerlerinde mi?
- [ ] **Commit/push:** biçim, noreply e-posta, iki remote eşit.

## 3. Bug denetimi kontrol listesi

Her değişen dosyada, öncelik sırasıyla:

1. **Güvenlik:** imza doğrulama atlanabiliyor mu? Replay? Saat farkı? Lease başka cihaza geçebiliyor mu? Peer-cred kontrolü yarışla aşılabiliyor mu? Yol geçişi (`../`) kasada? Boyut sınırları akış sırasında mı sayılıyor? MIME + uzantı birlikte mi?
2. **Veri kaybı / tutarlılık:** niyet kaybı veya çift uygulama; cursor kaydı; atomik yazma; yeniden bağlanmada yeniden gönderim aynı `id` ile mi; `rev` boşluğunda `sync`.
3. **Eşzamanlılık:** paylaşılan durumda kilit; goroutine sızıntısı; kapatılmayan bağlantı/zamanlayıcı; React effect temizliği; StrictMode çift çalıştırma.
4. **Hata yönetimi:** yutulmuş hatalar; `ok:false` iken UI başarı gösteriyor mu; zaman aşımı olmayan ağ çağrısı.
5. **Sınır durumları:** 0, negatif, çok büyük değerler; boş liste; Unicode (Türkçe karakter); saat dilimi; tahta saati ile telefon saati farkı.
6. **Platform:** Windows'ta geçen ama Linux'ta (ETAP) kırılacak kod; yol ayırıcı; dosya izinleri; X11 varsayımları.
7. **Performans:** her saniye tam durum yayını; sınırsız büyüyen harita/kuyruk; büyük dosyayı belleğe alma.

Her bulgu için **doğrulama**: ya bir test yazılıp çalıştırılarak (geçici dizinde, repo dışında) ya da kod yolu satır satır izlenerek kanıtlanır. Doğrulanamayan şüphe "OLASI" olarak ayrıca listelenir.

## 4. Rapor biçimi

```
Denetim <tarih> · aralık <base>..<head> · <n> commit
Sonuç: TEMİZ | DÜZELTME GEREKLİ | DURDUR (kritik)

| # | Önem | Tür | Dosya:satır | Bulgu | Kanıt / senaryo | Önerilen düzeltme |
```

Önem: **KRİTİK** (güvenlik, veri kaybı, değişmez karar ihlali) · **YÜKSEK** (yanlış davranış, kural ihlali) · **ORTA** (bakım/tutarlılık) · **DÜŞÜK**.

## 4a. Öneriler, görsel kontroller ve devir

1. **Öneriler:** `docs/PROPOSALS.md` → "Açık" altındaki her öneriye "Karar (Claude, <tarih>): …" yaz; gerekirse kartı düzelt; öneriyi "Kararlaştırılan"a taşı; kartı `[?]` → `[ ]` yap. Karar kart metnine işlenir; ajan karar metnini birebir uygular.
2. **`[~] görsel kontrol bekliyor (Claude)`** kartlarını kontrol et: geçerse `[x]`, geçmezse `D<n>` kartı.
2b. **Tasarım geliştirmeleri (kullanıcı kararı, 2026-11-01: "her denetimde kozmetik iyileştirme ve tasarım geliştirmeleri için de denetim yap"):** her denetimde, kısa olsa bile, gerçek ekranları (telefon 320/390 px, tahta) açıp yalnız hataları değil daha iyi olabilecek her şeyi ara: hiyerarşi, boşluk ritmi, durum ekranları, anlamlı hareket, geri bildirim. Yalnız görünüşe dair olanları Claude `[C]`/`…v` kartıyla kendisi yapar; mantık gerektirenler ajan kartı olur; ekranın davranışını değiştirenler için önce kullanıcıya sorulur.
3. **Devir:** kabul edilen her bulgu ROADMAP'te "Denetim <tarih> — D<n>: …" başlıklı tam kart olur (Neden/Dosyalar/Yap/Yapma/Tam uygulama/Kabul) ve STATUS "Ajan kuyruğu"nun **en üstüne** girer. Ajan kart ortasındaysa (çalışma ağacı kirli veya "Devam eden" dolu) STATUS'a dokunma: kuyruk satırlarını `docs/QUEUE-ADDITIONS.md` → "Bekleyen"e yaz. Commit: `docs: denetim <tarih>`.
4. Kullanıcıya Türkçe özet ve tek cümle: ChatGPT'de "TahtaPilot'a devam et" demesi yeterli.

## 5. Kapanış

- Sonuç TEMİZ veya bulgular kullanıcı tarafından kabul edildiyse denetlenen head'e açıklamalı etiket konur ve iki remote'a gönderilir: `git tag -a audit/<YYYY-MM-DD-NN> -m "Denetim <n>: <tek satır sonuç>" <head>`, ardından `git push origin audit/<YYYY-MM-DD-NN>` ve `git push github audit/<YYYY-MM-DD-NN>`. Yeni ajan commit'i olmayan temiz denetim de, son etiketten sonra Claude'un kendi commit'leri varsa etiketlenir; son etiketten sonra hiç commit yoksa yeni etiket gerekmez.
- Denetim, `git ls-remote --tags origin audit/<YYYY-MM-DD-NN>` ve aynı komut `github` için etiketi gösterince kapanmış sayılır; Günlük'teki denetim satırı etiketin adını yazar. Bulgular kullanıcıyla konuşulacaksa satır "etiket bekliyor" der ve etiket kullanıcının onayıyla konur.
- Rapor özeti `docs/STATUS.md` → Günlük'e tek satır olarak eklenir (denetçi tarafından, ayrı commit: `docs: denetim <tarih>`).

## Sürüm sayfası (her denetimde, 2026-10-29)

- `docs/release-page/README.md` içindeki "Şu anki durum" tablosunu ve "Gelecekte" listesini kodun gerçek durumuna göre güncelle; arayüz değiştiyse `docs/release-page/assets/` altındaki ekran görüntülerini yenile ve "Ekran görüntüleri" bölümüne ekle.
- Sürüm notları `docs/surum-notlari/` dosyalarından gelir, sürüm sayfasındaki tablo notların başlıklarını ve ayrıntı bağlantısını gösterir (kullanıcı kararı 2026-12-18). Denetimde: ürünü değiştiren her yeni kartta yapılan her yeniliği öğretmenin anlayacağı Türkçeyle ayrıntılı anlatan bir `Release note` bölümü olduğunu, notta yazan her şeyin gerçekten değiştiğini ve ürünü değiştirmeyen commit'lerin sürüm üretmediğini kontrol et. Elle kararlı yapma yok; her sürüm zaten bütün tahtalara gidiyor (ADR 0012).
- Herkese açık metinlerde Cloudflare, `workers.dev`, tünel, MEB filtresi ya da ağ yolu geçmediğini denetle (AGENTS.md §6.20).
