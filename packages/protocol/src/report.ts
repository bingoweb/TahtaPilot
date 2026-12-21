// Mirrors contracts/schema/board-report.schema.json; this module performs no I/O.
export interface BoardReport {
  platform: 'windows'
  version: string
  stage: string
  code: string
  settingsFile: boolean
  identityFile: boolean
  receiptFile: boolean
  packagedDefaults: boolean
}

const KEYS = ['platform', 'version', 'stage', 'code', 'settingsFile', 'identityFile', 'receiptFile', 'packagedDefaults']
const STAGES = ['state-folder', 'log-file', 'settings', 'runtime', 'enrollment', 'service-loop']
const CODES = [
  'unsafe-state-folder',
  'state-folder-io',
  'log-file-unwritable',
  'invalid-settings',
  'runtime-start',
  'enrollment-rejected',
  'enrollment-retry',
  'service-loop-failed',
]

export function parseBoardReport(raw: unknown): BoardReport | null {
  if (typeof raw !== 'object' || raw === null || Array.isArray(raw)) return null
  const obj = raw as Record<string, unknown>
  if (Object.keys(obj).length !== KEYS.length || !KEYS.every((k) => Object.hasOwn(obj, k))) return null
  const { platform, version, stage, code, settingsFile, identityFile, receiptFile, packagedDefaults } = obj
  if (platform !== 'windows') return null
  if (typeof version !== 'string' || !/^(dev|[0-9]+\.[0-9]+\.[0-9]+)$/.test(version)) return null
  if (typeof stage !== 'string' || !STAGES.includes(stage)) return null
  if (typeof code !== 'string' || !CODES.includes(code)) return null
  if (typeof settingsFile !== 'boolean' || typeof identityFile !== 'boolean' || typeof receiptFile !== 'boolean' || typeof packagedDefaults !== 'boolean') {
    return null
  }
  return { platform, version, stage, code, settingsFile, identityFile, receiptFile, packagedDefaults }
}
