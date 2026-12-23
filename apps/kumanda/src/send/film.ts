import { MAX_FILM_BYTES } from '@tahtapilot/protocol'

/** A shorter video is sent as it is: there is little to gain. */
const WORTH_BYTES = 16 * 1024 * 1024
/** A blackboard shows no more than this. */
const FULL = { edge: 1920, bits: 4_500_000 }
const SMALL = { edge: 1280, bits: 2_500_000 }
const LEAST_BITS = 800_000
const SOUND_BITS = 200_000
/** The film stays so far under the limit that a lively scene does not break it. */
export const ROOM = 0.85

export type FilmSink = {
  /** `ms`: everything before this time in the film is before this data. */
  write(data: Uint8Array<ArrayBuffer>, ms: number): void
  /** Resolves when there is room for more. */
  room(): Promise<void>
}

export type Film = {
  durationMs: number
  /** A guess, for the data question and the board's player. */
  size: number
  /** Makes the film; resolves once all of it has been written to the sink. */
  make(sink: FilmSink, stop: AbortSignal): Promise<void>
}

export type Source = {
  bytes: number
  durationMs: number
  width: number
  height: number
  /** Pictures a second. */
  rate: number
}
export type Shape = { width: number; height: number; bits: number; rate: number }

/** How large the film becomes. `uplink`: what this phone sent last, bits a second. */
export function shapeFor(source: Source, uplink: number | null): Shape | null {
  const most = MAX_FILM_BYTES * ROOM * 8000 / source.durationMs - SOUND_BITS
  // A quarter is left for the sound and for a weaker moment.
  const own = source.bytes * 8000 / source.durationMs
  const wished = Math.min(FULL.bits, most, own, uplink === null ? FULL.bits : uplink * 0.75)
  const bits = Math.max(LEAST_BITS, Math.floor(wished))
  if (bits > most) return null
  const edge = bits < 3_000_000 ? SMALL.edge : FULL.edge
  const scale = Math.min(1, edge / Math.max(source.width, source.height))
  const even = (length: number) => Math.max(2, Math.round(length * scale / 2) * 2)
  return {
    width: even(source.width),
    height: even(source.height),
    bits: edge === SMALL.edge ? Math.min(bits, SMALL.bits) : bits,
    // A film of 50 or 60 pictures a second looks the same in class at half of it.
    rate: source.rate > 31 ? source.rate > 48 && source.rate < 52 ? 25 : 30 : source.rate,
  }
}

export const guessBytes = (shape: Shape, durationMs: number) =>
  Math.min(MAX_FILM_BYTES, Math.ceil((shape.bits * 1.05 + SOUND_BITS) * durationMs / 8000))

const UPLINK = 'tp.uplink.v1'

/** What the network gave while it was the slowest part of the way;
    `forgetUplink` when it was not and would have taken more. */
export function rememberUplink(bytes: number, ms: number): void {
  // A short measurement says little.
  if (bytes < 4 * 1024 * 1024 || ms < 1000) return
  try {
    localStorage.setItem(UPLINK, String(Math.round(bytes * 8000 / ms)))
  } catch {
    // Without storage every film has the usual size.
  }
}

export function forgetUplink(): void {
  try {
    localStorage.removeItem(UPLINK)
  } catch {
    // Without storage nothing was remembered.
  }
}

export function knownUplink(): number | null {
  try {
    const bits = Number(localStorage.getItem(UPLINK))
    return bits > 0 ? bits : null
  } catch {
    return null
  }
}

/** Plans a film of a video; `null` when it is better sent as it is. */
export async function planFilm(file: File, untouched = false): Promise<Film | null> {
  if (file.size < WORTH_BYTES) return null
  try {
    // Only a large video needs the maker: the page itself stays small.
    const { planFrom } = await import('./filmMaker.ts')
    return await planFrom(file, untouched)
  } catch {
    // An unusual file or a browser that cannot do this: today's way is left.
    return null
  }
}
