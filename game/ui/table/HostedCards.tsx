import { msg } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import type { Face } from '../../types.ts'
import { StatGlyph } from '../cards/CardTokens.tsx'
import { AbilityNotches, abilityLimitNote } from '../cards/AbilityLimits.tsx'
import { Sleeve } from '../cards/Sleeve.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls } from './useTableControls.ts'
import './hosted.css'

export function hostedRows(parent: Face) {
  const rows: { face: Face; parent: Face }[] = []
  function visit(host: Face) {
    for (const face of host.hosted ?? []) {
      rows.push({ face, parent: host })
      if (face.hosted) visit(face)
    }
  }
  visit(parent)
  return rows
}

export function hostedStatus(face: Face, t: (key: string) => string = String) {
  const state = face.hostedState === 'installed' ? 'Installed' : face.hostedState === 'held' ? 'Uninstalled' : ''
  return [state && t(state), face.facedown && t('Facedown')].filter(Boolean).join(' · ')
}

export function HostButton({ face, controls, inline }: { face: Face; controls: BoardControls; inline?: boolean }) {
  const language = useLanguage()
  const { t: tr, title, translate } = language
  const faceArt = useFaceArt()
  const rows = hostedRows(face)
  if (!rows.length) return null
  const rig = controls.v.rig.includes(face)
  const ready = rows.find(row => controls.menu.plays.has(row.face.uid))
  const install = controls.menu.plays.get(face.uid)?.some(a => a.abilityMode === 'install')
  // Prefer a usable attachment on ice. Never put a nested card in
  // the place of its direct parent on the board.
  const direct = face.hosted!
  const front = !rig && ready?.parent === face ? ready.face : direct.at(-1)!
  const art = faceArt(front)
  const limitNote = abilityLimitNote(front, tr)
  const rear = direct.findLast(child => child.id !== front.id) ?? direct.findLast(child => child !== front)
  const rearArt = rear && faceArt(rear)
  const counters = cardStats(front, { hosted: true, language }).filter(s => s.count !== undefined)
  const stat = counters[0]
  const one = rows.length === 1
  const count = translate(msg(one ? '{0} hosted card' : '{0} hosted cards', rows.length))
  const view = translate(msg(one ? 'View {0} hosted card' : 'View {0} hosted cards', rows.length))
  // Matryoshka pays by flipping a hosted copy. Older recordings didn't
  // mark a spent copy as facedown to its owner, so keep the plain count.
  const faceup = face.id === 'matryoshka' && rows.every(r => r.face.hostedState === 'held')
    ? rows.filter(r => r.face.id && !r.face.facedown).length : undefined
  const note = faceup !== undefined ? translate(msg('{0} of {1} faceup · Refresh at Runner turn start', faceup, rows.length))
    : rows.length === 1 ? [title(front), hostedStatus(front, tr), ...counters.map(s => s.description)].filter(Boolean).join(' · ')
    : [front, ...rows.map(r => r.face).filter(child => child !== front)].slice(0, 3).map(child => {
      const counter = cardStats(child, { hosted: true, language }).find(s => s.count !== undefined)
      return title(child) + (counter ? ' (' + counter.description + ')' : '')
    }).join(' · ') + (rows.length > 3 ? ' …' : '')
  return <button className={inline ? 'hostLink' : 'hostTab'} aria-haspopup="dialog"
    data-kind={inline ? undefined : rig ? 'tuck' : 'socket'}
    data-hosting={inline ? undefined : rows.map(row => row.face.uid).join(' ')}
    aria-label={translate(msg(one ? 'View {0} hosted card on {1}' : 'View {0} hosted cards on {1}', rows.length, title(face)))}
    aria-description={[note, limitNote].filter(Boolean).join(' · ')}
    data-limit-note={limitNote}
    data-ready={!!ready || install || undefined} data-preview={inline && rows.length > 1 ? '' : art ?? ''}
    data-action-note={note + ' · ' + view}
    onClick={e => {
      e.stopPropagation()
      if (controls.editor) return controls.editor.card(one ? front : face)
      controls.inspect({ title: '', host: face, faces: rows.map(row => row.face) })
    }}>
    {inline ? <><StatGlyph kind="hosted" /><span>{count}<small>{note}</small></span></> : <>
      {rearArt && <span className="hostArt hostRear" aria-hidden="true">
        <img src={rearArt} alt="" draggable={false} />
      </span>}
      <span className="hostArt" aria-hidden="true">
        {art ? <img src={art} alt="" draggable={false} data-facedown={front.facedown || undefined} />
          : <Sleeve side="runner" back={controls.cardBacks?.runner} />}
      </span>
      {limitNote && <AbilityNotches key={front.uid} face={front} />}
      {!rig && rows.length === 1 && <span className="hostName">{title(front)}</span>}
      {faceup !== undefined || rows.length > 1 ?
        <span className="hostBadge" data-stat="hosted"><StatGlyph kind="hosted" />
          {faceup === undefined ? rows.length : faceup + '/' + rows.length}
        </span> : stat ?
        <span className="hostBadge" data-stat={stat.kind}><StatGlyph kind={stat.kind} />{stat.count}</span>
        : front.hostedState === 'held' && <span className="hostBadge held">{tr('Held')}</span>}
    </>}
  </button>
}
