import { opaque } from '../../engine/messageFormat.ts'
import { pending } from '../disabled.ts'
import { useContext, useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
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
import { useMotionPreferences } from '../motionPreferences.tsx'
import { dismissMenu, Modal } from '../shared.tsx'
import { AccountStorage, useStored } from '../storage.ts'
import { offerJoinPush } from './JoinPushSettings.tsx'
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
  const field = user ? <span className="mpAccount">{t('Playing as @{name}', { name: opaque(user) })}</span> :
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

// Measure the natural content separately so the dialog and Done button
// follow optional fields without stretching the type or retaining hidden inputs.
function MenuBody({ children }: { children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  const { reduce, systemReduced } = useMotionPreferences()
  useLayoutEffect(() => {
    if (reduce || systemReduced) return
    const body = ref.current!
    let previous: DOMRectReadOnly | undefined
    let motion: Animation | undefined
    const resize = new ResizeObserver(([{ contentRect: next }]) => {
      const from = motion?.playState === 'running' ? body.getBoundingClientRect().height : previous?.height
      motion?.cancel()
      // Rotation and changes of pane width should reflow immediately.
      if (previous?.width === next.width && from && Math.abs(next.height - from) > 1)
        motion = body.animate([
          { height: from + 'px', overflow: 'clip' },
          { height: next.height + 'px', overflow: 'clip' },
        ], { duration: 180, easing: 'ease-out' })
      previous = next
    })
    resize.observe(body.firstElementChild!)
    return () => { resize.disconnect(); motion?.cancel() }
  }, [reduce, systemReduced])
  return <div className="mpMenuBody" ref={ref}><div>{children}</div></div>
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
    <Modal menu close={close} label={t('Create room')}>
      <div className="mpSetup">
        <header className="mpSetupTitle">
          {props.user && <small>{t('Playing as @{name}', { name: opaque(props.user) })}</small>}
          <h2>{t('Create room')}</h2>
        </header>
        <MenuBody>
          {defaults !== undefined ? <RoomForm {...props} defaults={defaults} />
            : error ? <>
              <span role="alert">{diagnostic(error)}</span>
              <button disabled={pending(!props.online)} onClick={fetchDefaults}>{t('Retry')}</button>
            </> : <span role="status">{t(props.online ? 'Loading…' : 'Reconnecting…')}</span>}
        </MenuBody>
      </div>
    </Modal>
  )
}

const watchSummary = { public: 'Anyone can watch', link: 'Watch by link', off: 'No spectators' } as const
const cardVisibility = { off: 'Public cards only', link: 'Full info by separate link', public: 'Full info for anyone' } as const

// Older public setups could pair a saved invite-only audience with a different
// room's card visibility. Narrowing access must never revive that permission.
function allowedVisibility(audience: RoomDefaults['audience'], hidden: RoomDefaults['hidden']) {
  return audience === 'off' || (audience === 'link' && hidden === 'public') ? 'off' : hidden
}

function SharingSwitch({ name, label, note, icon, checked, change }: {
  name: string; label: string; note: string; icon: ReactNode; checked: boolean; change: (next: boolean) => void
}) {
  const { t } = useLanguage()
  const desc = useId()
  return <button className="mpOption" data-key={name} role="switch"
    aria-label={label} aria-describedby={desc} aria-checked={checked} onClick={() => change(!checked)}>
    {icon}
    <span><strong>{label}</strong><small id={desc}>{note}</small></span>
    <span className="mpToggle" aria-hidden="true"><span>{t('On')}</span><span>{t('Off')}</span><i /></span>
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
  const [isPublic, setPublic] = useState(defaults?.isPublic ?? true)
  const [audience, setAudience] = useState<RoomDefaults['audience']>(defaults?.audience ?? 'public')
  const spectators = audience !== 'off'
  const [hidden, share] = useState(allowedVisibility(audience, defaults?.hidden ?? 'off'))
  const publicFullInfo = hidden === 'public'
  function changeAudience(next: RoomDefaults['audience']) {
    setAudience(next)
    share(allowedVisibility(next, hidden))
  }
  const [busy, wait] = useState(false)
  const [error, report] = useState<string | Message>('')
  const account = useContext(AccountStorage)
  async function create(control: HTMLElement) {
    if (busy || !online) return
    wait(true)
    try {
      const room = await rpc<string>('room', { name, title, format, side, openDecklists, livePointers, private: !isPublic,
        spectators: audience,
        allowSpectatorChat, fullInfo: hidden !== 'off', publicFullInfo })
      offerJoinPush(account, room)
      // Dismissing setup while waiting cannot cancel the new seat.
      if (!control.isConnected || control.closest('dialog[inert]')) return enter(room)
      dismissMenu(control, () => enter(room))
    } catch (e) {
      report(errorMessage(e))
      wait(false)
    }
  }

  const groups = {
    access: { label: t('Seats & spectators'), icon: 'watch',
      summary: [t(isPublic ? 'Public seats' : 'Invite only'), t(watchSummary[audience]), ...(spectators ? [t(cardVisibility[hidden])] : [])] },
    share: { label: t('In-game sharing'), icon: 'settings',
      summary: [t(openDecklists ? 'Open decklists' : 'Closed decklists'),
        t(livePointers ? 'Live pointers on' : 'Live pointers off'),
        t(allowSpectatorChat && spectators ? 'Shared chat' : 'Players-only chat')] },
  } as const
  const warning = hidden !== 'off' && <span key={hidden} className="mpFullInfo">{fullInfoWarning(publicFullInfo, t)}</span>
  const directory = <small className="mpDirectoryNote">{t('The lobby shows every room’s name and chosen identities.')}</small>
  return (
    <>
      {!user && field}
      <label>{t('Room name (optional)')}
        <input autoComplete="off" maxLength={roomTitleLimit} placeholder={tableName(name.trim() || 'Guest')}
          value={title} readOnly={busy} onChange={e => { setTitle(e.target.value); report('') }}
          onKeyDown={e => {
            if (e.key === 'Enter' && !e.nativeEvent.isComposing) create(e.currentTarget)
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
          aria-haspopup="dialog" disabled={pending(busy)} onClick={e => { e.currentTarget.focus({ preventScroll: true }); show(key) }}>
          <Glyph name={groups[key].icon} />
          <span><strong>{groups[key].label}</strong><small>{groups[key].summary.join(' · ')}</small></span>
          <Glyph name="chevron" />
        </button>)}
      </div>
      {warning}
      {error && <span role="alert">{diagnostic(error)}</span>}
      <div className="mpCreate">
        {directory}
        <button className={'primary ' + side} disabled={pending(busy || !online)} onClick={e => create(e.currentTarget)}>
          {busy ? t('Creating room…') : t('Create as {side}', { side: t(sideName(side)) })} <Glyph name="arrow" />
        </button>
      </div>
      {page && createPortal(
        <Modal close={() => show(undefined)} label={groups[page].label}>
          <div className="mpSetupOptions">
            <header className="mpSetupTitle"><small>{t('Create room')}</small><h2>{groups[page].label}</h2></header>
            <MenuBody>
              {page === 'access' ? <>
                <fieldset>
                  <legend>{t('Who can join')}</legend>
                  <ChoiceGroup value={isPublic} className="mpPair">
                    <button data-join="public" aria-pressed={isPublic} onClick={() => setPublic(true)}>{t('Anyone')}</button>
                    <button data-join="invite" aria-pressed={!isPublic} onClick={() => setPublic(false)}>{t('Invite only')}</button>
                  </ChoiceGroup>
                </fieldset>
                {directory}
                <fieldset>
                  <legend>{t('Who can watch')}</legend>
                  <ChoiceGroup value={audience} className="mpPair mpWatchChoices">
                    {(['public', 'link', 'off'] as const).map(choice =>
                      <button key={choice} data-watch={choice} aria-pressed={audience === choice}
                        onClick={() => changeAudience(choice)}>
                        {t(choice === 'public' ? 'Anyone' : choice === 'link' ? 'By link' : 'No one')}
                      </button>)}
                  </ChoiceGroup>
                </fieldset>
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
            </MenuBody>
            <button className={'primary ' + side} onClick={e => dismissMenu(e.currentTarget, () => show(undefined))}>
              {t('Done')} <Glyph name="check" />
            </button>
          </div>
        </Modal>, document.body)}
    </>
  )
}
