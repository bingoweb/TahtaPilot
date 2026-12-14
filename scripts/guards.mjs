// Mechanical enforcement of AGENTS.md rules that are easy to break silently.
// If a guard fires, fix the code, not the guard. Changing a guard needs an ADR.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs'
import { join, relative, sep } from 'node:path'

const root = join(import.meta.dirname, '..')
const SKIP_DIRS = new Set(['node_modules', '.git', 'dist', 'target', 'gen', 'var', 'legacy'])

function* walk(dir) {
  for (const name of readdirSync(dir)) {
    if (SKIP_DIRS.has(name)) continue
    const p = join(dir, name)
    const st = statSync(p)
    if (st.isDirectory()) yield* walk(p)
    else yield p
  }
}

const files = [...walk(root)].map((p) => relative(root, p).split(sep).join('/'))
const read = (f) => readFileSync(join(root, f), 'utf8')
const problems = []
const fail = (rule, msg) => problems.push(`[${rule}] ${msg}`)

// AGENTS.md §3: pnpm only.
for (const lock of ['package-lock.json', 'yarn.lock', 'bun.lockb', 'npm-shrinkwrap.json']) {
  for (const f of files) if (f.endsWith(lock)) fail('§3 pnpm', `${f} yasak; yalnız pnpm-lock.yaml`)
}

const code = files.filter((f) => /\.(ts|tsx|mjs|js|go|rs|css|json)$/.test(f) && !f.startsWith('docs/'))

// AGENTS.md §6.4: no school/teacher identity in code (themes and docs are the only place).
for (const f of code) {
  if (f.startsWith('packages/theme/themes/') || f.startsWith('contracts/fixtures/') || f === 'scripts/guards.mjs' || f === 'scripts/audit.mjs') continue
  if (f.endsWith('.test.ts') || f.endsWith('_test.go')) continue
  const s = read(f)
  if (/Şahin Sevin|Sahin Sevin|Taylan Öğretmen/i.test(s)) fail('§6.4 tema', `${f}: okul/öğretmen adı koda gömülmüş; tema paketine taşı`)
}

// AGENTS.md §6.12: the board shell must not reach any non-Cloudflare host; everything is bundled.
for (const f of code.filter((f) => f.startsWith('apps/sahne/src/') || f.startsWith('packages/scenes/src/') || f.startsWith('packages/assets/'))) {
  if (f === 'packages/assets/gallery.html') continue
  const s = read(f)
  const urls = s.match(/https?:\/\/[^\s'"`)]+/g) ?? []
  for (const u of urls) {
    if (/^https?:\/\/(localhost|127\.0\.0\.1|ipc\.localhost|www\.w3\.org)/.test(u)) continue
    fail('§6.12 dış kaynak', `${f}: ${u} — tahta yalnız Cloudflare'e çıkabilir, varlığı pakete göm`)
  }
}

// AGENTS.md D10: no icon/animation libraries.
const bannedDeps = ['lucide', 'heroicons', 'react-icons', '@mui/', '@chakra-ui', 'tailwindcss', 'lottie', 'gsap', 'framer-motion', 'motion', 'react-spring', 'redux', 'zustand', 'mobx', 'jotai', 'axios', 'socket.io']
for (const f of files.filter((f) => f.endsWith('package.json'))) {
  const pkg = JSON.parse(read(f))
  const deps = { ...pkg.dependencies, ...pkg.devDependencies, ...pkg.peerDependencies }
  for (const d of Object.keys(deps)) {
    if (bannedDeps.some((b) => d === b || d.startsWith(b))) fail('D10/§3 bağımlılık', `${f}: ${d} izinli değil`)
  }
}

// AGENTS.md §6.5: never hand content to the system viewer.
for (const f of code.filter((f) => f.startsWith('apps/') || f.startsWith('internal/'))) {
  const text = read(f)
  if (f === 'apps/sahne/src-tauri/src/link.rs') {
    const literal = 'std::process::Command::new("xdg-open")'
    if (text.split(literal).length - 1 > 1) fail('§6.5 xdg-open', 'apps/sahne/src-tauri/src/link.rs: tam bir kez Command::new("xdg-open") olmalı')
    if (/xdg-open|shell\.open\(|open::that|UseShellExecute/.test(text.replaceAll('std::process::Command::new("xdg-open")', ''))) fail('§6.5 xdg-open', `${f}: içerik kabukta açılır, sistem görüntüleyicisine devredilmez`)
  } else if (f === 'apps/sahne/src-tauri/src/probe.rs') {
    // P-41 (ADR 0019 step 5.1): the read-only probe may name xdg-open in its tool list, never run it.
    if (/Command::new\(\s*"xdg-open"|run\(\s*"xdg-open"|shell\.open\(|open::that|UseShellExecute/.test(text)) fail('§6.5 xdg-open', `${f}: yoklama xdg-open'ı yalnız adıyla listeler, çalıştıramaz`)
  } else if (/xdg-open|shell\.open\(|open::that|UseShellExecute/.test(text)) {
    fail('§6.5 xdg-open', `${f}: içerik kabukta açılır, sistem görüntüleyicisine devredilmez`)
  }
}

// AGENTS.md §6.6 / docs/PROTOCOL.md: no string commands like "blue:+1".
for (const f of code.filter((f) => f.startsWith('apps/') && /\.(ts|tsx)$/.test(f))) {
  if (/send\(\s*'[a-z]+'\s*,\s*'[^']*:[^']*'\s*\)/.test(read(f))) fail('ADR 0003', `${f}: dize komut kullanımı; niyet + args nesnesi kullan`)
}

// AGENTS.md §6.2: no loopback HTTP API in the board daemon.
for (const f of code.filter((f) => f.startsWith('internal/board/') && f.endsWith('.go') && !f.endsWith('_test.go'))) {
  if (/http\.ListenAndServe|net\.Listen\("tcp/.test(read(f))) fail('§6.2 loopback', `${f}: tahta hizmeti TCP dinleyemez; Unix soket kullan`)
}

// AGENTS.md §6.13: no TLS pinning / custom roots.
for (const f of code.filter((f) => f.endsWith('.go'))) {
  if (/InsecureSkipVerify|RootCAs\s*:|VerifyPeerCertificate/.test(read(f))) fail('§6.13 TLS', `${f}: TLS doğrulamasına dokunma; sistem güven deposu kullanılır`)
}

// D10: every illustration/icon used in code must exist.
const used = new Set()
for (const f of code.filter((f) => /\.(tsx)$/.test(f))) {
  for (const m of read(f).matchAll(/<(?:Icon|Illustration)\s+name="([a-z-]+)"/g)) used.add(m[1])
}
for (const name of used) {
  if (!existsSync(join(root, 'packages/assets/icons', `${name}.svg`)) && !existsSync(join(root, 'packages/assets/illustrations', `${name}.svg`))) {
    fail('D10 varlık', `"${name}" adlı ikon/illüstrasyon yok (packages/assets/ASSETS.md)`)
  }
}

// ADR 0015: image assets carry no embedded C2PA provenance manifest.
for (const f of files.filter((f) => /\.(svg|png|gif|webp|jpe?g)$/i.test(f))) {
  if (readFileSync(join(root, f)).toString('latin1').toLowerCase().includes('c2pa')) {
    fail('ADR 0015 varlık etiketi', `${f}: gömülü C2PA etiketi var; node scripts/strip-c2pa.mjs ${f}`)
  }
}

if (problems.length) {
  console.error(problems.join('\n'))
  process.exit(1)
}
console.log(`guards: ${files.length} dosya, kural ihlali yok`)
