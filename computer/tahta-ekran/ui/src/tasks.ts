// What came of the board's own tasks, as sentences.
import { size } from './text.ts'
import type { Cleaned, Prepared, SwitchedOff } from './types.ts'

const MONTHS = ['Ocak', 'Şubat', 'Mart', 'Nisan', 'Mayıs', 'Haziran', 'Temmuz', 'Ağustos', 'Eylül', 'Ekim', 'Kasım', 'Aralık']

/** The board writes "18 12 02.00". */
export function when({ when: text, asked }: { when: string; asked: boolean }): string {
  const [day, month, time] = text.split(' ')
  return `Son çalışma: ${day} ${MONTHS[Number(month) - 1] ?? month} ${time}${asked ? ', elle' : ''}.`
}

export function cleaned(of: Cleaned | null): string {
  if (!of?.when) return 'Henüz çalışmadı.'
  const bytes = (of.logs ?? 0) + (of.caches ?? 0) + (of.packages ?? 0)
  const freed = bytes < 1 << 20 ? 'Silinecek gereksiz dosya yoktu.' : `${size(bytes)} yer açıldı.`
  const not = of.result === 'failed' ? ' Bir bölümü tamamlanamadı; sonraki çalışmada yeniden denenecek.' : ''
  return `${when(of)} ${freed}${not}`
}

export function switchedOff(of: SwitchedOff | null | undefined): string {
  if (!of?.when) return 'Henüz çalışmadı.'
  const why: Record<string, string> = {
    done: 'Tahta kapatıldı.',
    'in-use': 'Tahta iki saat boyunca kullanımda olduğu için kapatılmadı.',
    off: 'Beklerken ayar değiştirildiği için kapatılmadı.',
  }
  return `${when(of)} ${why[of.result] ?? 'Tamamlanamadı.'}`
}

export function prepared(of: Prepared | null, names: Record<string, string>): string {
  if (!of?.when) return 'Henüz çalışmadı.'
  const why: Record<string, string> = {
    'in-use': 'Tahta kullanımda olduğu için hiçbir şey yapılmadı.',
    'no-session': 'Tahtada oturum açılmadığı için hiçbir şey yapılmadı.',
    off: 'Beklerken kapatıldığı için yapılmadı.',
    done: `${of.closed ?? 0} pencere kapatıldı, ${of.opened ?? 0} program hazır.`,
  }
  const left = of.left?.length ? ` Açık kalan: ${of.left.join(', ')}.` : ''
  const missing = of.missing?.length ? ` Tahtada bulunamayan: ${of.missing.map((id) => names[id] ?? id).join(', ')}.` : ''
  return `${when(of)} ${why[of.result] ?? 'Tamamlanamadı.'}${left}${missing}`
}
