// What an installation is doing, in words: for the window's own board and for the others.
import { percent, refusal } from './text.ts'
import type { Job } from './types.ts'

export const isOver = (job: Job): boolean => job.state === 'done' || job.state === 'failed'

/** `names` tells what the board's packages are called. */
export function jobText(job: Job, names: Record<string, string>): { tone: 'busy' | 'done' | 'failed'; text: string } {
  const [now, then, not] = {
    install: ['kuruluyor', 'kuruldu', 'kurulamadı'],
    remove: ['kaldırılıyor', 'kaldırıldı', 'kaldırılamadı'],
    upgrade: ['güncelleniyor', 'güncellendi', 'güncellenemedi'],
    refresh: ['yenileniyor', 'yenilendi', 'yenilenemedi'],
  }[job.work] as [string, string, string]
  const what = job.work === 'upgrade' ? 'Pardus' : job.work === 'refresh' ? 'Güncelleme listesi' : `“${names[job.package] ?? job.package}”`
  if (job.state === 'done') return { tone: 'done', text: `${what} ${then}.` }
  if (job.state === 'failed') return { tone: 'failed', text: `${what} ${not}. ${refusal(job.work === 'refresh' && job.why !== 'kurulum' && job.why !== 'dolu' ? 'depo-biri' : job.why ?? 'olmadi')}` }
  // A Windows board tells no percentage, only what it is doing.
  const how = job.part == null
    ? { starting: ': hazırlanıyor', downloading: ': indiriliyor', installing: '' }[job.state]
    : `: ${job.state === 'downloading' ? 'indiriliyor, ' : ''}${percent(job.part)}`
  return { tone: 'busy', text: `${what} ${now}${how}.` }
}
