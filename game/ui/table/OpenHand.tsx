import type { CSSProperties } from 'react'
import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { rival } from '../../protocol.ts'
import type { Face } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { joinMessages, msg } from '../../engine/messages.ts'
import { useFaceArt } from './presentation.ts'
import { opponentAngle } from './drawFeedback.ts'
import type { BoardControls } from './useTableControls.ts'

const isAgenda = (f: Face) => f.id && cards[f.id].type === 'agenda'

export function AgendaValue({ face }: { face: Face }) {
  return isAgenda(face) && <span className="openHandValue"><Glyph name="points" />{cards[face.id!].points}</span>
}

export function OpenHand({ controls, compact, slots }: { controls: BoardControls; compact?: boolean; slots?: number }) {
  const { title, t, translate } = useLanguage()
  const faceArt = useFaceArt()
  const { v, inspect } = controls
  const opponent = rival(v.side)
  const faces = v[opponent].hand
  const hand = msg(opponent === 'corp' ? 'Corp hand' : 'Runner hand')
  const name = translate(hand)
  const agendas = faces.filter(isAgenda).length
  const summary = opponent === 'corp'
    ? msg(agendas === 1 ? '{0} agenda' : '{0} agendas', agendas)
    : msg(faces.length === 1 ? '{0} card' : '{0} cards', faces.length)
  const message = joinMessages([hand, summary])
  const heading = translate(message)
  const peek = (detail?: Face) => inspect({ title: message, faces, detail, side: opponent })
  const button = (
    <button className={compact ? 'peekHand bare' : 'bare'} aria-haspopup="dialog" onClick={() => peek()}
      aria-label={t('View') + ' ' + heading}>
      {compact ? name : heading}<Glyph name="launch" />
    </button>
  )
  if (compact) return button
  const capacity = slots ?? 6
  const shown = faces.length <= capacity ? faces : faces.slice(0, capacity - 1)
  function pose(index: number) {
    if (!slots) return
    const angle = opponentAngle(index, Math.min(faces.length, slots))
    return { '--angle': angle + 'deg', '--rise': (faces.length === 1 ? 0 : 4 - angle ** 2 * .32) + '%' } as CSSProperties
  }
  const row = <>
    {shown.map((f, i) => (
      <button key={f.uid} className="bare" data-uid={slots ? undefined : f.uid}
        data-opponent-uid={slots ? f.uid : undefined} data-preview={faceArt(f)} style={pose(i)}
        aria-haspopup="dialog" aria-label={t('Inspect') + ' ' + title(f) + (isAgenda(f) ? ', ' + t('agenda') : '')}
        onClick={() => peek(f)}>
        <img src={faceArt(f)} alt="" />
        <AgendaValue face={f} />
      </button>
    ))}
    {faces.length > shown.length && <button className="bare" aria-label={t('View all {0} cards', { 0: faces.length })}
      aria-haspopup="dialog" style={pose(shown.length)} onClick={() => peek()}>+{faces.length - shown.length}</button>}
  </>
  if (slots) return <div role="group" aria-label={heading} className="opponentHand" data-side={opponent} data-hand="open">{row}</div>
  return <section className="openHand" aria-label={t('Open hand')}>
    {button}
    <div>{row}</div>
  </section>
}
