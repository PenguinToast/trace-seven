import { createContext, useContext, useEffect, useRef } from 'react'
import { Glyph } from '../icons.tsx'
import { isHoverMove } from '../device.ts'
import { cardLabel, titleMessage } from '../cards/names.ts'
import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Face } from '../../types.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import { hostedOwner, hostedRows } from './hosted.ts'
import './hosted.css'

export const HostFanContext = createContext<{
  uid?: string
  show(uid: string, anchor: HTMLButtonElement, pin: boolean): void
} | undefined>(undefined)

export function hostedStatus(face: Face, t: (key: string) => string = String) {
  if (face.hostedCondition) {
    const label = t('condition')
    return label.charAt(0).toUpperCase() + label.slice(1)
  }
  const state = face.hostedState === 'installed' ? 'Installed' : face.hostedState === 'held' ? 'Uninstalled' : ''
  return [state && t(state), face.facedown && t('Facedown')].filter(Boolean).join(' · ')
}

export function HostButton({ face, controls, inline, scored }: { face: Face; controls: BoardControls; inline?: boolean; scored?: boolean }) {
  const language = useLanguage()
  const { t: tr, title, translate } = language
  const faceArt = useFaceArt()
  const fan = useContext(HostFanContext)
  const pending = useRef<number>(undefined)
  const cancelHover = () => window.clearTimeout(pending.current)
  useEffect(() => cancelHover, [face.uid, controls.timeline, controls.drag])
  const rows = hostedRows(face)
  if (!rows.length) return null
  const socket = !inline && !scored && !controls.v.rig.includes(face) && !controls.v.servers.some(s => s.root.includes(face))
  const ready = rows.find(row => controls.menu.plays.has(row.face.uid))
  const install = controls.menu.plays.get(face.uid)?.some(a => a.abilityMode === 'install')
  // Prefer a usable attachment on ice. Never put a nested card in
  // the place of its direct parent on the board.
  const direct = face.hosted!
  const modifier = scored ? direct.reduce((sum, f) => sum + (f.pointsModifier ?? 0), 0) : 0
  const encountered = controls.v.run?.ice
  const front = (encountered && direct.find(child => child.uid === encountered)) ||
    (socket && ready?.parent === face ? ready.face : direct.at(-1)!)
  const art = faceArt(front)
  const limitNote = abilityLimitNote(front, tr)
  const rear = direct.findLast(child => child.id !== front.id) ?? direct.findLast(child => child !== front)
  function print(child: Face, src: string | undefined, className: string) {
    const owner = hostedOwner(child, face)
    return <span key={'art/' + child.uid} className={className} data-hosted-uid={child.uid}
      data-facedown={src && child.facedown || undefined} aria-hidden="true">
      {src ? <img src={src} alt="" draggable={false} />
        : <Sleeve side={owner} back={controls.cardBacks?.[owner]} />}
    </span>
  }
  const counters = cardStats(front, { hosted: true, language }).filter(s => s.count !== undefined)
  const stat = counters[0]
  const one = rows.length === 1
  const count = translate(msg(one ? '{0} hosted card' : '{0} hosted cards', rows.length))
  // Matryoshka pays by flipping a hosted copy. Older recordings didn't
  // mark a spent copy as facedown to its owner, so keep the plain count.
  const faceup = face.id === 'matryoshka' && rows.every(r => r.face.hostedState === 'held')
    ? rows.filter(r => r.face.id && !r.face.facedown).length : undefined
  const note = faceup !== undefined ? translate(msg('{0} of {1} faceup · Refresh at Runner turn start', faceup, rows.length))
    : rows.length === 1 ? [cardLabel(title(front)), hostedStatus(front, tr), ...counters.map(s => s.description)].filter(Boolean).join(' · ')
    : [front, ...rows.map(r => r.face).filter(child => child !== front)].slice(0, 3).map(child => {
      const counter = cardStats(child, { hosted: true, language }).find(s => s.count !== undefined)
      return cardLabel(title(child)) + (counter ? ' (' + counter.description + ')' : '')
    }).join(' · ') + (rows.length > 3 ? ' …' : '')
  return <button className={inline ? 'hostLink' : 'hostTab'} aria-haspopup="dialog"
    data-host={face.uid} aria-expanded={fan?.uid === face.uid}
    data-kind={inline ? undefined : scored ? 'score' : socket ? 'socket' : 'tuck'}
    data-hosting={inline ? undefined : rows.map(row => row.face.uid).join(' ')}
    aria-label={translate(msg(one ? 'View {0} hosted card on {1}' : 'View {0} hosted cards on {1}', rows.length, titleMessage(face)))}
    aria-description={[note, limitNote].filter(Boolean).join(' · ')}
    data-limit-note={limitNote}
    data-ready={!!ready || install || undefined}
    onPointerEnter={e => {
      if (!isHoverMove(e) || e.buttons || controls.drag || controls.editor || fan?.uid === face.uid) return
      const anchor = e.currentTarget
      pending.current = window.setTimeout(() => {
        if (anchor.isConnected) fan?.show(face.uid, anchor, false)
      }, 180)
    }}
    onPointerLeave={cancelHover}
    onContextMenu={e => { e.preventDefault(); e.currentTarget.click() }}
    onKeyDown={e => {
      if (e.key === 'ContextMenu' || (e.shiftKey && e.key === 'F10')) { e.preventDefault(); e.currentTarget.click() }
    }}
    onClick={e => {
      e.stopPropagation()
      cancelHover()
      if (controls.editor) return controls.editor.card(one ? front : face)
      fan?.show(face.uid, e.currentTarget, true)
    }}>
    {inline ? <>
      <span className="hostThumbs" aria-hidden="true">
        {direct.slice(-3).map(child => print(child, faceArt(child), 'hostArt'))}
      </span>
      <span>{count}{faceup !== undefined && ' · ' + faceup + '/' + rows.length}</span>
      <Glyph name="chevron" />
    </> : <>
      {rear && print(rear, faceArt(rear), 'hostArt hostRear')}
      {print(front, art, 'hostArt')}
      {limitNote && <AbilityNotches key={front.uid} face={front} />}
      {socket && rows.length === 1 && <span className="hostName">{cardLabel(title(front))}</span>}
      {modifier ? <span className="hostBadge" data-stat="points">
        {modifier < 0 ? '−' : '+'}{Math.abs(modifier)}<StatGlyph kind="points" />
      </span> : scored || faceup !== undefined || rows.length > 1 || front.hostedCondition && !stat ?
        <span className="hostBadge" data-stat="hosted"><StatGlyph kind="hosted" />
          {faceup === undefined ? rows.length : faceup + '/' + rows.length}
        </span> : stat ?
        <span className="hostBadge" data-stat={stat.kind} data-empty={stat.count === 0 || undefined} data-stealth={stat.stealthCredit}>
          <StatGlyph kind={stat.kind} />{stat.count}
        </span>
        : front.hostedState === 'held' && <span className="hostBadge held">{tr('Held')}</span>}
    </>}
  </button>
}
