// What is asked for from more than one page.
import { ask } from './bridge.ts'
import { attempt, confirm, say } from './state.ts'

export const lock = () => void attempt(ask('power.lock'), 'Tahta kilitlendi.')
export const unlock = () => void attempt(ask('power.unlock'), 'Tahtanın kilidi açıldı.')

/** What is on the board's screen now, as a file on this computer. */
export const shot = async () => {
  const name = await attempt(ask<string>('pc.shot'))
  if (name) say(`“${name}” kaydedildi: Resimler › Tahta görüntüleri.`)
}

export async function restart(): Promise<void> {
  const yes = await confirm({
    title: 'Tahta yeniden başlatılsın mı?',
    text: 'Açık programlar kapanır, kaydedilmemiş çalışmalar kaybolur. Bağlantı, tahta açılınca kendiliğinden yeniden kurulur.',
    yes: 'Yeniden başlat',
    danger: true,
    apart: true,
  })
  if (yes) await attempt(ask('power.restart'), 'Tahta yeniden başlatılıyor.')
}
