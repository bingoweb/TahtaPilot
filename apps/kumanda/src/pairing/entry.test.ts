import { describe, expect, it } from 'vitest'
import { entryRoute } from './entry.ts'

const invite = 'AaBb0123_-AaBb0123_-Aa'

describe('pairing entry route', () => {
  it('paired phone redeems a scanned code and else opens the app', () => {
    expect(entryRoute(true, `/e/${invite}`)).toBe('redeem')
    expect(entryRoute(true, '/')).toBe('app')
    expect(entryRoute(true, '/e/short')).toBe('app')
  })

  it('unpaired phone with invite redeems', () => {
    expect(entryRoute(false, `/e/${invite}`)).toBe('redeem')
  })

  it('bad invite path scans', () => {
    for (const path of ['/', '/e/', '/e/short', `/e/${invite}x`, `/e/${'A'.repeat(21)}!`, `/e/${invite}/extra`, `/E/${invite}`]) {
      expect(entryRoute(false, path)).toBe('scan')
    }
  })
})
