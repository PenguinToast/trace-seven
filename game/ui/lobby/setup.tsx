import { useState } from 'react'
import { fixedList } from '../../catalog.ts'
import { roomTitleLimit, sides, tableName, type RoomInfo } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import { rpc } from '../client.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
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
  const [isPublic, setPublic] = useState(false)
  const [audience, allow] = useState<'off' | 'link' | 'public'>('off')
  const viewers = isPublic ? 'public' : audience
  const [allowSpectatorChat, setSpectatorChat] = useState(true)
  const [fullInfo, share] = useState(false)
  const [busy, wait] = useState(false)
  const [error, report] = useState('')
  async function create() {
    if (busy || !online) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, title, format, side, private: !isPublic,
        spectators: viewers !== 'off', publicSpectators: !isPublic && viewers === 'public', allowSpectatorChat, fullInfo }))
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
              if (audience === 'off') share(false)
            }}><Glyph name="lock" />Invite only</button>
            <button aria-pressed={isPublic} onClick={() => setPublic(true)}><Glyph name="lobby" />Public</button>
          </ChoiceGroup>
        </fieldset>
        <fieldset>
          <legend>Who can watch</legend>
          <ChoiceGroup value={viewers} className="mpPair mpViewers">
            <button disabled={isPublic} aria-pressed={viewers === 'off'}
              onClick={() => { allow('off'); share(false) }}>Off</button>
            <button disabled={isPublic} aria-pressed={viewers === 'link'} onClick={() => allow('link')}>By link</button>
            <button aria-pressed={viewers === 'public'} onClick={() => { if (!isPublic) allow('public') }}>
              <Glyph name="watch" />Anyone
            </button>
          </ChoiceGroup>
        </fieldset>
        <div className="mpAccessNote">
          <div aria-live="polite">
            <span key={isPublic ? 'open' : viewers}>{isPublic
              ? 'Anyone can join or watch public cards. Hands and facedown cards stay hidden.'
              : viewers === 'public' ? 'Seats require an invite. Anyone can see chosen identities, watch public cards and join room chat.'
              : viewers === 'link' ? 'Everyone sees the room name and chosen identities. Only people with an invite or watch link can watch public cards.'
              : 'Everyone sees the room name and chosen identities. Seats require an invite and spectating is off.'}</span>
          </div>
          {viewers !== 'off' && <div className="mpPermissions">
            <label>
              <input type="checkbox" checked={allowSpectatorChat}
                onChange={e => setSpectatorChat(e.currentTarget.checked)} />
              Allow spectator chat during play
            </label>
            <label className="mpShare">
              <input type="checkbox" checked={fullInfo} onChange={e => share(e.currentTarget.checked)} />
              Allow a full-info link
            </label>
            {!allowSpectatorChat && <span>Chat becomes players-only when the game starts.</span>}
            {fullInfo && <span className="mpFullInfo">{fullInfoWarning}</span>}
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

const fullInfoWarning = 'Anyone with this separate link can see both hands, facedown cards and draw order. Both players must agree and either can revoke it.'

export function viewingNotice(room: RoomInfo) {
  return <>
    <strong>{room.private && !room.publicSpectators ? 'Spectators by link' : 'Public spectators'}</strong>
    {room.private && !room.publicSpectators
      ? 'An invite or watch link shows public cards.'
      : 'Anyone in the lobby can watch public cards.'}
    {room.allowSpectatorChat ? ' Players and spectators share chat.' : ' Only players can chat during play.'}
    {room.private && ' Either player can close viewing.'}
    {room.fullInfo && <span className="mpFullInfo"> {fullInfoWarning}</span>}
  </>
}
