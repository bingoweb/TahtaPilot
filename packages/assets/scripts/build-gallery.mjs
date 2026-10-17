// Builds packages/assets/gallery.html: a single offline file showing every
// icon, illustration and animation with live demos. Run after adding assets:
//   pnpm --filter @tahtapilot/assets gallery
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const read = (...p) => readFileSync(join(root, ...p), 'utf8')
const list = (dir) => readdirSync(join(root, dir)).filter((f) => f.endsWith('.svg')).sort()

const tokens = readFileSync(join(root, '..', 'theme', 'src', 'tokens.css'), 'utf8')
const animations = read('animations', 'index.css')

const icons = list('icons')
  .map((f) => {
    const name = f.replace('.svg', '')
    return `<figure class="g-icon"><div>${read('icons', f)}</div><figcaption>${name}</figcaption></figure>`
  })
  .join('\n')

const illustrations = list('illustrations')
  .map((f) => {
    const name = f.replace('.svg', '')
    return `<figure class="g-ill"><div>${read('illustrations', f)}</div><figcaption>${name}</figcaption></figure>`
  })
  .join('\n')

const confetti = Array.from({ length: 12 }, (_, n) => `<i style="--n:${n}"></i>`).join('')
const reel = ['Ada', 'Mert', 'Zeynep', 'Efe', 'Elif', 'Can', 'Defne', 'Yusuf']

const demos = [
  ['tp-scene-enter', 'Sahne girişi', `<div class="d-stage tp-scene-enter"><b>Sahne</b></div>`],
  ['tp-attention-*', 'Dikkat sahnesi', `<div class="d-stage d-att"><span class="d-mark tp-attention-mark">SS</span><b class="tp-attention-message">Bana bakın</b></div>`],
  ['tp-timer-done + tp-ring', 'Süre doldu', `<div class="d-stage tp-timer--done"><svg viewBox="0 0 100 100" class="tp-ring d-ring"><circle class="tp-ring__track" cx="50" cy="50" r="45" pathLength="1"/><circle class="tp-ring__value" cx="50" cy="50" r="45" pathLength="1" style="--progress:0.001"/></svg><b class="tp-timer-done d-digits">0:00</b></div>`],
  ['tp-ring', 'Sayaç halkası (%42)', `<div class="d-stage"><svg viewBox="0 0 100 100" class="tp-ring d-ring"><circle class="tp-ring__track" cx="50" cy="50" r="45" pathLength="1"/><circle class="tp-ring__value" cx="50" cy="50" r="45" pathLength="1" style="--progress:0.42"/></svg><b class="d-digits">2:06</b></div>`],
  ['tp-confetti', 'Kutlama', `<div class="d-stage"><div class="tp-confetti">${confetti}</div><b>Mavi takım!</b></div>`],
  ['tp-score-bump', 'Puan', `<div class="d-stage"><b class="tp-score-bump d-digits">12</b><span class="tp-score-delta d-delta">+1</span></div>`],
  ['tp-picker-*', 'Öğrenci seçici', `<div class="d-stage"><div class="tp-picker-window d-pick"><div class="tp-picker-reel" style="--rows:${reel.length}">${reel.map((n, i) => `<span${i === reel.length - 1 ? ' class="tp-picker-reveal"' : ''}>${n}</span>`).join('')}</div></div></div>`],
  ['tp-arc-item', 'Yay menüsü', `<div class="d-stage d-arc">${['Dikkat', '5 dk sayaç', 'Seç'].map((t, i) => `<span class="tp-arc-item d-chip" style="--i:${i}">${t}</span>`).join('')}</div>`],
  ['tp-handle-hint', 'Tutamaç ipucu', `<div class="d-stage d-edge"><span class="tp-handle-hint d-handle">TP</span></div>`],
  ['tp-badge-connect', 'Telefon bağlandı', `<div class="d-stage"><span class="tp-badge-connect d-dot"></span><b>Taylan'ın telefonu bağlı</b></div>`],
  ['tp-page-turn', 'Sayfa çevirme', `<div class="d-stage"><div class="tp-page-turn d-page" data-dir="next">Sayfa 8</div></div>`],
  ['tp-check-draw', 'Komut ulaştı', `<div class="d-stage"><span class="tp-check-draw d-check">${read('icons', 'onay.svg')}</span></div>`],
  ['tp-spin', 'Bağlanıyor (telefon)', `<div class="d-stage"><span class="tp-spin d-check">${read('icons', 'yukleniyor.svg')}</span></div>`],
  ['tp-laser', 'Lazer noktası', `<div class="d-stage"><span class="tp-laser" style="position:absolute;left:50%;top:50%"></span></div>`],
]
  .map(
    ([cls, title, html]) =>
      `<figure class="g-demo"><div class="g-demo__box">${html}</div><figcaption><b>${title}</b><code>${cls}</code></figcaption></figure>`,
  )
  .join('\n')

const page = `<!doctype html>
<html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>TahtaPilot Varlıkları</title>
<style>
${tokens}
${animations}
*{box-sizing:border-box}
body{margin:0;background:var(--tp-surface);color:var(--tp-ink);font:15px/1.5 var(--tp-font);padding:32px 16px 64px}
main{max-width:1120px;margin:0 auto}
h1{font-size:28px;margin:0 0 4px}h2{font-size:18px;margin:40px 0 12px;color:var(--tp-ink-muted);font-weight:600}
p.lead{color:var(--tp-ink-muted);margin:0 0 8px}
.bar{display:flex;gap:8px;flex-wrap:wrap;margin:16px 0}
.bar button{font:inherit;color:var(--tp-ink);background:transparent;border:1px solid var(--tp-line);border-radius:999px;padding:6px 14px;cursor:pointer}
.grid-i{display:grid;grid-template-columns:repeat(auto-fill,minmax(104px,1fr));gap:8px}
.g-icon{margin:0;padding:16px 8px 10px;border:1px solid var(--tp-line);border-radius:14px;text-align:center}
.g-icon svg{width:32px;height:32px}
.g-icon figcaption,.g-ill figcaption{font-size:12px;color:var(--tp-ink-muted);margin-top:6px}
.grid-l{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:12px}
.g-ill{margin:0;padding:12px;border:1px solid var(--tp-line);border-radius:16px}
.g-ill svg{width:100%;height:auto;display:block}
.grid-d{display:grid;grid-template-columns:repeat(auto-fill,minmax(250px,1fr));gap:12px}
.g-demo{margin:0;border:1px solid var(--tp-line);border-radius:16px;overflow:hidden}
.g-demo__box{height:170px;container-type:size;position:relative}
.g-demo figcaption{padding:10px 12px;border-top:1px solid var(--tp-line);display:flex;justify-content:space-between;gap:8px;font-size:13px}
.g-demo code{color:var(--tp-ink-muted);font-size:11px}
.d-stage{position:absolute;inset:0;display:grid;place-items:center;align-content:center;gap:8px;font-size:22px}
.d-att{gap:10px}.d-mark{display:grid;place-items:center;width:44px;height:44px;border-radius:12px;background:var(--tp-accent);color:var(--tp-accent-ink);font-weight:700}
.d-ring{width:120px;height:120px;position:absolute}.d-digits{font-size:30px;font-variant-numeric:tabular-nums}
.d-delta{position:absolute;margin:-48px 0 0 64px;color:var(--tp-good);font-weight:700}
.d-pick{font-size:30px;font-weight:700}
.d-arc{justify-items:end;padding-right:24px}.d-chip{padding:8px 16px;border-radius:12px;border:1px solid var(--tp-line);font-size:15px}
.d-edge{justify-items:end}.d-handle{display:grid;place-items:center;width:28px;height:90px;border-radius:14px 0 0 14px;background:var(--tp-accent);color:var(--tp-accent-ink);font-size:11px;writing-mode:vertical-rl}
.d-dot{width:14px;height:14px;border-radius:50%;background:var(--tp-good)}
.d-page{width:120px;height:120px;border-radius:8px;background:color-mix(in srgb,var(--tp-ink) 10%,transparent);display:grid;place-items:center;font-size:15px}
.d-check svg{width:56px;height:56px;color:var(--tp-good)}
.light{--tp-surface:#F6F8FB;--tp-ink:#0B1422}
</style></head><body><main>
<h1>TahtaPilot varlıkları</h1>
<p class="lead">Projede kullanılan tüm ikonlar, illüstrasyonlar ve animasyonlar. Kurallar: docs/VISUAL.md · Katalog: packages/assets/ASSETS.md</p>
<div class="bar"><button onclick="replay()">Animasyonları yeniden oynat</button><button onclick="document.body.classList.toggle('light')">Açık / koyu</button><button onclick="accent()">Vurgu rengini değiştir</button></div>
<h2>Animasyonlar (${14})</h2><div class="grid-d" id="demos">${demos}</div>
<h2>İkonlar (${list('icons').length})</h2><div class="grid-i">${icons}</div>
<h2>İllüstrasyonlar (${list('illustrations').length})</h2><div class="grid-l">${illustrations}</div>
</main>
<script>
function replay(){const d=document.getElementById('demos');d.innerHTML=d.innerHTML}
const accents=['#2D8CFF','#E5484D','#30A46C','#8E4EC6','#F76B15'];let ai=0
function accent(){ai=(ai+1)%accents.length;document.documentElement.style.setProperty('--tp-accent',accents[ai])}
</script></body></html>
`
writeFileSync(join(root, 'gallery.html'), page)
console.log('gallery.html written')
