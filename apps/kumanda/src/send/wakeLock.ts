export async function keepAwake(): Promise<() => void> {
  if (!('wakeLock' in navigator)) return () => {}
  let sentinel: WakeLockSentinel
  try {
    sentinel = await navigator.wakeLock.request('screen')
  } catch {
    return () => {}
  }

  let active = true
  let requesting = false
  const onVisible = () => {
    if (!active || requesting || document.visibilityState !== 'visible') return
    requesting = true
    void navigator.wakeLock.request('screen').then((next) => {
      if (!active) {
        void next.release().catch(() => {})
        return
      }
      const previous = sentinel
      sentinel = next
      void previous.release().catch(() => {})
    }).catch(() => {}).finally(() => { requesting = false })
  }
  document.addEventListener('visibilitychange', onVisible)
  return () => {
    active = false
    document.removeEventListener('visibilitychange', onVisible)
    void sentinel.release().catch(() => {})
  }
}
