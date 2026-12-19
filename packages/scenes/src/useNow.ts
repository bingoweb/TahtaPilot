import { useEffect, useState } from 'preact/hooks'

/**
 * Re-renders every `intervalMs` with the current time.
 * `offsetMs` corrects for the difference between this device's clock and the
 * board clock (Faz 1: estimated from server Date headers / ack timing).
 */
export function useNow(intervalMs = 250, offsetMs = 0): number {
  const [now, setNow] = useState(() => Date.now() + offsetMs)
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now() + offsetMs), intervalMs)
    return () => clearInterval(id)
  }, [intervalMs, offsetMs])
  return now
}
