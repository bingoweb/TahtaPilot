import { MATERIAL_EXTENSIONS, type MaterialExtension, type Media } from '@tahtapilot/protocol'
import { playableEarly } from './faststart.ts'
import { planFilm, type Film } from './film.ts'

const IMAGE_MAX_EDGE = 2560
const IMAGE_MAX_BYTES = 1.5 * 1024 * 1024
const FILE_MAX_BYTES = 90 * 1024 * 1024
const DATA_CONFIRM_BYTES = 50 * 1024 * 1024
const supported = new Set<string>(Object.values(MATERIAL_EXTENSIONS).flat())
const editableImages = new Set(['jpg', 'png', 'webp', 'heic', 'heif'])

export type PreparedFile = {
  ext: MaterialExtension
  media: Media
  blob: Blob
  size: number
  sha256: string
  /** Of a video that can play before all of it is sent. */
  durationMs?: number
  /** Of a video that is made smaller while it is sent; `size` is then a guess
      and `sha256` empty until it has gone. */
  film?: Film & {
    /** The file as it is, when the film does not work out. */
    instead(): Promise<PreparedFile>
  }
}

export class PrepareError extends Error {
  constructor(readonly code: 'unsupported' | 'tooLarge') { super(code) }
}

export function extensionFor(name: string): string | null {
  const dot = name.lastIndexOf('.')
  if (dot < 0 || dot === name.length - 1) return null
  const ext = name.slice(dot + 1).toLowerCase()
  const normalized = ext === 'jpeg' ? 'jpg' : ext
  return supported.has(normalized) || normalized === 'heic' || normalized === 'heif' ? normalized : null
}

export function needsDataConfirmation(size: number): boolean {
  return size > DATA_CONFIRM_BYTES
}

export function dataMegabytes(size: number): number {
  return Math.ceil(size / (1024 * 1024))
}

function mediaFor(ext: MaterialExtension): Media {
  if ((MATERIAL_EXTENSIONS.image as readonly string[]).includes(ext)) return 'image'
  if ((MATERIAL_EXTENSIONS.video as readonly string[]).includes(ext)) return 'video'
  if ((MATERIAL_EXTENSIONS.audio as readonly string[]).includes(ext)) return 'audio'
  return 'pdf'
}

async function prepareImage(file: File, ext: string): Promise<{ blob: Blob; ext: MaterialExtension }> {
  let bitmap: ImageBitmap
  try {
    bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' })
  } catch {
    throw new PrepareError('unsupported')
  }
  try {
    const edge = Math.max(bitmap.width, bitmap.height)
    if (edge <= IMAGE_MAX_EDGE && file.size <= IMAGE_MAX_BYTES && ext !== 'heic' && ext !== 'heif') {
      return { blob: file, ext: ext as MaterialExtension }
    }
    const ratio = Math.min(1, IMAGE_MAX_EDGE / edge)
    const canvas = document.createElement('canvas')
    canvas.width = Math.max(1, Math.round(bitmap.width * ratio))
    canvas.height = Math.max(1, Math.round(bitmap.height * ratio))
    const context = canvas.getContext('2d')
    if (!context) throw new PrepareError('unsupported')
    context.drawImage(bitmap, 0, 0, canvas.width, canvas.height)
    const blob = await new Promise<Blob>((resolve, reject) => {
      canvas.toBlob((output) => output ? resolve(output) : reject(new PrepareError('unsupported')), 'image/jpeg', 0.85)
    })
    return { blob, ext: 'jpg' }
  } finally {
    bitmap.close()
  }
}

export async function prepareFile(file: File): Promise<PreparedFile> {
  const ext = extensionFor(file.name)
  if (!ext) throw new PrepareError('unsupported')
  if (mediaFor(ext as MaterialExtension) === 'video') {
    const film = await planFilm(file)
    if (film) return prepareFilm(file, ext as MaterialExtension, film, () => prepareUntouched(file, ext))
  }
  return prepareAsIs(file, ext)
}

function prepareFilm(
  file: File, ext: MaterialExtension, film: Film, instead: () => Promise<PreparedFile>,
): PreparedFile {
  return { ext, media: 'video', blob: file, size: film.size, sha256: '', durationMs: film.durationMs,
    film: { ...film, instead } }
}

/** Some phones cannot decode their own 4K videos in the browser: a file that is
    too large to go whole then goes as a film with its pictures untouched. */
async function prepareUntouched(file: File, ext: string): Promise<PreparedFile> {
  const film = file.size > FILE_MAX_BYTES ? await planFilm(file, true) : null
  return film ? prepareFilm(file, ext as MaterialExtension, film, () => prepareAsIs(file, ext)) : prepareAsIs(file, ext)
}

async function prepareAsIs(file: File, ext: string): Promise<PreparedFile> {
  let blob: Blob = file
  let preparedExt: MaterialExtension = ext as MaterialExtension
  if (editableImages.has(ext)) {
    const image = await prepareImage(file, ext)
    blob = image.blob
    preparedExt = image.ext
  }
  if (blob.size > FILE_MAX_BYTES) throw new PrepareError('tooLarge')
  const early = ext === 'mp4' || ext === 'mov' ? await playableEarly(blob) : null
  if (early) blob = early.blob
  const digest = await crypto.subtle.digest('SHA-256', await blob.arrayBuffer())
  const sha256 = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, '0')).join('')
  return { ext: preparedExt, media: mediaFor(preparedExt), blob, size: blob.size, sha256,
    ...(early ? { durationMs: early.durationMs } : {}) }
}
