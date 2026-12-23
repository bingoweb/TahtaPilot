/** Waits, but no longer than until the phone is online or in the hand again. */
export function pause(ms: number): Promise<void> {
  return new Promise((resolve) => {
    const visible = () => { if (document.visibilityState === 'visible') finish() }
    const finish = () => {
      clearTimeout(timer)
      globalThis.removeEventListener('online', finish)
      document.removeEventListener('visibilitychange', visible)
      resolve()
    }
    const timer = setTimeout(finish, ms)
    globalThis.addEventListener('online', finish)
    document.addEventListener('visibilitychange', visible)
  })
}
