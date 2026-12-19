import { opaque } from '../../engine/messageFormat.ts'
import { pending } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import type { Snapshot } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
import { RoomSettings } from '../lobby/RoomSettings.tsx'
import { watchPath } from '../lobby/invite.ts'
import { Modal } from '../shared.tsx'

function WatchLink({ url, full }: { url: string; full?: boolean }) {
  const { t } = useLanguage()
  const [result, setResult] = useState<'copied' | 'manual'>()
  const copied = result === 'copied'
  const action = full ? t('Copy full-info link') : t('Copy public cards link')
  const done = full ? t('Copied · full-info link') : t('Copied · public cards link')
  return <>
    <button onClick={async () => {
      try { await navigator.clipboard.writeText(url); setResult('copied') }
      catch { setResult('manual') }
    }}><Glyph name={copied ? 'check' : 'copy'} />{copied ? done : action}</button>
    {result === 'manual' && <input aria-label={full ? t('full-info link') : t('public cards link')}
      autoFocus readOnly value={url} onFocus={e => e.target.select()} />}
  </>
}

type Props = { snap: Snapshot; offline?: boolean }

export function ViewerCount({ snap, offline }: Props) {
  const { t } = useLanguage()
  if (snap.spectator || !snap.viewing) return null
  const count = snap.spectatorNames?.length ?? 0
  return <span className="spectatorCount" data-live={!offline && !!count || undefined}
    aria-label={offline ? t('Reconnecting') : t('{count} watching', { count })}>
    <Glyph name="watch" /><span key={offline ? 'offline' : count}>{offline ? '–' : count}</span>
  </span>
}

export function RoomTitle({ snap, offline, title }: Props & { title?: string }) {
  const { t } = useLanguage()
  const [open, show] = useState(false)
  return <>
    <button className="bare roomContext" title={t('{0} · Room settings', { 0: opaque(title ?? snap.brief.title) })}
      aria-label={t('Room settings')} aria-haspopup="dialog"
      onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(true) }}>
      {title && <small className="context">{title}</small>}
      <ViewerCount snap={snap} offline={offline} />
      <Glyph name="info" />
    </button>
    {open && <Modal menu label={t('Room settings')} close={() => show(false)}>
      <RoomDetails snap={snap} offline={offline} />
    </Modal>}
  </>
}

// The room title on wide screens and the game menu on compact screens
// lead to the same settings, audience and player-only sharing controls.
export function RoomDetails({ snap, offline, compact }: Props & { compact?: boolean }) {
  const { t } = useLanguage()
  const [scope, confirm] = useState<'all' | 'full'>()
  const match = snap.brief.id
  const names = snap.spectatorNames ?? []
  const status = offline ? t('Reconnecting…') : names.length ? t('{0} watching now', { 0: names.length }) : t('No one is watching')
  const links = !snap.spectator && snap.viewing && <div className="viewingActions">
    <WatchLink url={location.origin + watchPath({ match, perspective: 'public', watchKey: snap.watchKey })} />
    {snap.fullKey && <>
      <h3>{t('Full information')}</h3>
      <p>{snap.publicFullInfo
        ? t('Anyone in the lobby or with this link can see both hands, facedown cards, draw order and private game events.')
        : t('Anyone with this separate link can see both hands, facedown cards, draw order and private game events.')}</p>
      <WatchLink full url={location.origin + watchPath({ match, perspective: 'omni', fullKey: snap.fullKey })} />
      <button className="bare" disabled={pending(offline)} onClick={() => confirm('full')}>
        {snap.publicFullInfo ? t('Revoke full-info access') : t('Revoke full-info link')}
      </button>
    </>}
    {snap.canCloseViewing &&
      <button className="bare" disabled={pending(offline)} onClick={() => confirm('all')}>{t('Close all viewing')}</button>}
  </div>
  return <section className="watchLinks" aria-label={t('Room details')}>
    {!compact && <h2>{t('Room settings')}</h2>}
    <RoomSettings room={snap} />
    {links && <>
      <div className="watchHeading" role="status"><Glyph name="watch" /> {status}</div>
      {!offline && !!names.length && (
        <ul className="spectatorList" aria-label={t('Watching now')} tabIndex={0}>
          {names.map(name => <li key={name}><bdi>@{name}</bdi></li>)}
        </ul>
      )}
      {compact ? <details>
        <summary>{t('Share and manage viewing')} <Glyph name="chevron" /></summary>
        {links}
      </details> : links}
      {scope && <Modal close={() => confirm(undefined)} label={t('Confirm viewing change')}>
        <h2>{scope === 'all' ? t('Close all viewing?') : snap.publicFullInfo
          ? t('Revoke full-info access?') : t('Revoke full-info link?')}</h2>
        <p>{scope === 'full' ? t('Full-info viewers will disconnect. Only public cards will remain available.') : t('All spectators will disconnect.')} {t('This cannot be reopened in this room. Any cards already seen will still be known.')}</p>
        <button onClick={() => confirm(undefined)}>{t('Cancel')}</button>
        <button disabled={pending(offline)} onClick={async () => {
          await rpc('closeViewing', { match, scope })
          confirm(undefined)
        }}>{scope === 'full' ? snap.publicFullInfo ? t('Revoke access') : t('Revoke link') : t('Close viewing')}</button>
      </Modal>}
    </>}
  </section>
}
