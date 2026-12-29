import { pause } from './pause.ts'
import { UploadError } from './upload.ts'

export type RetryEnv = {
  /** May end sooner, when there is reason to try at once. */
  sleep(ms: number): Promise<void>
  online(): boolean
  waitOnline(maxMs: number): Promise<boolean>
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
        await env.sleep(RETRY_WAITS[attempt]!)
      } finally {
        onWaiting(false)
      }
    }
  }
}

export const browserRetry: RetryEnv = {
  sleep: pause,
  online: () => navigator.onLine,
  waitOnline: (maxMs) => new Promise((resolve) => {
    if (navigator.onLine) { resolve(true); return }
    const finish = (online: boolean) => {
      clearTimeout(timer)
      globalThis.removeEventListener('online', onOnline)
      resolve(online)
    }
    const onOnline = () => finish(true)
    const timer = setTimeout(() => finish(false), maxMs)
    globalThis.addEventListener('online', onOnline)
  }),
}
