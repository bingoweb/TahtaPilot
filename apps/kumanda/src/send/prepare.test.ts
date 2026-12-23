import { afterEach, describe, expect, it, vi } from 'vitest'
import { extensionFor, needsDataConfirmation, prepareFile } from './prepare.ts'

const namedBlob = (name: string, body: string, type = 'application/octet-stream') =>
  Object.assign(new Blob([body], { type }), { name }) as File

describe('prepare file for the board', () => {
  afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks() })

  it('maps extensions and jpeg alias', () => {
    expect(extensionFor('Lessons/Unit.PDF')).toBe('pdf')
    expect(extensionFor('Photo.JPEG')).toBe('jpg')
    expect(extensionFor('clip.MOV')).toBe('mov')
    expect(extensionFor('image.heic')).toBe('heic')
  })

  it('rejects unknown extension', async () => {
    await expect(prepareFile(namedBlob('script.exe', 'not an image')))
      .rejects.toMatchObject({ code: 'unsupported' })
  })

  it('rejects over 90 MiB', async () => {
    const file = namedBlob('huge.pdf', 'tiny')
    Object.defineProperty(file, 'size', { value: 90 * 1024 * 1024 + 1 })
    await expect(prepareFile(file)).rejects.toMatchObject({ code: 'tooLarge' })
  })

  it('knows how long a video lasts that can play early', async () => {
    const box = (type: string, body: number[]) => [0, 0, 0, body.length + 8, ...new TextEncoder().encode(type), ...body]
    const header = box('mvhd', [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 7])
    const film = new Uint8Array([...box('ftyp', []), ...box('mdat', [1]), ...box('moov', header)])
    const file = new File([film], 'film.mp4')
    await expect(prepareFile(file)).resolves.toMatchObject({ ext: 'mp4', durationMs: 7000, size: film.length })
    expect(await prepareFile(new File(['tiny'], 'film.mp4'))).not.toHaveProperty('durationMs')
  })

  it('asks confirmation over 50 MiB only', () => {
    expect(needsDataConfirmation(49 * 1024 * 1024)).toBe(false)
    expect(needsDataConfirmation(50 * 1024 * 1024)).toBe(false)
    expect(needsDataConfirmation(51 * 1024 * 1024)).toBe(true)
  })

  it('downscales large images to 2560 jpeg', async () => {
    const close = vi.fn()
    vi.stubGlobal('createImageBitmap', vi.fn(async () => ({ width: 4000, height: 2000, close })))
    const drawImage = vi.fn()
    const canvas = {
      width: 0, height: 0,
      getContext: vi.fn(() => ({ drawImage })),
      toBlob: vi.fn((callback: (blob: Blob) => void) => callback(new Blob(['jpeg'], { type: 'image/jpeg' }))),
    }
    vi.stubGlobal('document', { createElement: vi.fn(() => canvas) })
    const result = await prepareFile(namedBlob('photo.heic', 'source', 'image/heic'))
    expect(createImageBitmap).toHaveBeenCalledWith(expect.any(Blob), { imageOrientation: 'from-image' })
    expect(canvas.width).toBe(2560)
    expect(canvas.height).toBe(1280)
    expect(canvas.toBlob).toHaveBeenCalledWith(expect.any(Function), 'image/jpeg', 0.85)
    expect(drawImage).toHaveBeenCalledOnce()
    expect(close).toHaveBeenCalledOnce()
    expect(result.ext).toBe('jpg')
    expect(result.media).toBe('image')
    expect(result.blob.type).toBe('image/jpeg')
  })

  it('keeps small png and gif', async () => {
    vi.stubGlobal('createImageBitmap', vi.fn(async () => ({ width: 100, height: 80, close: vi.fn() })))
    const png = namedBlob('small.png', 'png', 'image/png')
    const gif = namedBlob('animated.gif', 'gif', 'image/gif')
    expect((await prepareFile(png)).blob).toBe(png)
    expect((await prepareFile(gif)).blob).toBe(gif)
    expect(createImageBitmap).toHaveBeenCalledOnce()
  })

  it('sha256 hex', async () => {
    const prepared = await prepareFile(namedBlob('document.txt', 'abc', 'text/plain'))
    expect(prepared.sha256).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad')
  })
})
