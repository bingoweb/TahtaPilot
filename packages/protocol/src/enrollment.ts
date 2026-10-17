// Mirrors contracts/schema/enrollment.schema.json; this module performs no I/O.
export interface EnrollmentRequest {
  activationCode: string
  publicKey: string
  name: string
}

export interface EnrollmentResponse {
  boardId: string
  serverPublicKey: string
}

function fields(raw: unknown, keys: string[]): raw is Record<string, string> {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) return false
  const obj = raw as Record<string, unknown>
  return Object.keys(obj).length === keys.length && keys.every((k) => Object.hasOwn(obj, k) && typeof obj[k] === 'string' && obj[k] !== '')
}

const publicKey = (s: string): boolean => /^[A-Za-z0-9_-]{42}[AEIMQUYcgkosw048]$/.test(s)

export function parseEnrollmentRequest(raw: unknown): EnrollmentRequest | null {
  if (!fields(raw, ['activationCode', 'publicKey', 'name'])) return null
  const { activationCode, publicKey: key, name } = raw
  if (activationCode === undefined || key === undefined || name === undefined) return null
  if (Array.from(activationCode).length > 256 || Array.from(name).length > 128 || !publicKey(key)) return null
  return { activationCode, publicKey: key, name }
}

export function parseEnrollmentResponse(raw: unknown): EnrollmentResponse | null {
  if (!fields(raw, ['boardId', 'serverPublicKey'])) return null
  const { boardId, serverPublicKey } = raw
  if (boardId === undefined || serverPublicKey === undefined || !/^[a-f0-9]{64}$/.test(boardId) || !publicKey(serverPublicKey)) return null
  return { boardId, serverPublicKey }
}
