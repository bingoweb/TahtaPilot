// What opens by itself when an account logs in.
import { useState } from 'preact/hooks'
import { ask } from '../bridge.ts'
import { Button, Page, State, Switch, Tabs, Waiting } from '../parts.tsx'
import type { Of } from '../requests.ts'
import { attempt, confirm, useAsk, useBoard, useCan } from '../state.ts'
import { account } from '../text.ts'
import type { Login, Opens, Program } from '../types.ts'

export function Startup() {
  const { data: login, error, again } = useAsk<Login>('login.get')
  const [chosen, setChosen] = useState<string | null>(null)
  const user = chosen ?? login?.auto ?? login?.users[0]?.user ?? ''
  const can = useCan()
  return (
    <Page title="Açılış programları" note={can('startup.set') ? 'Oturum açılınca kendiliğinden başlayanlar. Değişiklik, hesabın sonraki girişinde geçerli olur.' : 'Oturum açılınca kendiliğinden başlayanlar.'}>
      {!login ? <Waiting error={error} again={again} /> : (
        <>
          <div className="y-bar"><Tabs now={user} choose={setChosen} tabs={login.users.map((u) => [u.user, account(u)])} /></div>
          {user && <OfUser key={user} user={user} />}
        </>
      )}
    </Page>
  )
}

function OfUser({ user }: { user: string }) {
  const { data, error, again } = useAsk<Opens[]>('startup.get', { user })
  const [parts, setParts] = useState(false)
  const can = useCan()
  const now = useBoard((s) => s.status?.desktop)
  // A Windows board sees an account's own entries only while it is logged in.
  const own = !can('startup.add') && now?.user !== user
  const set = async (what: Of<'startup'>, given: object, done: string) => {
    await attempt(ask(`startup.${what}`, { user, ...given }), done)
    again()
  }
  if (!data) return <section className="y-panel y-list-device" data-kind="grafit"><div className="y-panel__head y-list-head"><h2>Açılışta başlayanlar</h2></div><Waiting error={error} again={again} /></section>
  const rows = data.filter((r) => parts || !r.part)
  return (
    <section className="y-panel y-list-device" data-kind="grafit">
      <div className="y-panel__head y-list-head">
        <h2>Açılışta başlayanlar</h2><span className="y-count">{rows.length}</span>
        <div className="y-acts y-list-head__actions">
          {can('startup.add') && <Add has={data} add={(p) => set('add', { id: p.id }, `“${p.name}” artık oturum açılınca başlar.`)} />}
          {data.some((r) => r.part) && <Switch on={parts} label="Masaüstünün parçalarını da göster" onChange={setParts} />}
        </div>
      </div>
      {own && <p className="y-note">Bu hesabın kendi programları, hesap oturum açıkken görünür.</p>}
      {!rows.length ? <State icon="programlar" title="Kendiliğinden başlayan program yok" /> : (
        <ul className="y-rows">
          {rows.map((r) => {
            const name = r.name ?? r.id.replace(/\.desktop$/, '')
            return (
              <li key={r.id}>
                <span className="y-rows__text"><strong>{name}</strong><small title={r.command ?? ''}>{r.about ?? r.command}</small></span>
                {!r.system && can('startup.remove') && <Button kind="plain" onClick={async () => {
                  const yes = await confirm({ title: `“${name}” listeden çıkarılsın mı?`, text: 'Program tahtada kalır, yalnız kendiliğinden başlamaz.', yes: 'Çıkar' })
                  if (yes) void set('remove', { id: r.id }, `“${name}” listeden çıkarıldı.`)
                }}>Çıkar</Button>}
                {!can('startup.set') ? <span className="y-muted">{r.on ? 'Başlar' : 'Başlamaz'}</span> : <Switch on={r.on} label={r.on ? 'Başlar' : 'Başlamaz'} onChange={async (on) => {
                  const yes = on || !r.part || await confirm({ title: `“${name}” başlamasın mı?`, text: 'Bu, masaüstünün bir parçasıdır. Kapatılınca tahtanın bir özelliği çalışmayabilir.', yes: 'Kapat', danger: true })
                  if (yes) void set('set', { id: r.id, on }, on ? `“${name}” artık oturum açılınca başlar.` : `“${name}” artık kendiliğinden başlamaz.`)
                  else again()
                }} />}
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}

function Add({ has, add }: { has: Opens[]; add: (program: Program) => Promise<void> }) {
  const { data } = useAsk<Program[]>('programs.list')
  const all = (data ?? []).filter((p) => p.file.startsWith('/usr/share/applications/') && !has.some((r) => r.id === p.id))
  return (
    <select className="y-field" value="" disabled={!all.length} aria-label="Program ekle" onChange={(e) => {
      const program = all.find((p) => p.id === e.currentTarget.value)
      e.currentTarget.value = ''
      if (program) void add(program)
    }}>
      <option value="">Program ekle…</option>
      {all.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
    </select>
  )
}
