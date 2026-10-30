import { strings } from '@tahtapilot/theme'

/** Only fixed product strings may appear after an intent fails. */
export function ackMessage(code: string): string {
  switch (code) {
    case 'shell_offline':
      return strings.connection.shellOffline
    case 'lease_invalid':
      return strings.connection.replaced
    case 'forbidden':
      return strings.errors.forbidden
    case 'rate_limited':
      return strings.errors.rateLimited
    case 'noAck':
      return strings.connection.noAck
    default:
      return strings.errors.generic
  }
}

/** Keep the last known preview on short network interruptions. */
export function showOfflineScreen(since: number | null, now: number): boolean {
  return since !== null && now - since >= 5_000
}
