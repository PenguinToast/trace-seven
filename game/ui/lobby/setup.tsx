import { useState } from 'react'
import { fixedList } from '../../catalog.ts'
import { roomTitleLimit, sides, tableName } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { rpc } from '../client.ts'
import { defaultFormat, FormatPicker } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { useStored } from '../storage.ts'
import { sideName } from '../playerName.ts'

export function formatNote(format: string) {
  if (fixedList(format)) return 'Both players get a preset deck.'
  if (format === 'system_gateway') return 'Choose a System Gateway deck.'
  return 'Choose a faction sparring deck or another legal deck.'
}

export function usePlayer(user: string | null) {
  const [nickname, set] = useStored('nickname', '')
  const field = user ? <span className="mpAccount">Playing as @{user}</span> :
    <label>Guest name
      <input maxLength={24} autoComplete="nickname" placeholder="Guest" value={nickname}
        onChange={e => set(e.target.value)} />
    </label>
  return { name: user ?? nickname, field }
}

export function CreateRoom({ user, close, enter, online }: {
  user: string | null
  online: boolean
  close: () => void
  enter: (room: string) => void
}) {
  const { name, field } = usePlayer(user)
  const [title, setTitle] = useState('')
  const [side, choose] = useState<Side>('runner')
  const [format, select] = useState(defaultFormat)
  const [listed, list] = useState(false)
  const [viewers, allow] = useState<'off' | 'board' | 'full'>('off')
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  async function create() {
    if (busy || !online) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, title, format, side, private: !listed,
        spectators: viewers !== 'off', fullInfo: viewers === 'full' }))
    } catch (e) {
      report((e as Error).message)
      wait(false)
    }
  }
  return (
    <Modal close={close} label="Create room">
      <div className="mpSetup">
        <h2>Create room</h2>
        <label>Room name (optional)
          <input autoComplete="off" maxLength={roomTitleLimit} placeholder={tableName(name.trim() || 'Guest')}
            value={title} readOnly={busy} onChange={e => { setTitle(e.target.value); report('') }}
            onKeyDown={e => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) create()
            }} />
        </label>
        <div className="mpPlayer">
          {field}
          <div role="group" aria-label="Your side" className="mpPair">
            {sides.map(s =>
              <button key={s} className={s} aria-pressed={side === s} onClick={() => choose(s)}>
                <Icon name={s} />{sideName(s)}
              </button>)}
          </div>
        </div>
        <FormatPicker format={format} onChange={select} describe includeFixed />
        <fieldset>
          <legend>Who can join</legend>
          <div className="mpPair">
            <button aria-pressed={!listed} onClick={() => list(false)}><Glyph name="lock" />Invite only</button>
            <button aria-pressed={listed} onClick={() => list(true)}><Glyph name="lobby" />Public</button>
          </div>
        </fieldset>
        <fieldset>
          <legend>Spectators</legend>
          <div className="mpPair mpViewers">
            <button aria-pressed={viewers === 'off'} onClick={() => allow('off')}>None</button>
            <button aria-pressed={viewers === 'board'} onClick={() => allow('board')}>Public cards</button>
            <button aria-pressed={viewers === 'full'} aria-label="Public cards + full-info link"
              onClick={() => allow('full')}>+ Full-info link</button>
          </div>
        </fieldset>
        <div className="mpAccessNote" aria-live="polite">
          <span>{listed ? 'Anyone in the lobby' : 'Anyone with the invite'} can join{viewers === 'off'
            ? '. Spectating is off.' : ' or, if both players agree, watch public cards.'}</span>
          <div className="mpFullInfo" aria-hidden={viewers !== 'full'}>
            <span>{fullInfoWarning}</span>
          </div>
        </div>
        {error && <span role="alert">{error}</span>}
        <button className={'primary ' + side} disabled={busy || !online} onClick={create}>
          {busy ? 'Creating room…' : 'Create as ' + sideName(side)} <Glyph name="arrow" />
        </button>
      </div>
    </Modal>
  )
}

const fullInfoWarning = 'Either player can share a separate full-info link. It reveals both hands, facedown cards and draw order, even to a player using a second account. Share only with people you trust.'

export function viewingNotice(inviteOnly: boolean, full?: boolean) {
  return <>
    {inviteOnly ? 'Invite holders' : 'Anyone in the lobby'} can watch public cards once both players agree.
    {full && <span className="mpFullInfo"> {fullInfoWarning}</span>}
  </>
}
