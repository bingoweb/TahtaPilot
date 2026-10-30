import { describe, expect, it } from 'vitest'
import { strings } from '@tahtapilot/theme'
import { ackMessage, showOfflineScreen } from './feedback.ts'

describe('phone feedback', () => {
  it('ackMessage maps every code', () => {
    expect(ackMessage('shell_offline')).toBe(strings.connection.shellOffline)
    expect(ackMessage('lease_invalid')).toBe(strings.connection.replaced)
    expect(ackMessage('forbidden')).toBe(strings.errors.forbidden)
    expect(ackMessage('rate_limited')).toBe(strings.errors.rateLimited)
    expect(ackMessage('invalid_request')).toBe(strings.errors.generic)
    expect(ackMessage('unexpected_code')).toBe(strings.errors.generic)
  })

  it('offline screen only after 5 s', () => {
    expect(showOfflineScreen(null, 15_000)).toBe(false)
    expect(showOfflineScreen(10_000, 10_000)).toBe(false)
    expect(showOfflineScreen(10_000, 14_999)).toBe(false)
    expect(showOfflineScreen(10_000, 15_000)).toBe(true)
    expect(showOfflineScreen(10_000, 30_000)).toBe(true)
  })

  it('noAck maps to connection.noAck', () => {
    expect(ackMessage('noAck')).toBe(strings.connection.noAck)
  })

  it('never returns server text', () => {
    for (const serverText of [
      'server crashed at /private/class/teacher.txt',
      'SQLITE_BUSY at 10.1.1.1',
      '<script>secret</script>',
    ]) {
      expect(ackMessage(serverText)).toBe(strings.errors.generic)
      expect(ackMessage(serverText)).not.toContain(serverText)
    }
  })
})
