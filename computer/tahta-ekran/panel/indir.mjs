// Poly Haven'dan (CC0, hesapsız) model ve doku indirir. node indir.mjs model <ad> [1k] | doku <ad> [2k]
// Model: glTF ve bağlı dosyaları indir/<ad>/ altına. Doku: Diffuse, nor_gl, Rough, (varsa) Metal, AO, Displacement JPG/PNG.
import { mkdirSync, writeFileSync, existsSync } from 'node:fs'
import { dirname, join } from 'node:path'
const [kind, id, res = kind === 'model' ? '1k' : '2k'] = process.argv.slice(2)
const UA = { 'User-Agent': 'asset-fetch/1.0' }
const get = async (url, to) => {
  if (existsSync(to)) return
  const r = await fetch(url, { headers: UA })
  if (!r.ok) throw new Error(`${r.status} ${url}`)
  mkdirSync(dirname(to), { recursive: true })
  writeFileSync(to, Buffer.from(await r.arrayBuffer()))
}
const files = await (await fetch(`https://api.polyhaven.com/files/${id}`, { headers: UA })).json()
const dir = join('indir', id)
if (kind === 'model') {
  const g = files.gltf[res].gltf
  await get(g.url, join(dir, `${id}.gltf`))
  for (const [path, f] of Object.entries(g.include ?? {})) await get(f.url, join(dir, path))
  console.log(id, 'model', Object.keys(g.include ?? {}).length + 1, 'dosya')
} else {
  const got = []
  for (const map of ['Diffuse', 'nor_gl', 'Rough', 'Metal', 'AO', 'Displacement', 'arm']) {
    const f = files[map]?.[res]
    const pick = f?.jpg ?? f?.png
    if (pick) { await get(pick.url, join(dir, `${map}${f.jpg ? '.jpg' : '.png'}`)); got.push(map) }
  }
  console.log(id, 'doku', got.join(' '))
}
