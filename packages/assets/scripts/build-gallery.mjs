// Builds packages/assets/gallery.html: a single offline file showing the
// formal palette, every icon and the shared CSS motion (ADR 0022).
// Run after adding assets:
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

const inks = ['page', 'panel', 'panel-head', 'line', 'line-strong', 'ink', 'ink-muted', 'navy', 'navy-dark', 'navy-soft', 'red', 'red-soft', 'green', 'green-soft', 'amber', 'amber-soft']
const swatches = inks
  .map((name) => `<figure class="g-swatch"><div style="background:var(--tp-${name})"></div><figcaption>--tp-${name}</figcaption></figure>`)
  .join('\n')

const demos = [
  ['tp-press', 'Basma geri bildirimi', '<button class="d-btn tp-press">Bas</button>'],
  ['tp-spin', 'Bağlanıyor', `<span class="d-spin tp-spin">${read('icons', 'yukleniyor.svg')}</span>`],
  ['tp-check-draw', 'Onaylandı', `<span class="d-check tp-check-draw">${read('icons', 'onay.svg')}</span>`],
  ['tp-fade-in', 'Yumuşak giriş', '<span class="d-chip tp-fade-in">Tahtada açıldı</span>'],
]
  .map(([cls, label, html]) => `<figure class="g-demo"><div>${html}</div><figcaption>${label}<code>.${cls}</code></figcaption></figure>`)
  .join('\n')

const page = `<!doctype html><html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>TahtaPilot varlıkları</title><style>
${tokens}
${animations}
*{box-sizing:border-box}
body{margin:0;background:var(--tp-page);color:var(--tp-ink);font:15px/1.5 system-ui,sans-serif;padding:32px 16px 64px}
main{max-width:1080px;margin:0 auto}
h1{font-size:24px;font-weight:600;margin:0 0 4px}h2{font-size:13px;margin:36px 0 12px;color:var(--tp-navy-dark);letter-spacing:.05em;text-transform:uppercase}
p.lead{color:var(--tp-ink-muted);margin:0 0 8px}
.bar button{font:inherit;font-weight:600;color:var(--tp-on-navy);background:var(--tp-navy);border:0;border-radius:4px;padding:8px 16px;cursor:pointer}
.grid-s,.grid-i,.grid-d{display:grid;gap:10px}
.grid-s{grid-template-columns:repeat(auto-fill,minmax(130px,1fr))}.grid-i{grid-template-columns:repeat(auto-fill,minmax(110px,1fr))}.grid-d{grid-template-columns:repeat(auto-fill,minmax(220px,1fr))}
.g-swatch,.g-icon,.g-demo{margin:0;border-radius:6px;background:var(--tp-panel);border:1px solid var(--tp-line)}
.g-swatch{padding:8px}.g-swatch div{height:64px;border-radius:4px;border:1px solid var(--tp-line)}
.g-icon{padding:16px 8px 10px;text-align:center;color:var(--tp-navy)}.g-icon svg{width:32px;height:32px}
.g-swatch figcaption,.g-icon figcaption{font-size:12px;color:var(--tp-ink-muted);margin-top:6px}
.g-demo div{display:grid;place-items:center;height:130px}
.g-demo figcaption{padding:10px 12px;border-top:1px solid var(--tp-line);display:flex;justify-content:space-between;gap:8px;font-size:13px}
.g-demo code{color:var(--tp-ink-muted);font-size:11px}
.d-btn{font:inherit;font-weight:600;min-height:48px;padding:0 28px;border:0;border-radius:4px;background:var(--tp-navy);color:var(--tp-on-navy);cursor:pointer}
.d-spin,.d-check{display:inline-flex;width:48px;height:48px;color:var(--tp-navy)}.d-spin svg,.d-check svg{width:100%;height:100%}.d-check{color:var(--tp-green)}
.d-chip{padding:10px 16px;border-radius:4px;border:1px solid var(--tp-green);background:var(--tp-green-soft);color:var(--tp-green);font-weight:600}
</style></head><body><main>
<h1>TahtaPilot varlıkları</h1>
<p class="lead">Resmî palet, ikonlar ve ortak hareket sınıfları. Kurallar: docs/VISUAL.md, docs/DESIGN.md · Katalog: packages/assets/ASSETS.md</p>
<div class="bar"><button onclick="replay()">Hareketleri yeniden oynat</button></div>
<h2>Palet (${inks.length})</h2><div class="grid-s">${swatches}</div>
<h2>Hareket (4)</h2><div class="grid-d" id="demos">${demos}</div>
<h2>İkonlar (${list('icons').length})</h2><div class="grid-i">${icons}</div>
</main>
<script>
function replay(){const d=document.getElementById('demos');d.innerHTML=d.innerHTML}
</script></body></html>
`
writeFileSync(join(root, 'gallery.html'), page)
console.log('gallery.html written')
