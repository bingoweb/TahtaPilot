export type Away = {
  /** Whether the page was hidden at any time since. */
  was(): boolean
  /** For how long. A locked phone stops the page's own work and clocks. */
  ms(): number
  [Symbol.dispose](): void
}

/** Notices when the teacher locks the phone or looks at something else. */
export function watchAway(): Away {
  let since: number | null = null
  let before = 0
  let was = false
  const look = () => {
    const hidden = document.visibilityState === 'hidden'
    if (hidden && since === null) {
      since = performance.now()
      was = true
    } else if (!hidden && since !== null) {
      before += performance.now() - since
      since = null
    }
  }
  look()
  document.addEventListener('visibilitychange', look)
  return {
    was: () => was,
    ms: () => before + (since === null ? 0 : performance.now() - since),
    [Symbol.dispose]: () => document.removeEventListener('visibilitychange', look),
  }
}
