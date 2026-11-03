import { UploadError } from './upload.ts'

export type RetryEnv = {
  sleep(ms: number): Promise<void>
  online(): boolean
  waitOnline(maxMs: number): Promise<boolean>
  waitVisible(): Promise<void>
}

const RETRY_WAITS = [2000, 5000, 10000, 20000] as const

export async function withRetry<T>(
  run: () => Promise<T>,
  env: RetryEnv,
  onWaiting: (waiting: boolean) => void,
): Promise<T> {
  for (let attempt = 0; ; attempt++) {
    try {
      return await run()
    } catch (error) {
      if (!(error instanceof UploadError) || error.code !== 'failedNetwork' || attempt === RETRY_WAITS.length) {
        throw error
      }
      onWaiting(true)
      try {
        if (!env.online() && !(await env.waitOnline(120000))) throw error
        await Promise.race([env.sleep(RETRY_WAITS[attempt]!), env.waitVisible()])
      } finally {
        onWaiting(false)
      }
    }
  }
}

export function browserRetryEnv(): RetryEnv {
  let finishSleep: (() => void) | null = null
  let finishVisible: (() => void) | null = null
  const finishWaiting = () => {
    const sleep = finishSleep
    const visible = finishVisible
    finishSleep = null
    finishVisible = null
    sleep?.()
    visible?.()
  }
  return {
    sleep: (ms) => new Promise((resolve) => {
      const timer = setTimeout(finishWaiting, ms)
      finishSleep = () => { clearTimeout(timer); resolve() }
    }),
    online: () => navigator.onLine,
    waitOnline: (maxMs) => new Promise((resolve) => {
      if (navigator.onLine) { resolve(true); return }
      const finish = (online: boolean) => {
        clearTimeout(timer)
        window.removeEventListener('online', onOnline)
        resolve(online)
      }
      const onOnline = () => finish(true)
      const timer = setTimeout(() => finish(false), maxMs)
      window.addEventListener('online', onOnline)
    }),
    waitVisible: () => new Promise((resolve) => {
      const onVisible = () => {
        if (document.visibilityState === 'visible') finishWaiting()
      }
      document.addEventListener('visibilitychange', onVisible)
      finishVisible = () => {
        document.removeEventListener('visibilitychange', onVisible)
        resolve()
      }
    }),
  }
}
