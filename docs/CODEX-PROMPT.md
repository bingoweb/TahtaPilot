# Codex görev metinleri

## En kısa yol (günlük kullanım)

Codex'e yalnız şunu yaz:

```
TahtaPilot'a devam et
```

Codex `AGENTS.md` → **DEVAM PROTOKOLÜ**'nü uygular: depoyu günceller, `docs/STATUS.md` → "Ajan kuyruğu"ndaki ilk işi yapar, test eder, commit'ler, Gitea ve GitHub'a gönderir ve rapor verir. Codex başka bir klasörde açıksa bile `tahtapilot-devam` skill'i onu projeye yönlendirir.

Aşağıdakiler yalnız özel durumlar içindir.

## Sıradaki adımı yap (uzun hali)

```
docs/STATUS.md'deki "Sıradaki adım"ı uygula.
AGENTS.md §11'deki Codex kurallarına ve docs/ROADMAP.md'deki adım şablonuna (Dosyalar / Yap / Yapma / Varlıklar / Kabul) birebir uy.
Önce test, sonra kod. Bitirmeden tam `pnpm check` çalıştır, docs/STATUS.md'yi güncelle ve adım için tek commit at.
Adım saha veya kullanıcı işi gerektiriyorsa hazırlığı yap, adımı [~] işaretle ve bana ne yapmam gerektiğini yaz.
```

## Belirli bir adım

```
docs/ROADMAP.md → Adım <N.M>'yi uygula. Başka adıma geçme.
AGENTS.md kurallarına uy; bitirmeden tam `pnpm check`, STATUS güncellemesi ve tek commit.
```

## Kod incelemesi (adım sonrası, ayrı görev)

```
Son commit'i AGENTS.md ve docs/ROADMAP.md'deki ilgili adımın "Yapma" ve "Kabul" maddelerine göre incele.
Kod değiştirme. Yalnız ihlalleri dosya:satır ile listele ve her biri için hangi kuralı çiğnediğini yaz.
```

## Kapı kontrolü (faz sonu)

```
docs/ROADMAP.md'deki Kapı <N> ölçütlerini tek tek kontrol et.
Her ölçüt için: geçti / kullanıcı kanıtı bekliyor / geçmedi, ve kanıtın nerede olduğu.
Kapıyı kendin kapatma; sonucu docs/STATUS.md'ye yaz ve bana özetle.
```

## Denetim düzeltmesi (dış denetçi raporundan sonra)

```
Aşağıdaki denetim bulgularını sırayla düzelt. Her bulgu için önce bulguyu yakalayan bir test yaz, sonra düzelt.
Koruma altındaki dosyalara (AGENTS.md §6.15) yalnız bulgu açıkça onları gösteriyorsa dokun.
Kuyruktaki yeni işe geçme. Bitirince tam `pnpm check`, STATUS Günlük'e "denetim düzeltmesi <tarih>" satırı, tek commit (`fix: denetim <tarih> bulguları`), iki remote'a push.

<bulgu tablosunu buraya yapıştır>
```
