// The file manager's own thinking: paths, order and choosing.
import type { IconName } from '@tahtapilot/assets'
import { fold, refusal } from './text.ts'
import type { Done, Places, Row } from './types.ts'

export const join = (folder: string, name: string) => (folder === '/' ? `/${name}` : `${folder}/${name}`)
export const pathOf = (row: Row, folder: string) => join(row.in ?? folder, row.name)
/** What the board can unpack. */
export const isArchive = (name: string) => /\.(zip|7z|tar|tgz|txz|tbz2|tzst|gz|xz|tar\.(bz2|zst|lzma))$/i.test(name)
export const isPicture = (name: string) => /\.(jpe?g|png|webp|svg)$/i.test(name)
export const isFont = (name: string) => /\.(ttf|otf|ttc)$/i.test(name)
export const called = (row: Row) => row.title ?? row.name
export const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1)

export function parent(path: string): string | null {
  if (path === '/') return null
  return path.slice(0, path.lastIndexOf('/')) || '/'
}

const OWN: Record<string, [string, IconName]> = {
  desktop: ['Masaüstü', 'masaustu'],
  downloads: ['İndirilenler', 'indir'],
  documents: ['Belgeler', 'dosya'],
  pictures: ['Resimler', 'gorsel'],
  videos: ['Videolar', 'video'],
  music: ['Müzik', 'ses'],
}
export const ownPlace = (kind: string): [string, IconName] => OWN[kind] ?? ['Klasör', 'klasor']

export type Crumb = { path: string; name: string }

/** The way to a folder, from the nearest place that has a name of its own. */
export function crumbs(path: string, places: Places | undefined): Crumb[] {
  const roots: Crumb[] = [...(places?.homes ?? []), ...(places?.drives ?? [])]
  const root = roots.find((r) => path === r.path || path.startsWith(`${r.path}/`)) ?? { path: '/', name: 'Tahtanın diski' }
  const way: Crumb[] = [{ path: root.path, name: root.name }]
  let at = root.path
  for (const name of path.slice(root.path.length).split('/').filter(Boolean)) {
    at = join(at, name)
    way.push({ path: at, name })
  }
  return way
}

const KINDS: [string, IconName, string[]][] = [
  ['Resim', 'gorsel', ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg', 'heic']],
  ['Video', 'video', ['mp4', 'mkv', 'webm', 'avi', 'mov', 'wmv']],
  ['Ses', 'ses', ['mp3', 'wav', 'ogg', 'm4a', 'flac', 'opus']],
  ['PDF belgesi', 'pdf', ['pdf']],
  ['Belge', 'dosya', ['doc', 'docx', 'odt', 'rtf', 'txt', 'md']],
  ['Sunu', 'dosya', ['ppt', 'pptx', 'odp', 'pps', 'ppsx']],
  ['Tablo', 'dosya', ['xls', 'xlsx', 'ods', 'csv']],
  ['Arşiv', 'dosya', ['zip', 'rar', '7z', 'gz', 'xz', 'tar']],
  ['Kurulum paketi', 'dosya', ['deb', 'appimage']],
  ['Kısayol', 'dosya', ['desktop']],
]

export function kind(row: { name: string; folder: boolean }): { name: string; icon: IconName } {
  if (row.folder) return { name: 'Klasör', icon: 'klasor' }
  const end = row.name.includes('.') ? (row.name.split('.').at(-1) ?? '').toLowerCase() : ''
  const found = KINDS.find(([, , ends]) => ends.includes(end))
  return found ? { name: found[0], icon: found[1] } : { name: end ? `${end.toLocaleUpperCase('en-US')} dosyası` : 'Dosya', icon: 'dosya' }
}

export type Order = { by: 'name' | 'kind' | 'size' | 'changed'; down: boolean }
const names = new Intl.Collator('tr-TR', { numeric: true, sensitivity: 'base' })

/** Folders first, as people know it. */
export function sorted(rows: Row[], { by, down }: Order): Row[] {
  const way = down ? -1 : 1
  return rows.toSorted((a, b) => {
    if (a.folder !== b.folder) return a.folder ? -1 : 1
    const first =
      by === 'size' ? (a.size ?? 0) - (b.size ?? 0)
      : by === 'changed' ? a.changed - b.changed
      : by === 'kind' ? names.compare(kind(a).name, kind(b).name)
      : 0
    return (first || names.compare(called(a), called(b))) * way
  })
}

export function shown(rows: Row[], { filter, hidden }: { filter: string; hidden: boolean }): Row[] {
  const wanted = fold(filter.trim())
  return rows.filter((r) => (hidden || !r.name.startsWith('.')) && (!wanted || fold(`${called(r)} ${r.name}`).includes(wanted)))
}

export type Choice = { chosen: ReadonlySet<string>; anchor: string | null; focus: string | null }
export const NONE: Choice = { chosen: new Set(), anchor: null, focus: null }

/** A click or an arrow key on one of the rows. */
export function choose(all: string[], now: Choice, key: string, how: { add?: boolean; reach?: boolean }): Choice {
  if (how.reach) {
    const from = Math.max(0, all.indexOf(now.anchor ?? key))
    const to = all.indexOf(key)
    return { chosen: new Set(all.slice(Math.min(from, to), Math.max(from, to) + 1)), anchor: now.anchor ?? key, focus: key }
  }
  if (how.add) {
    const chosen = new Set(now.chosen)
    if (!chosen.delete(key)) chosen.add(key)
    return { chosen, anchor: key, focus: key }
  }
  return { chosen: new Set([key]), anchor: key, focus: key }
}

/** What is not there any more is not chosen either. */
export function kept(now: Choice, all: string[]): Choice {
  const there = new Set(all)
  const chosen = now.chosen.intersection(there)
  const alive = (k: string | null) => (k !== null && there.has(k) ? k : null)
  if (chosen.size === now.chosen.size && alive(now.focus) === now.focus && alive(now.anchor) === now.anchor) return now
  return { chosen, anchor: alive(now.anchor), focus: alive(now.focus) }
}

/** What was taken to be put somewhere else. */
export type Clip = { paths: string[]; cut: boolean; system: boolean }
/** What can still be pasted: what was copied, and what could not be moved. Not
 *  what is gone, nor what only stayed behind: its copy would be made again. */
export function left(clip: Clip, done: Done | undefined): Clip | null {
  if (!clip.cut || !done) return clip
  const stuck = new Set(done.failed.filter((f) => !['yok', 'kaynak-kaldi'].includes(f.error)).map((f) => f.path))
  const paths = clip.paths.filter((path) => stuck.has(path))
  return paths.length ? { ...clip, paths } : null
}

/** How it went, when not all of it did. */
export function shortfall({ done, failed }: Done): string | null {
  const first = failed[0]
  if (!first) return null
  const reason = `“${first.name}”: ${refusal(first.error, first.detail)}`
  const others = failed.length > 1 ? ` ${failed.length - 1} öğe daha yapılamadı.` : ''
  return `${done ? `${done} öğe tamamlandı. ` : ''}${reason}${others}`
}
