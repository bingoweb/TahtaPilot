# Codex görev metinleri

Codex'e her yeni görevde aşağıdakilerden birini yapıştır. `AGENTS.md` Codex tarafından otomatik okunur; bu metinler yalnız görevi seçer.

## Sıradaki adımı yap (günlük kullanım)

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
