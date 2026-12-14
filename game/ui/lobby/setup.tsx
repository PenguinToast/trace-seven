import { useEffect, useState } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { fixedList, formats } from '../../catalog.ts'
import { roomTitleLimit, sides, tableName, type RoomDefaults } from '../../protocol.ts'
import type { Side } from '../../types.ts'
import type { Message } from '../../engine/messages.ts'
import { errorMessage } from '../../engine/messageError.ts'
import { rpc } from '../client.ts'
import { ChoiceGroup } from '../ChoiceGroup.tsx'
import { defaultFormat, FormatPicker } from '../formatRules.tsx'
import { Glyph, Icon } from '../icons.tsx'
import { Modal } from '../shared.tsx'
import { useStored } from '../storage.ts'
import { DecklistNote, fullInfoWarning } from './RoomSettings.tsx'
import { sideName } from '../playerName.ts'

export function formatNote(format: string) {
  if (fixedList(format)) return 'Both players get a preset deck.'
  if (format === 'system_gateway') return 'Choose a System Gateway deck.'
  return 'Choose a faction sparring deck or another legal deck.'
}

export function usePlayer(user: string | null) {
  const { t } = useLanguage()
  const [nickname, set] = useStored('nickname', '')
  const field = user ? <span className="mpAccount">{t('Playing as @{name}', { name: user })}</span> :
    <label>{t('Guest name')}
      <input maxLength={24} autoComplete="nickname" placeholder={t('Guest')} value={nickname}
        onChange={e => set(e.target.value)} />
    </label>
  return { name: user ?? nickname, field }
}

type Setup = {
  user: string | null
  online: boolean
  enter: (room: string) => void
}

// Read on each open so a room created on another device counts, too.
// Don't fall back to public seats if an account's settings fail to load.
export function CreateRoom({ close, ...props }: Setup & { close: () => void }) {
  const { t, diagnostic } = useLanguage()
  const [defaults, load] = useState<RoomDefaults | null>()
  const [error, report] = useState<string | Message>('')
  function fetchDefaults() {
    report('')
    void rpc<RoomDefaults | null>('roomDefaults').then(load, e => report(errorMessage(e)))
  }
  useEffect(fetchDefaults, [])
  return (
    <Modal close={close} label={t('Create room')}>
      <div className="mpSetup">
        <h2><Glyph name="lobby" /> {t('Create room')}</h2>
        {defaults !== undefined ? <RoomForm {...props} defaults={defaults} />
          : error ? <>
            <span role="alert">{diagnostic(error)}</span>
            <button disabled={!props.online} onClick={fetchDefaults}>{t('Retry')}</button>
          </> : <span role="status">{t(props.online ? 'Loading…' : 'Reconnecting…')}</span>}
      </div>
    </Modal>
  )
}

function RoomForm({ user, enter, online, defaults }: Setup & { defaults: RoomDefaults | null }) {
  const { t, locale, diagnostic } = useLanguage()
  const { name, field } = usePlayer(user)
  const [title, setTitle] = useState('')
  const [side, choose] = useState<Side>(defaults?.side ?? 'runner')
  const [format, select] = useState(defaults && Object.hasOwn(formats, defaults.format) ? defaults.format : defaultFormat)
  const [openDecklists, setOpenDecklists] = useState(defaults?.openDecklists ?? false)
  // The standalone “Open” translation is a verb (open an invite).
  const closedLabel = locale === 'en' ? 'Closed' : t('Closed decklists')
  const openLabel = locale === 'en' ? 'Open' : t('Open decklists')
  const [isPublic, setPublic] = useState(defaults?.isPublic ?? true)
  const [audience, allow] = useState<RoomDefaults['audience']>(defaults?.audience ?? 'public')
  const viewers = isPublic ? 'public' : audience
  const [allowSpectatorChat, setSpectatorChat] = useState(defaults?.allowSpectatorChat ?? true)
  const [hidden, share] = useState<RoomDefaults['hidden']>(defaults?.hidden ?? 'off')
  const publicFullInfo = hidden === 'public'
  function changeViewers(next: typeof audience) {
    allow(next)
    if (next === 'off' || (next !== 'public' && publicFullInfo)) share('off')
  }
  const [busy, wait] = useState(false)
  const [error, report] = useState<string | Message>('')
  async function create() {
    if (busy || !online) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, title, format, side, openDecklists, private: !isPublic,
        spectators: viewers !== 'off', publicSpectators: !isPublic && viewers === 'public',
        allowSpectatorChat, fullInfo: hidden !== 'off', publicFullInfo }))
    } catch (e) {
      report(errorMessage(e))
      wait(false)
    }
  }
  return (
    <>
      <label>{t('Room name (optional)')}
        <input autoComplete="off" maxLength={roomTitleLimit} placeholder={tableName(name.trim() || 'Guest')}
          value={title} readOnly={busy} onChange={e => { setTitle(e.target.value); report('') }}
          onKeyDown={e => {
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) create()
          }} />
      </label>
      <span className="mpDirectoryNote">{t('The lobby shows every room’s name and chosen identities.')}</span>
      <div className="mpPlayer">
        {field}
        <ChoiceGroup value={side} role="group" aria-label={t('Your side')} className="mpPair">
          {sides.map(s =>
            <button key={s} className={s} aria-pressed={side === s} onClick={() => choose(s)}>
              <Icon name={s} />{t(sideName(s))}
            </button>)}
        </ChoiceGroup>
      </div>
      <FormatPicker format={format} onChange={select} describe includeFixed />
      <fieldset className="mpDecklists">
        <legend>{t('Decklists')}</legend>
        <ChoiceGroup value={openDecklists} className="mpPair">
          <button aria-pressed={!openDecklists} onClick={() => setOpenDecklists(false)}>{closedLabel}</button>
          <button aria-pressed={openDecklists} onClick={() => setOpenDecklists(true)}>{openLabel}</button>
        </ChoiceGroup>
        <div aria-live="polite"><DecklistNote open={openDecklists} /></div>
      </fieldset>
      <fieldset>
        <legend>{t('Who can join')}</legend>
        <ChoiceGroup value={isPublic} className="mpPair">
          <button aria-pressed={!isPublic} onClick={() => {
            setPublic(false)
            changeViewers(audience)
          }}><Glyph name="lock" />{t('Invite only')}</button>
          <button aria-pressed={isPublic} onClick={() => setPublic(true)}><Glyph name="lobby" />{t('Public')}</button>
        </ChoiceGroup>
      </fieldset>
      <fieldset>
        <legend>{t('Who can watch')}</legend>
        <ChoiceGroup value={viewers} className="mpPair mpViewers">
          <button disabled={isPublic} aria-pressed={viewers === 'off'}
            onClick={() => changeViewers('off')}>{t('Off')}</button>
          <button disabled={isPublic} aria-pressed={viewers === 'link'} onClick={() => changeViewers('link')}>{t('By link')}</button>
          <button aria-pressed={viewers === 'public'} onClick={() => { if (!isPublic) changeViewers('public') }}>
            <Glyph name="watch" />{t('Anyone')}
          </button>
        </ChoiceGroup>
      </fieldset>
      {viewers !== 'off' && <fieldset className="mpSharing">
        <legend>{t('Who can see hidden cards')}</legend>
        <ChoiceGroup value={hidden} className="mpPair mpViewers">
          <button aria-pressed={hidden === 'off'} onClick={() => share('off')}>{t('No one')}</button>
          <button aria-pressed={hidden === 'link'} onClick={() => share('link')}>{t('By link')}</button>
          <button disabled={viewers !== 'public'} aria-pressed={publicFullInfo}
            onClick={() => share('public')}><Glyph name="watch" />{t('Anyone')}</button>
        </ChoiceGroup>
      </fieldset>}
      {viewers !== 'off' && <div className="mpAccessNote">
        <div aria-live="polite">
          <span key={viewers + hidden} className={hidden === 'off' ? '' : 'mpFullInfo'}>
            {hidden !== 'off' ? fullInfoWarning(publicFullInfo, t)
              : t('{audience} can watch public cards. Hands and facedown cards stay hidden.', { audience: t(viewers === 'public' ? 'Anyone in the lobby' : 'Anyone with an invite or watch link') })}
          </span>
        </div>
        <div className="mpPermissions">
          <label>
            <input type="checkbox" checked={allowSpectatorChat}
              onChange={e => setSpectatorChat(e.currentTarget.checked)} />
            {t('Allow spectator chat during play')}
          </label>
        </div>
      </div>}
      {error && <span role="alert">{diagnostic(error)}</span>}
      <button className={'primary ' + side} disabled={busy || !online} onClick={create}>
        {busy ? t('Creating room…') : t('Create as {side}', { side: t(sideName(side)) })} <Glyph name="arrow" />
      </button>
    </>
  )
}
