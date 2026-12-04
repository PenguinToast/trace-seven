import { useState } from 'react'
import type { Snapshot } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
import { RoomSettings } from '../lobby/RoomSettings.tsx'
import { watchPath } from '../lobby/invite.ts'
import { Modal } from '../shared.tsx'

function WatchLink({ url, name }: { url: string; name: string }) {
  const [copied, copy] = useState(false)
  const [manual, show] = useState(false)
  return <>
    <button onClick={async () => {
      try { await navigator.clipboard.writeText(url); copy(true) }
      catch { show(true) }
    }}><Glyph name={copied ? 'check' : 'copy'} />{copied ? 'Copied · ' : 'Copy '}{name}</button>
    {manual && <input aria-label={name} autoFocus readOnly value={url} onFocus={e => e.target.select()} />}
  </>
}

type Props = { snap: Snapshot; offline?: boolean }

export function ViewerCount({ snap, offline }: Props) {
  if (snap.spectator || !snap.viewing) return null
  const count = snap.spectatorNames?.length ?? 0
  return <span className="spectatorCount" data-live={!offline && !!count || undefined}
    aria-label={offline ? 'Reconnecting' : count + ' watching'}>
    <Glyph name="watch" /><span key={offline ? 'offline' : count}>{offline ? '–' : count}</span>
  </span>
}

export function RoomTitle({ snap, offline, title }: Props & { title?: string }) {
  const [open, show] = useState(false)
  return <>
    <button className="bare roomContext" title={(title ?? snap.brief.title) + ' · Room settings'}
      aria-label="Room settings" aria-haspopup="dialog" onClick={() => show(true)}>
      {title && <small className="context">{title}</small>}
      <ViewerCount snap={snap} offline={offline} />
      <Glyph name="info" />
    </button>
    {open && <Modal label="Room settings" close={() => show(false)}>
      <RoomDetails snap={snap} offline={offline} />
    </Modal>}
  </>
}

// The room title on wide screens and the game menu on compact screens
// lead to the same settings, audience and player-only sharing controls.
export function RoomDetails({ snap, offline, compact }: Props & { compact?: boolean }) {
  const [scope, confirm] = useState<'all' | 'full'>()
  const match = snap.brief.id
  const names = snap.spectatorNames ?? []
  const status = offline ? 'Reconnecting…' : names.length ? names.length + ' watching now' : 'No one is watching'
  const revoke = snap.publicFullInfo ? 'Revoke full-info access' : 'Revoke full-info link'
  const links = !snap.spectator && snap.viewing && <div className="viewingActions">
    <WatchLink url={location.origin + watchPath({ match, perspective: 'public', watchKey: snap.watchKey })} name="public cards link" />
    {snap.fullKey && <>
      <h3>Full information</h3>
      <p>{snap.publicFullInfo ? 'Anyone in the lobby or with this link' : 'Anyone with this separate link'} can see both hands, facedown cards, draw order and private game events.</p>
      <WatchLink url={location.origin + watchPath({ match, perspective: 'omni', fullKey: snap.fullKey })} name="full-info link" />
      <button className="bare" disabled={offline} onClick={() => confirm('full')}>{revoke}</button>
    </>}
    {snap.canCloseViewing &&
      <button className="bare" disabled={offline} onClick={() => confirm('all')}>Close all viewing</button>}
  </div>
  return <section className="watchLinks" aria-label="Room details">
    {!compact && <h2>Room settings</h2>}
    <RoomSettings room={snap} />
    {links && <>
      <div className="watchHeading" role="status"><Glyph name="watch" /> {status}</div>
      {!offline && !!names.length && (
        <ul className="spectatorList" aria-label="Watching now" tabIndex={0}>
          {names.map(name => <li key={name}><bdi>@{name}</bdi></li>)}
        </ul>
      )}
      {compact ? <details>
        <summary>Share and manage viewing <Glyph name="chevron" /></summary>
        {links}
      </details> : links}
      {scope && <Modal close={() => confirm(undefined)} label="Confirm viewing change">
        <h2>{scope === 'full' ? revoke + '?' : 'Close all viewing?'}</h2>
        <p>{scope === 'full' ? 'Full-info viewers will disconnect. Only public cards will remain available.' : 'All spectators will disconnect.'} This cannot be reopened in this room. Any cards already seen will still be known.</p>
        <button onClick={() => confirm(undefined)}>Cancel</button>
        <button disabled={offline} onClick={async () => {
          await rpc('closeViewing', { match, scope })
          confirm(undefined)
        }}>{scope === 'full' ? snap.publicFullInfo ? 'Revoke access' : 'Revoke link' : 'Close viewing'}</button>
      </Modal>}
    </>}
  </section>
}
