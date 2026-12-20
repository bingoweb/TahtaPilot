// The eye at the side, drawn in letters: it watches the pointer while the board is connected and shuts without it.

export type Tone = 'white' | 'vein' | 'iris' | 'pupil' | 'lid'
export type Cell = { mark: string; tone: Tone } | undefined
/** Where it looks, from -1 to 1 both ways, and how far it is open, from 0 to 1. */
export type Gaze = { x: number; y: number; open: number }

const EMPTY: Cell = undefined

/** Its rows of letters. A letter is taken to be twice as high as wide. */
export function eye(columns: number, rows: number, gaze: Gaze): Cell[][] {
  const [cx, cy] = [(columns - 1) / 2, (rows - 1) / 2]
  const ball = rows * 0.43
  const [ix, iy] = [cx + gaze.x * cx * 0.42, cy + gaze.y * cy * 0.3]
  return Array.from({ length: rows }, (_, row) => Array.from({ length: columns }, (_, column) => {
    const across = Math.abs(column - cx) / (cx + 0.5)
    // The lids meet in a point at both ends; shut, they hang below the middle.
    const bow = (1 - across ** 1.35) * cy
    const [upper, lower] = [cy + bow * (0.3 - 1.05 * gaze.open), cy + bow * (0.3 + 0.7 * gaze.open)]
    const onUpper = Math.abs(row - upper) < 0.5
    if (onUpper || Math.abs(row - lower) < 0.5) return { mark: onUpper ? '#' : '=', tone: 'lid' }
    // Lashes, seen only on a shut eye.
    if (gaze.open < 0.2 && row > lower && row < lower + 2.2 && column % 4 === 1) return { mark: '|', tone: 'lid' }
    if (row < upper || row > lower) return EMPTY
    const far = Math.hypot((column - ix) / 2, row - iy) / ball
    // A slit, as a cat's or a snake's.
    if (Math.abs(column - ix) < 1.1 * (1 - (Math.abs(row - iy) / ball) ** 2)) return { mark: ' ', tone: 'pupil' }
    if (far < 1) return { mark: far > 0.82 ? '@' : '%*+'[(column + row * 2) % 3] ?? '*', tone: 'iris' }
    // Veins run in from the corners.
    if ((column * 7 + row * 11) % 13 < (across > 0.5 ? 4 : 1)) return { mark: '~', tone: 'vein' }
    return { mark: ':', tone: 'white' }
  }))
}
