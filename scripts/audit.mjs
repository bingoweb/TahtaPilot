// Denetim raporu üretir (docs/AUDIT.md). Kodu DEĞİŞTİRMEZ.
//   node scripts/audit.mjs                 → son audit/* etiketinden HEAD'e
//   node scripts/audit.mjs <base-ref>      → verilen ref'ten HEAD'e
// Çıktı: var/audit/<tarih>-<base>..<head>.md (git'e girmez) + stdout özeti.
// Bu dosya korumalıdır (AGENTS.md §6.15): Codex düzenleyemez.
import { spawnSync } from 'node:child_process'
import { mkdirSync, writeFileSync, readFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '..')
const git = (...args) => {
  const r = spawnSync('git', args, { cwd: root, encoding: 'utf8', maxBuffer: 256 * 1024 * 1024 })
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr}`)
  return r.stdout.trim()
}

const lastAuditTag = () => {
  const tags = git('tag', '--list', 'audit/*', '--sort=-creatordate').split('\n').filter(Boolean)
  return tags[0]
}
const base = process.argv[2] ?? lastAuditTag()
if (!base) {
  console.error('Temel ref yok: audit/* etiketi bulunamadı, ref ver: node scripts/audit.mjs <ref>')
  process.exit(2)
}
const head = git('rev-parse', '--short', 'HEAD')
const range = `${base}..HEAD`

// ---------------------------------------------------------------- data
const commits = git('log', '--reverse', '--format=%h%x09%ae%x09%ad%x09%s%x09%b%x1e', '--date=short', range)
  .split('\x1e').map((l) => l.trim()).filter(Boolean).map((l) => { const [h, e, d, s, ...body] = l.split('\t'); return { h, e, d, s, b: body.join('\t') } })
const files = git('diff', '--name-status', range).split('\n').filter(Boolean).map((l) => {
  const [st, ...p] = l.split('\t'); return { st, path: p.at(-1) }
})
const diff = git('diff', '--unified=0', '--no-color', range)

// added lines with file context
const added = []
let cur = ''
for (const line of diff.split('\n')) {
  if (line.startsWith('+++ b/')) cur = line.slice(6)
  else if (line.startsWith('+') && !line.startsWith('+++')) added.push({ file: cur, text: line.slice(1) })
}
const removed = []
cur = ''
for (const line of diff.split('\n')) {
  if (line.startsWith('--- a/')) cur = line.slice(6)
  else if (line.startsWith('-') && !line.startsWith('---')) removed.push({ file: cur, text: line.slice(1) })
}

const findings = [] // { sev: 'KRİTİK'|'YÜKSEK'|'ORTA'|'BİLGİ', rule, msg }
const F = (sev, rule, msg) => findings.push({ sev, rule, msg })

// ---------------------------------------------------------------- protected files
const PROTECTED = [
  [/^AGENTS\.md$/, 'AGENTS.md (anayasa)'],
  [/^docs\/adr\//, 'ADR'],
  [/^scripts\/(guards|check|audit|validate-contracts)\.mjs$/, 'denetim/kontrol betiği'],
  [/^packages\/assets\/src\/assets\.test\.ts$/, 'varlık kural testi'],
  [/^packages\/assets\/(icons|illustrations|brand|animations)\//, 'hazır görsel/animasyon (D10)'],
  [/^contracts\/fixtures\/invalid\//, 'reddedilmesi zorunlu fixture'],
  [/^\.gitignore$|^\.gitattributes$/, 'repo ayarı'],
]
for (const f of files) {
  for (const [re, name] of PROTECTED) {
    if (re.test(f.path)) F(f.path.startsWith('packages/assets/') || f.path === 'AGENTS.md' || f.path.startsWith('scripts/') ? 'YÜKSEK' : 'ORTA', 'Koruma', `${f.st} ${f.path} — ${name}; kullanıcı onayı/ADR var mı?`)
  }
}

// ---------------------------------------------------------------- contract discipline
const touched = (re) => files.some((f) => re.test(f.path))
if (touched(/^contracts\/schema\//) && !touched(/^contracts\/fixtures\//)) F('YÜKSEK', 'CONVENTIONS sözleşme sırası', 'Şema değişti ama fixture değişmedi')
if (touched(/^contracts\/schema\//) && !touched(/^docs\/PROTOCOL\.md$/)) F('ORTA', 'CONVENTIONS sözleşme sırası', 'Şema değişti ama docs/PROTOCOL.md değişmedi')
if (touched(/^packages\/protocol\/src\/(envelope|intents|state)\.ts$/) !== touched(/^internal\/protocol\//) && (touched(/^packages\/protocol\//) || touched(/^internal\/protocol\//))) {
  F('ORTA', 'D6 tek kaynak', 'TS ve Go protokol tiplerinden yalnız biri değişti; ikisi uyumlu mu?')
}
for (const f of files.filter((f) => f.st === 'D' && /(_test\.go|\.test\.ts)$/.test(f.path))) F('KRİTİK', '§6.7 test silme', `Test dosyası silindi: ${f.path}`)

// ---------------------------------------------------------------- suspicious added lines
const RULES = [
  [/\b(it|describe|test)\.(skip|only)\b|\bt\.Skip\(|\bxit\(|\bxdescribe\(/, 'KRİTİK', '§6.7 test atlama'],
  [/--passWithNoTests/, 'ORTA', '§6.7 boş test geçişi'],
  [/InsecureSkipVerify|RootCAs\s*:|VerifyPeerCertificate|ignoreTlsErrors|rejectUnauthorized:\s*false/, 'KRİTİK', '§6.13 TLS'],
  [/xdg-open|shell\.open\(|open::that|UseShellExecute/, 'KRİTİK', '§6.5 sistem görüntüleyici'],
  [/net\.Listen\("tcp|ListenAndServe\(/, 'YÜKSEK', '§6.2 / D4 gelen port (yalnız cmd/tahtapilot-server izinli)'],
  [/\bas any\b|:\s*any\b|<any>/, 'ORTA', 'CONVENTIONS any yasak'],
  [/eslint-disable|@ts-ignore|@ts-expect-error|nolint/, 'ORTA', 'Uyarı bastırma'],
  [/Şahin Sevin|Sahin Sevin|Taylan Öğretmen/i, 'YÜKSEK', '§6.4 tema dışı okul/öğretmen adı'],
  [/https?:\/\/(?!localhost|127\.0\.0\.1|ipc\.localhost|www\.w3\.org|schema\.tauri\.app|json-schema\.org|tahtapilot\.local|github\.com\/bingoweb|.*workers\.dev|.*ornek)/, 'ORTA', '§6.12 dış URL (tahta tarafında yasak)'],
  [/localStorage|sessionStorage/, 'BİLGİ', 'Tarayıcı depolaması (lease/anahtar burada olmamalı)'],
  [/console\.log\(/, 'BİLGİ', 'console.log kalıntısı'],
  [/Math\.random\(\)/, 'ORTA', 'Kimlik/anahtar için Math.random yasak (crypto kullan)'],
  [/Date\.now\(\)/, 'BİLGİ', 'Date.now (packages/core içinde yasak)'],
  [/\bpanic\(/, 'BİLGİ', 'panic (yalnız programcı hatası)'],
  [/#[0-9a-fA-F]{6}\b/, 'BİLGİ', 'Sabit renk (yalnız tema/brand dosyalarında olmalı)'],
  [/git push --force|push -f\b|reset --hard/, 'KRİTİK', '§6.11 zorla push/reset'],
  [/password|secret|token\s*=|BEGIN (RSA|OPENSSH|PRIVATE)/i, 'YÜKSEK', '§6.10 gizli bilgi şüphesi'],
]
const IGNORE_FILES = /^(pnpm-lock\.yaml|docs\/|scripts\/audit\.mjs|packages\/assets\/gallery\.html)/
for (const { file, text } of added) {
  if (IGNORE_FILES.test(file)) continue
  for (const [re, sev, rule] of RULES) {
    if (!re.test(text)) continue
    if (rule.startsWith('§6.2') && file.startsWith('internal/server/') ) continue
    if (rule.startsWith('§6.2') && file.startsWith('cmd/tahtapilot-server/')) continue
    if (rule.startsWith('Date.now') && !file.startsWith('packages/core/')) continue
    if (rule.startsWith('Sabit renk') && /^(packages\/theme\/themes|packages\/assets\/brand|apps\/kumanda\/public)/.test(file)) continue
    if (rule.includes('dış URL') && !/^(apps\/sahne|packages\/(scenes|assets|core|protocol))\//.test(file)) continue
    if (rule.includes('any yasak') && !/\.(ts|tsx)$/.test(file)) continue
    if (rule.startsWith('§6.5') && file === 'apps/sahne/src-tauri/src/link.rs' && /std::process::Command::new\("xdg-open"\)/.test(text) && !/shell\.open\(|open::that|UseShellExecute/.test(text)) continue
    // P-41: the read-only probe may name xdg-open in its tool list; any call form still reports.
    if (rule.startsWith('§6.5') && file === 'apps/sahne/src-tauri/src/probe.rs' && !/Command::new\(\s*"xdg-open"|run\(\s*"xdg-open"|shell\.open\(|open::that|UseShellExecute/.test(text)) continue
    F(sev, rule, `${file}: \`${text.trim().slice(0, 140)}\``)
  }
}

// ---------------------------------------------------------------- dependencies
for (const f of files.filter((f) => f.path.endsWith('package.json') || f.path === 'go.mod')) {
  const plus = added.filter((a) => a.file === f.path && /"[@a-z0-9/._-]+":\s*"[\^~]?[\d*w]|^\s*[a-z0-9./-]+\s+v\d/.test(a.text))
  for (const p of plus) F('ORTA', '§3 izin listesi', `${f.path}: yeni/değişen bağımlılık \`${p.text.trim()}\` — izin listesinde mi?`)
}

// ---------------------------------------------------------------- commits
const AI_WORDS = /(?<![\p{L}\p{N}_])(co-authored-by|generated with|claude|chatgpt|codex|talvora|openai|anthropic|yapay zek[aâ])(?![\p{L}\p{N}_])/iu
const EMOJI = /\p{Extended_Pictographic}/u
for (const c of commits) {
  if (c.s.length > 72) F('ORTA', '§8 commit biçimi', `${c.h} konu satırı 72 karakteri aşıyor`)
  if (/^[a-z]+(\([a-z-]+\))?: /.test(c.s)) F('ORTA', '§8 commit biçimi', `${c.h} İngilizce önek kullanılmış: "${c.s}"`)
  if (AI_WORDS.test(c.b) || AI_WORDS.test(c.s)) F('YÜKSEK', '§8 commit biçimi', `${c.h} mesajda araç/yapay zekâ adı geçiyor`)
  if (EMOJI.test(c.s) || EMOJI.test(c.b)) F('ORTA', '§8 commit biçimi', `${c.h} mesajda emoji var`)
  if (!c.e.endsWith('@users.noreply.github.com')) F('YÜKSEK', 'Commit kimliği', `${c.h} e-posta ${c.e} (GitHub push'u reddeder)`)
}

// ---------------------------------------------------------------- status/roadmap consistency
const status = existsSync(join(root, 'docs/STATUS.md')) ? readFileSync(join(root, 'docs/STATUS.md'), 'utf8') : ''
if (/\*\*Devam eden:\*\* (?!\(yok\))/.test(status)) F('ORTA', 'DEVAM PROTOKOLÜ 7', '"Devam eden" satırı dolu: yarım kalmış iş olabilir')
if (commits.length > 0 && !touched(/^docs\/STATUS\.md$/)) F('YÜKSEK', '§7 bitti tanımı', 'Commit var ama docs/STATUS.md güncellenmemiş')
const gateLine = status.split('\n').findIndex((l) => l.includes('⛔'))
if (gateLine >= 0) {
  // Only the agent queue counts: stop at the next section ("## Kullanıcı kuyruğu" lists user work).
  const rest = status.split('\n').slice(gateLine + 1)
  const end = rest.findIndex((l) => l.startsWith('## '))
  const after = (end < 0 ? rest : rest.slice(0, end)).filter((l) => /^- \[x\]/.test(l))
  for (const l of after) F('KRİTİK', '§5 faz disiplini', `Kapının arkasındaki iş işaretlenmiş: ${l.trim()}`)
}

// ---------------------------------------------------------------- report
const order = { KRİTİK: 0, YÜKSEK: 1, ORTA: 2, BİLGİ: 3 }
findings.sort((a, b) => order[a.sev] - order[b.sev])
const count = (s) => findings.filter((f) => f.sev === s).length
const date = new Date().toISOString().slice(0, 10)
let md = `# Otomatik denetim ön raporu\n\n- Aralık: \`${base}..${head}\`\n- Tarih: ${date}\n- Commit: ${commits.length} · Dosya: ${files.length}\n`
md += `- Bulgular: KRİTİK ${count('KRİTİK')} · YÜKSEK ${count('YÜKSEK')} · ORTA ${count('ORTA')} · BİLGİ ${count('BİLGİ')}\n\n`
md += `> Bu ön rapor şüpheli yerleri işaretler; karar el ile incelemede verilir (docs/AUDIT.md).\n\n`
md += `## Commitler\n\n| Hash | Tarih | Yazar | Mesaj |\n|---|---|---|---|\n`
for (const c of commits) md += `| ${c.h} | ${c.d} | ${c.e} | ${c.s.replaceAll('|', '/')} |\n`
md += `\n## Değişen dosyalar\n\n`
for (const f of files) md += `- \`${f.st}\` ${f.path}\n`
md += `\n## Bulgular\n\n| Önem | Kural | Ayrıntı |\n|---|---|---|\n`
for (const f of findings) md += `| ${f.sev} | ${f.rule} | ${f.msg.replaceAll('|', '/')} |\n`
if (findings.length === 0) md += `| — | — | Bulgu yok |\n`

const outDir = join(root, 'var', 'audit')
mkdirSync(outDir, { recursive: true })
const outFile = join(outDir, `${date}-${base.replaceAll(/[^A-Za-z0-9._-]/g, '_')}..${head}.md`)
writeFileSync(outFile, md)
console.log(md.split('## Commitler')[0].trim())
console.log(`\nRapor: ${outFile}`)
