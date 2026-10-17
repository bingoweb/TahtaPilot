/** New intent id: 32 hex chars, matches the envelope id pattern. */
export function newIntentId(): string {
  return crypto.randomUUID().replaceAll('-', '')
}
