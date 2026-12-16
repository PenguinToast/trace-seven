import { useEffect, useId, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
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
import { Select } from '../Select.tsx'
import { PointerIcon, pointerNotice, fullInfoWarning } from './RoomSettings.tsx'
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
        <header className="mpSetupTitle">
          {props.user && <small>{t('Playing as @{name}', { name: props.user })}</small>}
          <h2>{t('Create room')}</h2>
        </header>
        {defaults !== undefined ? <RoomForm {...props} defaults={defaults} />
          : error ? <>
            <span role="alert">{diagnostic(error)}</span>
            <button disabled={!props.online} onClick={fetchDefaults}>{t('Retry')}</button>
          </> : <span role="status">{t(props.online ? 'Loading…' : 'Reconnecting…')}</span>}
      </div>
    </Modal>
  )
}

const accessChoices = [
  { seats: 'Public seats', watch: 'Anyone can watch', audience: 'public' },
  { seats: 'Invite only', watch: 'Anyone can watch', audience: 'public' },
  { seats: 'Invite only', watch: 'Watch by link', audience: 'link' },
  { seats: 'Invite only', watch: 'No spectators', audience: 'off' },
] as const
const cardVisibility = { off: 'Public cards only', link: 'Full info by separate link', public: 'Full info for anyone' }

function SharingSwitch({ name, label, note, icon, checked, change }: {
  name: string; label: string; note: string; icon: ReactNode; checked: boolean; change: (next: boolean) => void
}) {
  const { t } = useLanguage()
  const desc = useId()
  return <button className="mpOption" data-key={name} role="switch"
    aria-label={label} aria-describedby={desc} aria-checked={checked} onClick={() => change(!checked)}>
    {icon}
    <span><strong>{label}</strong><small id={desc}>{note}</small></span>
    <span className="mpToggle" aria-hidden="true">{t(checked ? 'On' : 'Off')}<i /></span>
  </button>
}

function RoomForm({ user, enter, online, defaults }: Setup & { defaults: RoomDefaults | null }) {
  const { t, diagnostic } = useLanguage()
  const { name, field } = usePlayer(user)
  const [title, setTitle] = useState('')
  const [side, choose] = useState<Side>(defaults?.side ?? 'runner')
  const [format, select] = useState(defaults && Object.hasOwn(formats, defaults.format) ? defaults.format : defaultFormat)
  const [page, show] = useState<'access' | 'share'>()
  const [openDecklists, setOpenDecklists] = useState(defaults?.openDecklists ?? false)
  const [livePointers, setPointers] = useState(defaults?.livePointers ?? true)
  const [allowSpectatorChat, setSpectatorChat] = useState(defaults?.allowSpectatorChat ?? true)
  const [access, setAccess] = useState(defaults && !defaults.isPublic
    ? accessChoices.findIndex((c, i) => i > 0 && c.audience === defaults.audience) : 0)
  const { seats, watch, audience } = accessChoices[access]
  const spectators = audience !== 'off'
  const [hidden, share] = useState<RoomDefaults['hidden']>(defaults?.hidden ?? 'off')
  const publicFullInfo = hidden === 'public'
  function changeAccess(next: number) {
    setAccess(next)
    const viewers = accessChoices[next].audience
    if (viewers === 'off' || (viewers === 'link' && publicFullInfo)) share('off')
  }
  const [busy, wait] = useState(false)
  const [error, report] = useState<string | Message>('')
  async function create() {
    if (busy || !online) return
    wait(true)
    try {
      enter(await rpc<string>('room', { name, title, format, side, openDecklists, livePointers, private: access !== 0,
        spectators, publicSpectators: access !== 0 && audience === 'public',
        allowSpectatorChat, fullInfo: hidden !== 'off', publicFullInfo }))
    } catch (e) {
      report(errorMessage(e))
      wait(false)
    }
  }

  const groups = {
    access: { label: t('Seats & spectators'), icon: 'watch',
      summary: [t(seats), t(watch), ...(spectators ? [t(cardVisibility[hidden])] : [])] },
    share: { label: t('In-game sharing'), icon: 'settings',
      summary: [t(openDecklists ? 'Open decklists' : 'Closed decklists'),
        t(livePointers ? 'Live pointers on' : 'Live pointers off'),
        t(allowSpectatorChat && spectators ? 'Shared chat' : 'Players-only chat')] },
  } as const
  const warning = hidden !== 'off' && <span className="mpFullInfo">{fullInfoWarning(publicFullInfo, t)}</span>
  const directory = <small className="mpDirectoryNote">{t('The lobby shows every room’s name and chosen identities.')}</small>
  return (
    <>
      {!user && field}
      <label>{t('Room name (optional)')}
        <input autoComplete="off" maxLength={roomTitleLimit} placeholder={tableName(name.trim() || 'Guest')}
          value={title} readOnly={busy} onChange={e => { setTitle(e.target.value); report('') }}
          onKeyDown={e => {
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) create()
          }} />
      </label>
      <div className="mpBasics">
        <fieldset>
          <legend>{t('Your side')}</legend>
          <ChoiceGroup value={side} className="mpPair">
            {sides.map(s =>
              <button key={s} className={s} aria-pressed={side === s} onClick={() => choose(s)}>
                <Icon name={s} />{t(sideName(s))}
              </button>)}
          </ChoiceGroup>
        </fieldset>
        <fieldset>
          <legend>{t('Format')}</legend>
          <FormatPicker format={format} onChange={select} describe includeFixed />
        </fieldset>
      </div>
      <div className="mpOptions">
        {(['access', 'share'] as const).map(key => <button key={key} className="mpOption" data-page={key}
          aria-haspopup="dialog" disabled={busy} onClick={e => { e.currentTarget.focus(); show(key) }}>
          <Glyph name={groups[key].icon} />
          <span><strong>{groups[key].label}</strong><small>{groups[key].summary.join(' · ')}</small></span>
          <Glyph name="chevron" />
        </button>)}
      </div>
      {warning}
      {error && <span role="alert">{diagnostic(error)}</span>}
      <div className="mpCreate">
        {directory}
        <button className={'primary ' + side} disabled={busy || !online} onClick={create}>
          {busy ? t('Creating room…') : t('Create as {side}', { side: t(sideName(side)) })} <Glyph name="arrow" />
        </button>
      </div>
      {page && createPortal(
        <Modal close={() => show(undefined)} label={groups[page].label}>
          <div className="mpSetupOptions">
            <header className="mpSetupTitle"><small>{t('Create room')}</small><h2>{groups[page].label}</h2></header>
            {page === 'access' ? <>
              <div className="mpPair mpAccessChoices">
                {accessChoices.map((c, i) => <button key={i} data-access={i} aria-pressed={i === access}
                  onClick={() => changeAccess(i)}>
                  <span>
                    <strong>{t(c.seats)}</strong>
                    <small>{t(c.watch)}{!access && i > 1 && c.audience === defaults?.audience && ' · ' + t('Saved')}</small>
                  </span>
                </button>)}
              </div>
              {directory}
              {spectators && <label>{t('Cards spectators can see')}
                <Select name="hidden" value={hidden} onChange={e => share(e.currentTarget.value as RoomDefaults['hidden'])}>
                  <option value="off">{t(cardVisibility.off)}</option>
                  <option value="link">{t(cardVisibility.link)}</option>
                  {audience === 'public' && <option value="public">{t(cardVisibility.public)}</option>}
                </Select>
              </label>}
            </> : <div className="mpOptions">
              <SharingSwitch name="lists" icon={<Glyph name="deck" />} label={t('Open decklists')}
                note={t('Both players can see each other’s starting list before mulligans.')}
                checked={openDecklists} change={setOpenDecklists} />
              <SharingSwitch name="dots" icon={<PointerIcon />} label={t('Live pointers')}
                note={pointerNotice(spectators, t)} checked={livePointers} change={setPointers} />
              {spectators
                ? <SharingSwitch name="chat" icon={<Glyph name="chat" />} label={t('Spectator chat')}
                    note={t('Players and spectators share this chat throughout the game.')}
                    checked={allowSpectatorChat} change={setSpectatorChat} />
                : <div className="mpOption"><Glyph name="chat" />
                    <span><strong>{t('Players-only chat')}</strong><small>{t('No spectators')}</small></span>
                  </div>}
            </div>}
            <div aria-live="polite">{warning}</div>
            <button className={'primary ' + side} onClick={() => show(undefined)}>{t('Done')} <Glyph name="check" /></button>
          </div>
        </Modal>, document.body)}
    </>
  )
}
