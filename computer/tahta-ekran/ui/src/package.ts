// Installing a package file that is on the board.
import { ask } from './bridge.ts'
import { attempt, confirm, say, unsay } from './state.ts'
import { size } from './text.ts'
import type { PackageFile } from './types.ts'

export const isPackage = (name: string) => name.endsWith('.deb')

export async function install(path: string): Promise<void> {
  say('Pakete bakılıyor.', 'busy')
  const p = await attempt(ask<PackageFile>('packages.file', { path }))
  if (!p) return
  unsay()
  const some = (names: string[]) => names.slice(0, 5).join(', ') + (names.length > 5 ? ` ve ${names.length - 5} paket daha` : '')
  const text = [
    `${p.about || p.package}, sürüm ${p.version}${p.size ? `, ${size(p.size)}` : ''}.`,
    p.old && (p.older ? `Tahtada daha yeni bir sürüm var (${p.old}); eskisine dönülür.` : `Tahtada şu an ${p.old} kurulu.`),
    p.brings.length > 0 && `Birlikte kurulacaklar: ${some(p.brings)}.`,
    p.goes.length > 0 && 'Kurulurken aşağıdaki paketler kaldırılır.',
    'Paket tahtada tam yetkiyle çalışır; yalnız kaynağına güvendiğiniz dosyayı kurun.',
  ]
  const yes = await confirm({ title: `“${p.package}” kurulsun mu?`, text: text.filter(Boolean).join(' '), yes: 'Kur', ...(p.goes.length ? { list: p.goes } : {}), danger: p.older || p.goes.length > 0 })
  if (yes) await attempt(ask('packages.install-file', { path, package: p.package, version: p.version, goes: p.goes }))
}
