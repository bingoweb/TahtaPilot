// A film goes to the board as a Matroska file that is written from start to
// end (ADR 0058). The writer cannot know two things a player needs before it
// starts: how long the film is, and how long one picture stands (without the
// second VLC stops at the first picture; measured on a board 2026-12-24).
// They are put in here, and every size that is known is written down.

const DURATION = 0x4489
const DEFAULT_DURATION = 0x23e383
const INFO = 0x1549a966
const SEGMENT = 0x18538067
const TRACKS = 0x1654ae6b
const TRACK = 0xae
const TRACK_TYPE = 0x83
const CLUSTER = 0x1f43b675
const VIDEO = 1

type Element = { id: number; data: Uint8Array }

/** The length in bytes of the number that begins with `first`. */
const width = (first: number) => Math.clz32(first) - 23

function numberAt(data: Uint8Array, at: number, length: number, first: number): number {
  let value = first
  for (let i = 1; i < length; i++) value = value * 256 + data[at + i]!
  return value
}

/** Where the content begins, and how long it is; `null`: its end is not told. */
function sizeAt(data: Uint8Array, at: number): { from: number; size: number | null } {
  const length = width(data[at]!)
  const open = data[at] === (0xff >> (length - 1)) && data.subarray(at + 1, at + length).every((b) => b === 0xff)
  const size = numberAt(data, at, length, data[at]! & (0xff >> length))
  return { from: at + length, size: open ? null : size }
}

function idAt(data: Uint8Array, at: number): { from: number; id: number } {
  const length = width(data[at]!)
  return { from: at + length, id: numberAt(data, at, length, data[at]!) }
}

function elements(data: Uint8Array): Element[] {
  const found: Element[] = []
  for (let at = 0; at < data.length;) {
    const { from, id } = idAt(data, at)
    const size = sizeAt(data, from)
    const end = size.size === null ? data.length : size.from + size.size
    if (end > data.length) throw new Error('broken Matroska header')
    found.push({ id, data: data.subarray(size.from, end) })
    at = end
  }
  return found
}

function join(parts: readonly Uint8Array[]): Uint8Array<ArrayBuffer> {
  const whole = new Uint8Array(parts.reduce((sum, part) => sum + part.length, 0))
  let at = 0
  for (const part of parts) {
    whole.set(part, at)
    at += part.length
  }
  return whole
}

function idBytes(id: number): Uint8Array {
  const bytes: number[] = []
  for (let rest = id; rest > 0; rest = Math.floor(rest / 256)) bytes.unshift(rest % 256)
  return Uint8Array.from(bytes)
}

/** An element with its size in eight bytes. */
function element(id: number, data: Uint8Array): Uint8Array {
  const size = new Uint8Array(8)
  new DataView(size.buffer).setBigUint64(0, BigInt(data.length) | (1n << 56n))
  return join([idBytes(id), size, data])
}

function float(value: number): Uint8Array {
  const data = new Uint8Array(8)
  new DataView(data.buffer).setFloat64(0, value)
  return data
}

function uint32(value: number): Uint8Array {
  const data = new Uint8Array(4)
  new DataView(data.buffer).setUint32(0, value)
  return data
}

function withPictureTime(track: Element, pictureMs: number): Element {
  const parts = elements(track.data)
  const isVideo = parts.some(({ id, data }) => id === TRACK_TYPE && data.at(-1) === VIDEO)
  if (track.id !== TRACK || !isVideo || parts.some(({ id }) => id === DEFAULT_DURATION)) return track
  return { id: TRACK, data: join([track.data, element(DEFAULT_DURATION, uint32(Math.round(pictureMs * 1e6)))]) }
}

const write = (parts: readonly Element[]) => join(parts.map(({ id, data }) => element(id, data)))

/** What comes before the first cluster, with the film's length and pace in it. */
export function filmHead(segment: Uint8Array, durationMs: number, pictureMs: number): Uint8Array<ArrayBuffer> {
  const { from, id } = idAt(segment, 0)
  if (id !== SEGMENT) throw new Error('not a Matroska segment')
  const parts = elements(segment.subarray(sizeAt(segment, from).from)).map((part) => {
    if (part.id === INFO) {
      const info = elements(part.data).filter((entry) => entry.id !== DURATION)
      return { id: INFO, data: write([...info, { id: DURATION, data: float(durationMs) }]) }
    }
    if (part.id !== TRACKS) return part
    return { id: TRACKS, data: write(elements(part.data).map((track) => withPictureTime(track, pictureMs))) }
  })
  // The segment itself ends where the file does.
  return join([idBytes(SEGMENT), Uint8Array.of(0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff), write(parts)])
}

/** One finished cluster with its size, so a player can step over it. */
export function filmCluster(cluster: Uint8Array): Uint8Array<ArrayBuffer> {
  const { from, id } = idAt(cluster, 0)
  if (id !== CLUSTER) throw new Error('not a Matroska cluster')
  return join([element(CLUSTER, cluster.subarray(sizeAt(cluster, from).from))])
}
