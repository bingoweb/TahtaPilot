const LOOKS_EVERY_MS = 1000
/** Without anything new for so long nothing comes any more. */
export const STUCK_MS = 30_000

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
