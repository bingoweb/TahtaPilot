import { describe, expect, it } from 'vitest'
import { playableEarly } from './faststart.ts'

type Part = Uint8Array

const u32 = (...values: number[]): Part => {
  const view = new DataView(new ArrayBuffer(values.length * 4))
  for (const [index, value] of values.entries()) view.setUint32(index * 4, value)
  return new Uint8Array(view.buffer)
}
const u64 = (value: number): Part => u32(Math.floor(value / 2 ** 32), value % 2 ** 32)
const join = (...parts: Part[]): Uint8Array<ArrayBuffer> => {
  const all = new Uint8Array(parts.reduce((size, part) => size + part.length, 0))
  let at = 0
  for (const part of parts) {
    all.set(part, at)
    at += part.length
  }
  return all
}
const text = (value: string): Part => new TextEncoder().encode(value)
const box = (type: string, ...parts: Part[]): Part => {
  const body = join(...parts)
  return join(u32(body.length + 8), text(type), body)
}
/** 90 seconds at 600 ticks a second. */
const mvhd = box('mvhd', u32(0, 0, 0, 600, 54_000))
const index = (offsets: Part, ...more: Part[]) =>
  box('moov', mvhd, box('trak', box('mdia', box('minf', box('stbl', offsets)))), ...more)
const stco = (...places: number[]) => box('stco', u32(0, places.length, ...places))
const ftyp = box('ftyp', text('isom'), u32(0))
const film = (...parts: Part[]) => new Blob([join(...parts)], { type: 'video/mp4' })

async function bytes(blob: Blob): Promise<Uint8Array> {
  return new Uint8Array(await blob.arrayBuffer())
}

describe('a video that plays while it is sent', () => {
  const pictures = box('mdat', text('PICTURE1PICTURE2'))
  const first = ftyp.length + 8

  it('moves the index to the front and its offsets with it', async () => {
    const early = await playableEarly(film(ftyp, pictures, index(stco(first, first + 8))))
    expect(early?.durationMs).toBe(90_000)
    const moov = index(stco(0, 0))
    const at = ftyp.length + moov.length + 8
    expect(await bytes(early!.blob)).toEqual(join(ftyp, index(stco(at, at + 8)), pictures))
    expect(early!.blob.type).toBe('video/mp4')
    const moved = await bytes(early!.blob)
    expect(new TextDecoder().decode(moved.slice(at, at + 8))).toBe('PICTURE1')
  })

  it('knows 64-bit places and what comes after the index', async () => {
    const co64 = (...places: number[]) => box('co64', u32(0, places.length), ...places.map(u64))
    const size = index(co64(0, 0)).length
    const behind = ftyp.length + pictures.length + size + 8
    const early = await playableEarly(film(ftyp, pictures, index(co64(first, behind)), pictures))
    // Pictures behind the index stay where they are.
    expect(await bytes(early!.blob))
      .toEqual(join(ftyp, index(co64(first + size, behind)), pictures, pictures))
  })

  it('leaves a file alone whose index is already first', async () => {
    const file = film(ftyp, index(stco(200)), pictures)
    const early = await playableEarly(file)
    expect(early).toEqual({ blob: file, durationMs: 90_000 })
    expect(early!.blob).toBe(file)
  })

  it('sends as it is what it does not understand', async () => {
    const long = box('mvhd', u32(0, 0, 0, 0, 54_000))
    for (const parts of [
      [text('not a film at all')],
      [ftyp, pictures],
      [ftyp, index(stco(first))],
      [ftyp, index(stco(1)), box('moof'), pictures],
      [ftyp, pictures, index(stco(first), box('mvex'))],
      [ftyp, pictures, box('moov', box('cmov'))],
      [ftyp, pictures, box('moov', long)],
      [ftyp, pictures, index(box('stco', u32(0, 9, first)))],
      [ftyp, pictures, index(stco(first)).slice(0, -3)],
    ]) expect(await playableEarly(film(...parts))).toBeNull()
  })
})
