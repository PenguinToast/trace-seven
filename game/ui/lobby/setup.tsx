import { useState } from 'react'
import { fixedList, formats } from '../../catalog.ts'
import { sides } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { rpc } from '../client.ts'
import { FormatRules } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { useStored } from '../storage.ts'
import { sideName } from '../playerName.ts'

export const points = (format: string) => format === 'starter' ? '6 points' : '7 points'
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
  const [side, choose] = useState<Side>('runner')
  const [format, select] = useState('starter')
  const [listed, list] = useState(false)
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  async function create() {
    if (busy) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, format, side, private: !listed }))
    } catch (e) {
      report((e as Error).message)
      wait(false)
    }
  }
  return (
    <Modal close={close} label="Create room">
      <div className="mpSetup">
        <h2>Create room</h2>
        {field}
        <div role="group" aria-label="Your side" className="mpPair">
          {sides.map(s =>
            <button key={s} className={s} aria-pressed={side === s} onClick={() => choose(s)}>
              <Icon name={s} />{sideName(s)}
            </button>)}
        </div>
        <label>Format
          <select value={format} onChange={e => select(e.target.value)}>
            {Object.entries(formats).map(([id, text]) => <option key={id} value={id}>{text}</option>)}
          </select>
        </label>
        <div className="mpRules">
          Play to {points(format)}. {formatNote(format)}
          <FormatRules format={format} />
        </div>
        <div role="group" aria-label="Who can join" className="mpPair">
          <button aria-pressed={!listed} onClick={() => list(false)}><Glyph name="lock" />Invite only</button>
          <button aria-pressed={listed} onClick={() => list(true)}><Glyph name="lobby" />Public</button>
        </div>
        {listed && <span>Anyone on this server can take the open seat.</span>}
        {error && <span role="alert">{error}</span>}
        <button className={'primary ' + side} disabled={busy || !online} onClick={create}>
          {busy ? 'Creating room…' : 'Create as ' + sideName(side)} <Glyph name="arrow" />
        </button>
      </div>
    </Modal>
  )
}
