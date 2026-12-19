// The lock and the restart, asked for from more than one page.
import { ask } from './bridge.ts'
import { attempt, confirm } from './state.ts'

export const lock = () => void attempt(ask('power.lock'), 'Tahta kilitlendi.')
export const unlock = () => void attempt(ask('power.unlock'), 'Tahtanın kilidi açıldı.')

export async function restart(): Promise<void> {
  const yes = await confirm({
    title: 'Tahta yeniden başlatılsın mı?',
    text: 'Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur. Bağlantı, tahta açılınca kendiliğinden yeniden kurulur.',
    yes: 'Yeniden başlat',
    danger: true,
  })
  if (yes) await attempt(ask('power.restart'), 'Tahta yeniden başlatılıyor.')
}
