// A video can play while it is still being sent only when its index (the
// `moov` box) comes before its pictures. Phones write the index last, so it is
// moved to the front here (ADR 0057). Nothing is encoded again.

type Box = { type: string; start: number; end: number; head: number }

/** The index of a 90 MB lesson video is far smaller. */
const MAX_INDEX = 16 * 1024 * 1024
const DAY_MS = 86_400_000

const typeAt = (view: DataView, at: number) =>
  String.fromCharCode(view.getUint8(at), view.getUint8(at + 1), view.getUint8(at + 2), view.getUint8(at + 3))

/** Reads one box's header; `view` starts at the file's byte `from`. */
function box(view: DataView, at: number, limit: number, from = 0): Box | null {
  if (at + 8 > view.byteLength) return null
  let size = view.getUint32(at)
  let head = 8
  if (size === 1) {
    if (at + 16 > view.byteLength) return null
    size = Number(view.getBigUint64(at + 8))
    head = 16
  } else if (size === 0) {
    size = limit - from - at
  }
  const start = from + at
  return size < head || start + size > limit ? null : { type: typeAt(view, at + 4), start, end: start + size, head }
}

async function topBoxes(file: Blob): Promise<Box[] | null> {
  const boxes: Box[] = []
  for (let at = 0; at < file.size;) {
    const head = new DataView(await file.slice(at, at + 16).arrayBuffer())
    const next = box(head, 0, file.size, at)
    if (!next || boxes.length > 1000) return null
    boxes.push(next)
    at = next.end
  }
  return boxes
}

/** The boxes inside one part of the index. */
function inside(view: DataView, from: number, to: number): Box[] | null {
  const boxes: Box[] = []
  for (let at = from; at < to;) {
    // QuickTime may end a list with four zero bytes.
    if (to - at < 8) return boxes
    const next = box(view, at, to)
    if (!next) return null
    boxes.push(next)
    at = next.end
  }
  return boxes
}

function durationOf(view: DataView, header: Box): number | null {
  const at = header.start + header.head
  const long = view.getUint8(at) === 1
  const scale = view.getUint32(at + (long ? 20 : 12))
  const length = long ? Number(view.getBigUint64(at + 24)) : view.getUint32(at + 16)
  const ms = Math.round(length * 1000 / scale)
  return Number.isFinite(ms) && ms >= 1 && ms <= DAY_MS ? ms : null
}

/** Adds `by` to every place in the file that the index names between `from` and `to`. */
function moveOffsets(view: DataView, box: Box, by: number, from: number, to: number): boolean {
  if (box.type === 'stco' || box.type === 'co64') {
    const step = box.type === 'co64' ? 8 : 4
    const at = box.start + box.head + 8
    const count = view.getUint32(at - 4)
    if (at + count * step > box.end) return false
    for (let i = 0, p = at; i < count; i++, p += step) {
      const place = step === 8 ? Number(view.getBigUint64(p)) : view.getUint32(p)
      if (place < from || place >= to) continue
      if (step === 8) view.setBigUint64(p, BigInt(place + by))
      else if (place + by > 0xffffffff) return false
      else view.setUint32(p, place + by)
    }
    return true
  }
  if (!['moov', 'trak', 'mdia', 'minf', 'stbl'].includes(box.type)) return true
  const boxes = inside(view, box.start + box.head, box.end)
  return boxes?.every((next) => moveOffsets(view, next, by, from, to)) ?? false
}

/**
 * The same video with its index first, and how long it lasts; `null` when it
 * can only be played whole.
 */
export async function playableEarly(file: Blob): Promise<{ blob: Blob; durationMs: number } | null> {
  try {
    const boxes = await topBoxes(file)
    const index = boxes?.find(({ type }) => type === 'moov')
    const pictures = boxes?.find(({ type }) => type === 'mdat')
    if (!boxes || !index || !pictures || index.end - index.start > MAX_INDEX ||
      boxes.some(({ type }) => type === 'moof')) return null
    const moov = await file.slice(index.start, index.end).arrayBuffer()
    const view = new DataView(moov)
    // A box that ran "to the end of the file" cannot be moved.
    if (view.getUint32(0) === 0) return null
    const root: Box = { type: 'moov', start: 0, end: moov.byteLength, head: index.head }
    const parts = inside(view, root.head, root.end)
    const header = parts?.find(({ type }) => type === 'mvhd')
    if (!parts || !header || parts.some(({ type }) => type === 'cmov' || type === 'mvex')) return null
    const durationMs = durationOf(view, header)
    if (durationMs === null) return null
    if (index.start < pictures.start) return { blob: file, durationMs }
    const first = boxes[0]!
    const place = first.type === 'ftyp' ? first.end : 0
    if (!moveOffsets(view, root, moov.byteLength, place, index.start)) return null
    const blob = new Blob(
      [file.slice(0, place), moov, file.slice(place, index.start), file.slice(index.end)],
      { type: file.type },
    )
    return { blob, durationMs }
  } catch {
    return null
  }
}
