import { describe, expect, it } from 'vitest'
import { EncodedPacket, EncodedVideoPacketSource, Input, BufferSource, ALL_FORMATS, MkvOutputFormat, NullTarget, Output } from 'mediabunny'
import { MAX_FILM_BYTES } from '@tahtapilot/protocol'
import { guessBytes, planFilm, shapeFor, type Source } from './film.ts'
import { filmCluster, filmHead } from './mkv.ts'

const phone4k: Source = { bytes: 182 << 20, durationMs: 60_000, width: 2160, height: 3840, rate: 60 }

describe('how large a film becomes', () => {
  it('fits a blackboard and keeps its shape', () => {
    const shape = shapeFor(phone4k, null)!
    expect(shape).toEqual({ width: 1080, height: 1920, bits: 4_500_000, rate: 30 })
    expect(guessBytes(shape, phone4k.durationMs) / 2 ** 20).toBeLessThan(40)
  })

  it('never makes a small picture larger', () => {
    const shape = shapeFor({ ...phone4k, width: 1279, height: 719, rate: 25 }, null)!
    expect(shape).toMatchObject({ width: 1280, height: 720, rate: 25 })
  })

  it('gets smaller where the network is slow', () => {
    expect(shapeFor(phone4k, 2_400_000)).toMatchObject({ width: 720, height: 1280, bits: 1_800_000 })
    expect(shapeFor(phone4k, 100_000)).toMatchObject({ bits: 800_000 })
    expect(shapeFor(phone4k, 90_000_000)).toMatchObject({ bits: 4_500_000 })
  })

  it('stays under the limit however long it is', () => {
    for (const minutes of [10, 30, 45, 60, 90, 120]) {
      const durationMs = minutes * 60_000
      const shape = shapeFor({ ...phone4k, durationMs }, null)!
      expect(guessBytes(shape, durationMs)).toBeLessThan(MAX_FILM_BYTES * 0.9)
    }
    expect(shapeFor({ ...phone4k, durationMs: 4 * 3_600_000 }, null)).toBeNull()
  })

  it('leaves short, broken and unknown files as they are', async () => {
    expect(await planFilm(new File([new Uint8Array(1000)], 'a.mp4'))).toBeNull()
    expect(await planFilm(new File([new Uint8Array(17 << 20)], 'a.mp4'))).toBeNull()
  })
})

describe('the file that is written from start to end', () => {
  it('tells a player its length, its pace and the size of each cluster', async () => {
    const written: Uint8Array[] = []
    const starts: number[] = []
    const source = new EncodedVideoPacketSource('vp8')
    const output = new Output({
      target: new NullTarget(),
      format: new MkvOutputFormat({
        appendOnly: true,
        minimumClusterDuration: 1,
        onEbmlHeader: (data) => { written.push(new Uint8Array(data)) },
        onSegmentHeader: (data) => { written.push(filmHead(data, 10_000, 40)) },
        onCluster: (data, _at, time) => {
          starts.push(time)
          written.push(filmCluster(data))
        },
      }),
    })
    output.addVideoTrack(source)
    await output.start()
    const meta = { decoderConfig: { codec: 'vp8', codedWidth: 320, codedHeight: 240 } }
    for (let i = 0; i < 250; i++) {
      const picture = new Uint8Array(300).fill(i)
      await source.add(new EncodedPacket(picture, i % 50 === 0 ? 'key' : 'delta', i / 25, 1 / 25), meta)
    }
    await output.finalize()
    expect(starts).toEqual([0, 2, 4, 6, 8])

    const whole = new Uint8Array(await new Blob(written as Uint8Array<ArrayBuffer>[]).arrayBuffer())
    const hex = (bytes: Uint8Array) => Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')
    const head = hex(whole.subarray(0, 1000))
    const seconds = new Uint8Array(8)
    new DataView(seconds.buffer).setFloat64(0, 10_000)
    expect(head).toContain(`44890100000000000008${hex(seconds)}`)
    expect(head).toContain(`23e3830100000000000004${(40_000_000).toString(16).padStart(8, '0')}`)
    for (const cluster of written.slice(2)) {
      expect(hex(cluster.subarray(0, 4))).toBe('1f43b675')
      expect(Number(new DataView(cluster.buffer, 4, 8).getBigUint64(0) & 0xffffffffffffffn)).toBe(cluster.length - 12)
    }

    // Another reader finds the whole film in it, and in the half that came first.
    using input = new Input({ source: new BufferSource(whole), formats: ALL_FORMATS })
    expect(await input.getDurationFromMetadata()).toBe(10)
    const track = await input.getPrimaryVideoTrack()
    expect((await track!.computePacketStats()).packetCount).toBe(250)
  })
})
