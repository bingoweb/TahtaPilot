import { strings } from '@tahtapilot/theme'
import type { LabDevice } from './labApi.ts'

type Props = {
  devices: LabDevice[]
  confirming: string | null
  busy: boolean
  onRequest: (id: string) => void
  onConfirm: (id: string) => void
  onCancel: () => void
}

export function DevicesPanel({ devices, confirming, busy, onRequest, onConfirm, onCancel }: Props) {
  return (
    <section className="lab-devices">
      <h2 className="lab-label">{strings.lab.devices}</h2>
      {devices.map((device) => (
        <div className="lab-row" key={device.id} data-revoked={device.revokedAt !== null}>
          <span>{device.name}</span>
          <time>{new Date(device.approvedAt * 1000).toLocaleDateString('tr-TR')}</time>
          {device.holdsLease && <span>{strings.lab.connected}</span>}
          {device.revokedAt === null && (confirming === device.id ? (
            <>
              <span>{strings.lab.revokeConfirm(device.name)}</span>
              <button type="button" disabled={busy} onClick={() => onConfirm(device.id)}>{strings.lab.revokeYes}</button>
              <button type="button" disabled={busy} onClick={onCancel}>{strings.lab.revokeNo}</button>
            </>
          ) : (
            <button type="button" disabled={busy} onClick={() => onRequest(device.id)}>{strings.lab.revoke}</button>
          ))}
        </div>
      ))}
    </section>
  )
}
