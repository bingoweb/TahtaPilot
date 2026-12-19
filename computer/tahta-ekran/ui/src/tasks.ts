// What came of the board's own tasks, as sentences.
import { size } from './text.ts'
import type { Clean, Cleaned, Prepared, Settings, SwitchedOff } from './types.ts'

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

const DAYS = ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi']

/** What is switched on, the next one first. */
export function coming(settings: Settings, now = new Date()): { name: string; at: string; day: string }[] {
  const all: [string, Clean | undefined][] = [['Gece temizliği', settings.clean], ['Sabah hazırlığı', settings.prepare], ['Akşam kapanması', settings.off]]
  return all.flatMap(([name, plan]) => {
    if (!plan?.on) return []
    const [hour = 0, minute = 0] = plan.at.split(':').map(Number)
    for (let ahead = 0; ahead < 8; ahead++) {
      const on = new Date(now.getFullYear(), now.getMonth(), now.getDate() + ahead, hour, minute)
      const free = on.getDay() === 0 || on.getDay() === 6
      if (on <= now || (free && plan.days === 'weekdays')) continue
      return [{ name, at: plan.at, day: ['Bugün', 'Yarın'][ahead] ?? DAYS[on.getDay()] ?? '', on }]
    }
    return []
  }).toSorted((a, b) => a.on.getTime() - b.on.getTime()).map(({ name, at, day }) => ({ name, at, day }))
}
