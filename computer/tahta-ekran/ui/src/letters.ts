// A picture drawn in letters: the lighter a place, the fuller its letter.

const RAMP = ' .:-=+*#%@'
/** Of one letter, in the page's pixels. */
const [WIDE, HIGH] = [6, 11]

/** The picture's lines of letters, from its points as red, green, blue and alpha. */
export function letters(points: Uint8ClampedArray, columns: number): string[] {
  const light = Array.from({ length: points.length / 4 }, (_, i) => {
    const [r = 0, g = 0, b = 0] = points.subarray(i * 4, i * 4 + 3)
    return (r * 0.299 + g * 0.587 + b * 0.114) / 255
  })
  const [least, most] = light.reduce(([low, high], l) => [Math.min(low, l), Math.max(high, l)], [1, 0])
  // A white page and a black one both fill the whole ramp; one plain colour keeps its own light.
  const spread = most - least
  const mark = (l: number) => RAMP[Math.round((spread < 0.05 ? l : (l - least) / spread) * (RAMP.length - 1))] ?? ' '
  return Array.from({ length: light.length / columns }, (_, row) => light.slice(row * columns, (row + 1) * columns).map(mark).join(''))
}

/** The letters of an old picture run: here and there one is drawn out downwards, longer the lower it began. */
export function run(lines: string[]): string[] {
  const rows = lines.map((line) => [...line])
  const columns = rows[0]?.length ?? 0
  for (let column = 2; column < columns; column += 3 + (column * 7) % 5) {
    const from = (column * 31) % Math.max(1, rows.length - 4)
    const mark = rows[from]?.[column] ?? ' '
    if (mark === ' ') continue
    for (const row of rows.slice(from, from + 4 + (column * 13) % 11)) row[column] = mark
  }
  return rows.map((row) => row.join(''))
}

/** What lies over the picture: nothing, its letters on their way out, or its letters to stay. */
export type Cover = 'none' | 'going' | 'old'

/** With nothing drawn, or nothing allowed to move, a live picture is never covered: no animation would end it. */
export function nextCover({ live, drawn, still }: { live: boolean; drawn: boolean; still: boolean }): Cover {
  if (!drawn || (live && still)) return 'none'
  return live ? 'going' : 'old'
}

/** Draws it where `object-fit: contain` puts the picture itself; false when there is nothing to draw on. */
export function drawLetters(canvas: HTMLCanvasElement, picture: HTMLImageElement, old: boolean): boolean {
  const { clientWidth: w, clientHeight: h } = canvas
  const { naturalWidth, naturalHeight } = picture
  const pen = canvas.getContext('2d')
  if (!pen || !w || !h || !naturalWidth || !naturalHeight) return false
  const fit = Math.min(w / naturalWidth, h / naturalHeight)
  const [wide, high] = [naturalWidth * fit, naturalHeight * fit]
  const [columns, rows] = [Math.floor(wide / WIDE), Math.floor(high / HIGH)]
  if (!columns || !rows) return false
  const small = new OffscreenCanvas(columns, rows).getContext('2d')
  if (!small) return false
  small.drawImage(picture, 0, 0, columns, rows)
  const drawn = letters(small.getImageData(0, 0, columns, rows).data, columns)
  const lines = old ? run(drawn) : drawn
  const css = getComputedStyle(canvas)
  canvas.width = w * devicePixelRatio
  canvas.height = h * devicePixelRatio
  pen.scale(devicePixelRatio, devicePixelRatio)
  pen.fillStyle = css.getPropertyValue('--tp-lit')
  // Half as wide as high: the letters of this face fill their places.
  pen.font = `${WIDE * 2}px ${css.getPropertyValue('--tp-mono')}`
  pen.textBaseline = 'top'
  const [left, top] = [(w - wide) / 2, (h - high) / 2]
  for (const [i, line] of lines.entries()) pen.fillText(line, left, top + i * HIGH)
  return true
}
