import { opaque } from '../../engine/messageFormat.ts'
import type { Translate } from '../i18n/messages.ts'
import { useEffect, useId, useRef, type ReactNode } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import type { RoomInfo } from '../../protocol.ts'
import { Glyph } from '../icons.tsx'
import './roomSettings.css'

type Policy = Partial<Pick<RoomInfo, 'private' | 'viewing' | 'fullInfo' | 'publicFullInfo' | 'allowSpectatorChat' | 'livePointers'>>

export function DecklistBadge({ open }: { open: boolean }) {
  const { t } = useLanguage()
  return <span className="mpDecklistBadge" data-open={open}>
    <Glyph name="deck" />{t(open ? 'Open decklists' : 'Closed decklists')}
  </span>
}

export function DecklistNote({ open }: { open: boolean }) {
  const { t } = useLanguage()
  return <span className="mpDecklistNote">{t(open
    ? 'Both players can see each other’s starting list before mulligans.'
    : 'Each player can see only their own starting list.')}</span>
}

export function PointerIcon() {
  return <svg viewBox="0 0 24 24" aria-hidden="true" className="mpPointerIcon">
    <rect x="3" y="2" width="15" height="20" rx="2" fill="none" stroke="currentColor" strokeWidth="1.5" />
    <circle cx="18" cy="10" r="4.5" fill="currentColor" stroke="#112737" strokeWidth="1.5" />
  </svg>
}

export function pointerNotice(spectators: boolean, t: Translate) {
  return t(spectators
    ? 'A dot and outline show your opponent and spectators where you point on the public board.'
    : 'A dot and outline show your opponent where you point on the public board.')
}

export function RoomSettings({ room }: { room: Policy }) {
  const { t } = useLanguage()
  const { viewing, fullInfo, publicFullInfo } = room
  const shared = !!viewing && viewing !== 'off' && room.allowSpectatorChat
  return <dl className="roomSettings" aria-label={t('Room settings')}>
    <div>
      <dt><Glyph name={room.private ? 'lock' : 'lobby'} />{t('Seats')}</dt>
      <dd>{t(room.private ? 'Invite only' : 'Public')}</dd>
    </div>
    <div>
      <dt><Glyph name="watch" />{t('Spectators')}</dt>
      <dd>{t(viewing === 'public' ? 'Anyone' : viewing === 'invite' ? 'By link' : 'Off')}</dd>
    </div>
    <div data-full={fullInfo || undefined}>
      <dt><Glyph name="lock" />{t('Full info')}</dt>
      <dd>{t(publicFullInfo ? 'Lobby + link' : fullInfo ? 'By link only' : 'Off')}</dd>
    </div>
    <div>
      <dt><Glyph name="chat" />{t('In-game chat')}</dt>
      <dd>{t(shared ? 'Shared' : 'Players only')}</dd>
    </div>
    <div>
      <dt><PointerIcon />{t('Live pointers')}</dt>
      <dd>{t(room.livePointers ? 'On' : 'Off')}</dd>
    </div>
  </dl>
}

export function fullInfoWarning(lobby: boolean, t: Translate) {
  return t('{audience} can see both hands, facedown cards and draw order. Both players must agree and either can revoke access.', { audience: t(lobby ? 'Anyone in the lobby' : 'Anyone with the full-info link') })
}

// The row remains a single join/watch target. A separate button lets touch
// and keyboard users check the same settings without entering the room.
export function RoomListing({ room, children }: { room: RoomInfo; children: ReactNode }) {
  const { t } = useLanguage()
  const id = useId()
  const tip = useRef<HTMLDivElement>(null)
  const timer = useRef<number>(undefined)
  const tracking = useRef<AbortController>(undefined)
  function hide() {
    clearTimeout(timer.current)
    tip.current?.hidePopover()
  }
  function show() {
    clearTimeout(timer.current)
    const el = tip.current
    if (!el || el.matches(':popover-open')) return
    const anchor = el.parentElement!
    const row = anchor.getBoundingClientRect()
    el.style.maxWidth = row.width + 'px'
    el.showPopover()
    const { width, height } = el.getBoundingClientRect()
    // On a horizontal hinge the list scrolls in the lower pane.
    const pane = el.closest('.mpContent')!
    const css = getComputedStyle(el)
    const inset = (edge: string) => parseFloat(css.getPropertyValue('--safe-' + edge)) || 0
    const top = (getComputedStyle(pane).overflowY === 'auto' ? pane.getBoundingClientRect().top : inset('top')) + 8
    const bottom = innerHeight - inset('bottom') - 8
    const above = row.top - top, below = bottom - row.bottom
    const button = el.previousElementSibling!.getBoundingClientRect()
    const beside = Math.max(above, below) < height && button.left - row.left >= width
    const y = beside ? button.top : below < height && above > below ? row.top - height : row.bottom
    el.style.left = ((beside ? button.left : row.right) - width) + 'px'
    el.style.top = Math.max(top, Math.min(bottom - height, y)) + 'px'
    const { signal } = tracking.current = new AbortController()
    window.addEventListener('resize', hide, { signal })
    window.addEventListener('scroll', () => {
      const { top, left } = anchor.getBoundingClientRect()
      if (top !== row.top || left !== row.left) hide()
    }, { capture: true, signal })
  }
  useEffect(() => () => {
    clearTimeout(timer.current)
    tracking.current?.abort()
  }, [])
  return <div className="mpListing"
    onPointerEnter={e => {
      if (e.pointerType === 'mouse' && !e.buttons) timer.current = window.setTimeout(show, 320)
    }}
    onPointerLeave={e => { if (e.pointerType === 'mouse') hide() }}
    onFocus={e => { if (e.target.matches(':focus-visible')) show() }}
    onBlur={hide}>
    {children}
    <button className="bare mpInfo" popoverTarget={id} aria-label={t('Room settings for {name}', { name: opaque(room.title) })}
      aria-describedby={id} onPointerDown={() => clearTimeout(timer.current)}
      onClick={e => {
        e.preventDefault()
        if (tip.current?.matches(':popover-open')) hide()
        else show()
      }}>
      <Glyph name="info" />
    </button>
    <div className="mpRoomTip" ref={tip} id={id} role="tooltip" popover="auto"
      onBeforeToggle={e => { if (e.newState === 'closed') tracking.current?.abort() }}>
      <strong><Glyph name="settings" />{t('Room settings')}</strong>
      <RoomSettings room={room} />
      <div className="mpDecklistSetting"><DecklistBadge open={!!room.openDecklists} /></div>
    </div>
  </div>
}
