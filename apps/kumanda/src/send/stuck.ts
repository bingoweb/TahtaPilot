const LOOKS_EVERY_MS = 1000
/** Without anything new for so long nothing comes any more. */
export const STUCK_MS = 30_000
/** Pictures count only so far ahead of what has been written of the film. */
const UNWRITTEN_MS = 10_000

/**
 * What the film maker has done. A slow phone may need longer than `STUCK_MS`
 * for the first written part, so every picture counts (seen 2026-12-24); but
 * not those of a coder that takes them and gives nothing back.
 */
export class MakerNews {
  /** The maker waits for the network. */
  resting = false
  private steps = 0
  private writtenMs = 0

  /** The pictures up to this time of the film went into the coder. */
  picture(ms: number): void {
    if (ms < this.writtenMs + UNWRITTEN_MS) this.steps++
  }

  /** The film is written up to this time. */
  written(ms: number): void {
    this.writtenMs = Math.max(this.writtenMs, ms)
    this.steps++
  }

  count(): number | null {
    return this.resting ? null : this.steps
  }
}

/**
 * Waits for work that may stop without an error: Safari's H.264 encoder takes
 * pictures and never gives one back in some versions. `news` changes with
 * every step; `null` while the work itself waits for something.
 */
export async function orStuck<T>(work: Promise<T>, news: () => number | null): Promise<T> {
  let timer: ReturnType<typeof setInterval> | undefined
  const stuck = new Promise<never>((_, reject) => {
    let seen = news()
    let still = 0
    timer = setInterval(() => {
      const now = news()
      // Counted in looks, not by the clock: a locked phone stops both.
      still = now === null || now !== seen || document.visibilityState === 'hidden' ? 0 : still + 1
      seen = now
      if (still * LOOKS_EVERY_MS >= STUCK_MS) reject(new Error('stuck'))
    }, LOOKS_EVERY_MS)
  })
  try {
    return await Promise.race([work, stuck])
  } finally {
    clearInterval(timer)
  }
}
