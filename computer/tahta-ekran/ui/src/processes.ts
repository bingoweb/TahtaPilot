// How busy each process was between two answers of the board.
import type { Processes } from './types.ts'

/** The part of the whole processor, by number. */
export type Busy = Map<number, number>

export function busyness(before: Processes | undefined, now: Processes): Busy {
  const ticks = now.total - (before?.total ?? now.total)
  if (!before || ticks <= 0) return new Map()
  const then = new Map(before.rows.map((p) => [`${p.pid}-${p.start}`, p.used]))
  // One that began in between used all it has used since then.
  return new Map(now.rows.map((p) => [p.pid, Math.max(0, p.used - (then.get(`${p.pid}-${p.start}`) ?? 0)) / ticks]))
}
