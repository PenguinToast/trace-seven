import { useState } from 'react'
import { fixedList } from '../../catalog.ts'
import { roomTitleLimit, sides, tableName } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { rpc } from '../client.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { defaultFormat, FormatPicker } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { useStored } from '../storage.ts'
import { fullInfoWarning } from './RoomSettings.tsx'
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
  const [isPublic, setPublic] = useState(false)
  const [audience, allow] = useState<'off' | 'link' | 'public'>('off')
  const viewers = isPublic ? 'public' : audience
  const [allowSpectatorChat, setSpectatorChat] = useState(true)
  const [hidden, share] = useState<'off' | 'link' | 'public'>('off')
  const publicFullInfo = hidden === 'public'
  function changeViewers(next: typeof audience) {
    allow(next)
    if (next === 'off' || (next !== 'public' && publicFullInfo)) share('off')
  }
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  async function create() {
    if (busy || !online) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, title, format, side, private: !isPublic,
        spectators: viewers !== 'off', publicSpectators: !isPublic && viewers === 'public',
        allowSpectatorChat, fullInfo: hidden !== 'off', publicFullInfo }))
    } catch (e) {
      report((e as Error).message)
      wait(false)
    }
  }
  return (
    <Modal close={close} label="Create room">
      <div className="mpSetup">
        <h2><Glyph name="lobby" /> Create room</h2>
        <label>Room name (optional)
          <input autoComplete="off" maxLength={roomTitleLimit} placeholder={tableName(name.trim() || 'Guest')}
            value={title} readOnly={busy} onChange={e => { setTitle(e.target.value); report('') }}
            onKeyDown={e => {
              if (e.key === 'Enter' && !e.nativeEvent.isComposing) create()
            }} />
        </label>
        <span className="mpDirectoryNote">The lobby shows every room’s name and chosen identities.</span>
        <div className="mpPlayer">
          {field}
          <ChoiceGroup value={side} role="group" aria-label="Your side" className="mpPair">
            {sides.map(s =>
              <button key={s} className={s} aria-pressed={side === s} onClick={() => choose(s)}>
                <Icon name={s} />{sideName(s)}
              </button>)}
          </ChoiceGroup>
        </div>
        <FormatPicker format={format} onChange={select} describe includeFixed />
        <fieldset>
          <legend>Who can join</legend>
          <ChoiceGroup value={isPublic} className="mpPair">
            <button aria-pressed={!isPublic} onClick={() => {
              setPublic(false)
              changeViewers(audience)
            }}><Glyph name="lock" />Invite only</button>
            <button aria-pressed={isPublic} onClick={() => setPublic(true)}><Glyph name="lobby" />Public</button>
          </ChoiceGroup>
        </fieldset>
        <fieldset>
          <legend>Who can watch</legend>
          <ChoiceGroup value={viewers} className="mpPair mpViewers">
            <button disabled={isPublic} aria-pressed={viewers === 'off'}
              onClick={() => changeViewers('off')}>Off</button>
            <button disabled={isPublic} aria-pressed={viewers === 'link'} onClick={() => changeViewers('link')}>By link</button>
            <button aria-pressed={viewers === 'public'} onClick={() => { if (!isPublic) changeViewers('public') }}>
              <Glyph name="watch" />Anyone
            </button>
          </ChoiceGroup>
        </fieldset>
        {viewers !== 'off' && <fieldset className="mpSharing">
          <legend>Who can see hidden cards</legend>
          <ChoiceGroup value={hidden} className="mpPair mpViewers">
            <button aria-pressed={hidden === 'off'} onClick={() => share('off')}>No one</button>
            <button aria-pressed={hidden === 'link'} onClick={() => share('link')}>By link</button>
            <button disabled={viewers !== 'public'} aria-pressed={publicFullInfo}
              onClick={() => share('public')}><Glyph name="watch" />Anyone</button>
          </ChoiceGroup>
        </fieldset>}
        <div className="mpAccessNote">
          <div aria-live="polite">
            <span key={viewers + hidden} className={hidden === 'off' ? '' : 'mpFullInfo'}>
              {hidden !== 'off' ? fullInfoWarning(publicFullInfo)
                : viewers === 'off' ? 'Only invited players can enter. Spectating is off.'
                : (viewers === 'public' ? 'Anyone in the lobby' : 'Anyone with an invite or watch link') +
                  ' can watch public cards. Hands and facedown cards stay hidden.'}
            </span>
          </div>
          {viewers !== 'off' && <div className="mpPermissions">
            <label>
              <input type="checkbox" checked={allowSpectatorChat}
                onChange={e => setSpectatorChat(e.currentTarget.checked)} />
              Allow spectator chat during play
            </label>
            {!allowSpectatorChat && <span>Chat becomes players-only when the game starts.</span>}
          </div>}
        </div>
        {error && <span role="alert">{error}</span>}
        <button className={'primary ' + side} disabled={busy || !online} onClick={create}>
          {busy ? 'Creating room…' : 'Create as ' + sideName(side)} <Glyph name="arrow" />
        </button>
      </div>
    </Modal>
  )
}
