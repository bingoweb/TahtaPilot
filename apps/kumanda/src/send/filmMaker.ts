import {
  BlobSource, canEncodeVideo, Conversion, Input, MATROSKA, MkvOutputFormat, MP4, Output, QTFF, Quality,
  registerVideoSampleTransformer, StreamTarget, VideoSample, WEBM, type ConversionVideoOptions, type InputAudioTrack,
  type InputVideoTrack,
} from 'mediabunny'
import { MAX_FILM_BYTES } from '@tahtapilot/protocol'
import { watchAway } from './away.ts'
import { guessBytes, knownUplink, ROOM, shapeFor, type Film, type FilmSink, type Source } from './film.ts'
import { filmCluster, filmHead } from './mkv.ts'
import { MakerNews, orStuck } from './stuck.ts'

/** What the server takes as one file. */
const WHOLE_FILE_BYTES = 90 * 1024 * 1024
/** Making the video smaller has to save so much. */
const SAVES = 0.7
const DAY_MS = 86_400_000
/** A player can only step to a key picture. */
const KEY_SECONDS = 2
/** Slower than this next to the film's own time, sending the file as it is is faster. */
const TOO_SLOW = 0.4
const JUDGED_AFTER_MS = 8000

let screen: { canvas: OffscreenCanvas; context: OffscreenCanvasRenderingContext2D } | null = null

/** The maker's own way to a smaller picture takes the largest part of the work:
    at half the size "low" already mixes every dot, in a third of the time
    (4K to 1080p, 20 against 71 pictures a second; measured 2026-12-24). */
registerVideoSampleTransformer((sample, { width, height, flip }) => {
  if (flip || typeof OffscreenCanvas === 'undefined') return null
  if (screen?.canvas.width !== width || screen.canvas.height !== height) {
    const canvas = new OffscreenCanvas(width, height)
    const context = canvas.getContext('2d', { alpha: false })
    if (!context) return null
    screen = { canvas, context }
  }
  const shrinks = Math.max(sample.displayWidth, sample.displayHeight) / Math.max(width, height)
  screen.context.imageSmoothingQuality = shrinks > 2.01 ? 'medium' : 'low'
  // It turns a picture that was filmed upright, too.
  sample.draw(screen.context, 0, 0, width, height)
  return new VideoSample(screen.canvas, { timestamp: sample.timestamp, duration: sample.duration })
})

async function rateOf(track: InputVideoTrack): Promise<number> {
  const { averagePacketRate } = await track.computePacketStats(120)
  return averagePacketRate > 1 && averagePacketRate < 1000 ? averagePacketRate : 30
}

/** The sound that is sent. A newer iPhone puts its spatial sound first, which
    only Apple's players know, and the usual one behind it. */
async function soundOf(input: Input): Promise<InputAudioTrack | null> {
  const known = async (track: InputAudioTrack) => (await track.getCodec()) !== null
  const sound = await input.getPrimaryAudioTrack({ filter: known })
  // A film without its sound is worse than none.
  if (!sound && (await input.getAudioTracks()).length > 0) throw new Error('unknown sound')
  return sound
}

/** Plans a film of a video; `null` or an error when it is better sent as it is.
    `untouched`: its pictures stay as they are. */
export async function planFrom(file: File, untouched = false): Promise<Film | null> {
  const open = () => new Input({ source: new BlobSource(file), formats: [MP4, QTFF, WEBM, MATROSKA] })
  using input = open()
  const track = await input.getPrimaryVideoTrack()
  await soundOf(input)
  const seconds = await input.getDurationFromMetadata() ?? await input.computeDuration()
  const durationMs = Math.round(seconds * 1000)
  if (!track || !(durationMs >= 1 && durationMs <= DAY_MS)) return null
  const source: Source = {
    bytes: file.size, durationMs, rate: await rateOf(track),
    width: await track.getDisplayWidth(), height: await track.getDisplayHeight(),
  }
  const shape = shapeFor(source, knownUplink())
  const tooLarge = file.size > WHOLE_FILE_BYTES
  const quality = shape && new Quality({ bitrate: shape.bits })
  // The board's players do not turn a film of this kind (tried 2026-12-24): one
  // that was filmed upright is turned here, picture by picture.
  const upright = await track.getRotation() !== 0 || await track.getFlip()
  const smaller = !untouched && shape !== null && quality !== null &&
    (guessBytes(shape, durationMs) < file.size * SAVES || (upright && tooLarge)) &&
    await track.canDecode() &&
    await canEncodeVideo('avc', { width: shape.width, height: shape.height, quality })
  // A long film that is small for its length goes picture by picture as it is.
  if (!smaller && (upright || !tooLarge || file.size >= MAX_FILM_BYTES * ROOM)) return null
  const video: ConversionVideoOptions = smaller ? {
    codec: 'avc', width: shape.width, height: shape.height, fit: 'fill', quality,
    keyFrameInterval: KEY_SECONDS, allowTransformationMetadata: false, forceTranscode: true,
    ...(shape.rate === source.rate ? {} : { frameRate: shape.rate }),
  } : {}
  const pictureMs = 1000 / (smaller ? shape.rate : source.rate)

  const make = async (sink: FilmSink, stop: AbortSignal) => {
    using from = open()
    using away = watchAway()
    const began = performance.now()
    let waited = 0
    const news = new MakerNews()
    const judge = (ms: number) => {
      const worked = performance.now() - began - waited - away.ms()
      if (!tooLarge && !news.resting && worked > JUDGED_AFTER_MS && ms < worked * TOO_SLOW) void conversion.cancel()
    }
    const format = new MkvOutputFormat({
      appendOnly: true,
      minimumClusterDuration: 1,
      onEbmlHeader: (data) => sink.write(new Uint8Array(data), 0),
      onSegmentHeader: (data) => sink.write(filmHead(data, durationMs, pictureMs), 0),
      onCluster: (data, _position, timestamp) => {
        const ms = Math.max(0, Math.min(durationMs, Math.round(timestamp * 1000)))
        sink.write(filmCluster(data), ms)
        news.written(ms)
        judge(ms)
      },
    })
    // The callbacks above carry the film; this target only slows the maker
    // down to what the phone can send.
    const target = new StreamTarget(new WritableStream({
      async write() {
        const since = performance.now()
        news.resting = true
        await sink.room()
        news.resting = false
        waited += performance.now() - since
      },
    }))
    const output = new Output({ format, target })
    const wanted = [await from.getPrimaryVideoTrack(), await soundOf(from)]
    const conversion = await Conversion.init({
      input: from, output, tracks: 'all', tags: {}, showWarnings: false,
      video: (one) => one === wanted[0] ? video : { discard: true },
      audio: (one) => one === wanted[1] ? {} : { discard: true },
      // Sound that begins a moment early stays as it is.
      copy: { shiftTolerance: 0.2 },
    })
    if (!conversion.isValid || wanted.some((one) => one && !conversion.utilizedTracks.includes(one))) {
      throw new Error('a track would be lost')
    }
    // A very slow phone is told by its pictures, before a part is written.
    conversion.onProgress = (_share, seconds) => {
      news.picture(seconds * 1000)
      judge(seconds * 1000)
    }
    const cancel = () => void conversion.cancel()
    stop.addEventListener('abort', cancel)
    try {
      stop.throwIfAborted()
      await orStuck(conversion.execute(), () => news.count())
    } finally {
      stop.removeEventListener('abort', cancel)
      // One that is stuck lets go of the phone's coder.
      if (conversion.state === 'executing') cancel()
    }
  }
  return { durationMs, size: smaller ? guessBytes(shape, durationMs) : file.size, make }
}
