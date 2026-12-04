import { useState } from 'react'
import type { Snapshot } from '../../protocol.ts'
import { rpc } from '../client.ts'
import { Glyph } from '../icons.tsx'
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

export function ViewingLinks({ snap, offline }: { snap: Snapshot; offline?: boolean }) {
  const [page, open] = useState<'links' | 'all' | 'full'>()
  const close = () => open(undefined)
  const match = snap.brief.id
  return <>
    <button aria-haspopup="dialog" onClick={() => open('links')} title="Spectators allowed · Manage links">
      <Glyph name="watch" />Spectators
    </button>
    {page && <Modal close={close} label="Spectators">
      {page === 'links' ? <div className="watchLinks">
        <h2>Spectators</h2>
        <p>{snap.viewing === 'public' ? 'Anyone in Multiplayer' : 'Anyone with an invite'} can follow public cards and the public log. {snap.allowSpectatorChat ? 'Spectators can read and join table chat.' : 'Table chat is for players only.'}</p>
        <WatchLink url={location.origin + watchPath({ match, perspective: 'public', watchKey: snap.watchKey })} name="public cards link" />
        {snap.fullKey && <>
          <h3>Full information</h3>
          <p>Anyone with this separate link can see both hands, facedown cards, draw order and private game events. Share it only with people you trust.</p>
          <WatchLink url={location.origin + watchPath({ match, perspective: 'omni', fullKey: snap.fullKey })} name="full-info link" />
          <button className="bare" disabled={offline} onClick={() => open('full')}>Revoke full-info link</button>
        </>}
        {snap.canCloseViewing &&
          <button className="bare" disabled={offline} onClick={() => open('all')}>Close all viewing</button>}
      </div> : <>
        <h2>{page === 'full' ? 'Revoke full-info link?' : 'Close all viewing?'}</h2>
        <p>{page === 'full' ? 'Full-info viewers will disconnect. Public cards will remain available.' : 'All spectators will disconnect.'} This cannot be reopened in this room. Any cards already seen will still be known.</p>
        <button onClick={() => open('links')}>Cancel</button>
        <button disabled={offline} onClick={async () => {
          await rpc('closeViewing', { match, scope: page })
          close()
        }}>{page === 'full' ? 'Revoke link' : 'Close viewing'}</button>
      </>}
    </Modal>}
  </>
}
