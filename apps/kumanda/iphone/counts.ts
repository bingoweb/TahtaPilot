// Counts the pictures at each step of the film maker, so that a coder that
// stands still can be told from a slow one.
let decoding = 0
let decoded = 0
let encoding = 0
let encoded = 0
const errors: string[] = []

globalThis.VideoDecoder = class extends VideoDecoder {
  constructor(init: VideoDecoderInit) {
    super({
      output: (frame) => { decoded++; init.output(frame) },
      error: (error) => { errors.push(`decoder: ${error.message}`); init.error(error) },
    })
  }
  override decode(chunk: EncodedVideoChunk) { decoding++; super.decode(chunk) }
}

globalThis.VideoEncoder = class extends VideoEncoder {
  constructor(init: VideoEncoderInit) {
    super({
      output: (chunk, metadata) => { encoded++; init.output(chunk, metadata) },
      error: (error) => { errors.push(`encoder: ${error.message}`); init.error(error) },
    })
  }
  override encode(frame: VideoFrame, options?: VideoEncoderEncodeOptions) { encoding++; super.encode(frame, options) }
}

export function counts(): string {
  return `decoder ${decoding} in, ${decoded} out; encoder ${encoding} in, ${encoded} out${errors.map((one) => `; ${one}`).join('')}`
}
