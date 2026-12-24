/// <reference lib="dom" />
// Runs in Safari of an iPhone simulator before every release that changes the
// phone page (ci.yml, job "iphone"): makes films of a video like a newer
// iPhone's (4K HEVC with HLG, filmed upright, spatial sound first) and reads
// them back.
import { counts } from './counts.ts'
import { BlobSource, Input, MATROSKA } from 'mediabunny'
import { planFrom } from '../src/send/filmMaker.ts'

const shown = document.getElementById('log')!
const lines: string[] = []

async function tell(line: string, end = '') {
  lines.push(line)
  shown.textContent = lines.join('\n')
  await fetch(`/result${end}`, { method: 'POST', body: line })
}

/** The sample is small; a video that is worth a film is not. */
async function sample(upright: boolean): Promise<File> {
  const video = await (await fetch('/iphone.mov')).arrayBuffer()
  if (!upright) layDown(new DataView(video))
  const padding = new Uint8Array(100 << 20)
  new DataView(padding.buffer).setUint32(0, padding.length)
  padding.set(new TextEncoder().encode('free'), 4)
  return new File([video, padding], 'IMG_0001.MOV', { type: 'video/quicktime' })
}

/** Takes the turn out of every track's header (`tkhd`). */
function layDown(video: DataView) {
  for (let at = 0; at + 88 < video.byteLength; at++) {
    if (video.getUint32(at + 4) !== 0x746b6864) continue
    const matrix = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000]
    for (const [n, value] of matrix.entries()) video.setUint32(at + 48 + n * 4, value)
  }
}

async function films() {
  await film(await sample(false), true)
  const upright = await sample(true)
  if (await planFrom(upright, true)) throw new Error('it would lie on its side')
  for (let round = 0; round < 3; round++) await film(upright, false)
}

async function film(file: File, untouched: boolean) {
  const name = untouched ? 'untouched' : 'smaller'
  const plan = await planFrom(file, untouched)
  if (!plan) throw new Error(`${name}: no plan`)
  const parts: Uint8Array<ArrayBuffer>[] = []
  const began = performance.now()
  const sink = { write: (data: Uint8Array<ArrayBuffer>) => void parts.push(data), room: async () => {} }
  let seen = ''
  const looks = setInterval(() => {
    const now = counts()
    if (now !== seen) void tell(`${name} after ${Math.round((performance.now() - began) / 1000)} s: ${now}`)
    seen = now
  }, 3000)
  try {
    await plan.make(sink, new AbortController().signal)
  } finally {
    clearInterval(looks)
    await tell(`${name}: ${counts()}`)
  }
  const took = Math.round(performance.now() - began)
  const made = new Blob(parts)
  await fetch(`/film-${name}.mkv`, { method: 'POST', body: made })

  using input = new Input({ source: new BlobSource(made), formats: [MATROSKA] })
  const [picture, sound] = [await input.getPrimaryVideoTrack(), await input.getPrimaryAudioTrack()]
  if (!picture || !sound) throw new Error(`${name}: a track is missing`)
  const got = {
    codec: await picture.getCodec(), sound: await sound.getCodec(),
    width: await picture.getDisplayWidth(), height: await picture.getDisplayHeight(),
    pictures: (await picture.computePacketStats()).packetCount,
  }
  await tell(`${name}: ${JSON.stringify(got)}, ${made.size} bytes, ${took} ms, planned ${plan.durationMs} ms`)
  const wanted = untouched ? { codec: 'hevc', edges: '3840x2160' } : { codec: 'avc', edges: '1080x1920' }
  if (got.codec !== wanted.codec || got.sound !== 'aac' || got.pictures !== 90 ||
    `${got.width}x${got.height}` !== wanted.edges) throw new Error(`${name}: not what was expected`)
}

try {
  await tell(navigator.userAgent)
  await films()
  await tell('ok', '?end=0')
} catch (error) {
  await tell(error instanceof Error ? `${error.name}: ${error.message}\n${error.stack}` : String(error), '?end=1')
}
