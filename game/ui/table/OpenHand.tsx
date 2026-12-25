import { cardLabel } from '../cards/names.ts'
import { memo, type CSSProperties, type RefObject } from 'react'
import { Sleeve } from '../cards/Sleeve.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { rival, type CardBack } from '../../protocol.ts'
import type { Face, Side } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { joinMessages, msg } from '../../engine/messages.ts'
import { useFaceArt } from './presentation.ts'
import { opponentAngle, sleeveTilt } from './drawFeedback.ts'
import { trackSleeve } from './opponentMotion.ts'
import type { BoardControls } from './useTableControls.ts'

const isAgenda = (f: Face) => f.id && cards[f.id].type === 'agenda'

export function AgendaValue({ face }: { face: Face }) {
  return isAgenda(face) && <span className="openHandValue"><Glyph name="points" />{cards[face.id!].points}</span>
}

export const FanBack = memo(function FanBack({ index, count, side, back }: {
  index: number; count: number; side: Side; back?: CardBack
}) {
  const { angle, rise } = sleeveTilt(index, count)
  return <span ref={trackSleeve} className="fanBack" style={{ '--hq-index': index, transform: `translateY(${rise}%) rotate(${angle}deg)` } as CSSProperties}>
    <Sleeve side={side} back={back} />
  </span>
})

type Props = {
  controls: BoardControls
  compact?: boolean
  slots?: number
  access?: Face[]
  indices?: Map<string, number>
  fan?: RefObject<HTMLDivElement | null>
  style?: CSSProperties
}

export function OpenHand({ controls, compact, slots, access, indices, fan, style }: Props) {
  const { title, t, translate } = useLanguage()
  const faceArt = useFaceArt()
  const { v, inspect } = controls
  const opponent = rival(v.side)
  const faces = access ?? v[opponent].hand
  const mixed = access?.some(f => !f.id)
  const hand = msg(opponent === 'corp' ? 'Corp hand' : 'Runner hand')
  const name = translate(hand)
  const agendas = faces.filter(isAgenda).length
  const summary = opponent === 'corp' && !mixed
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
  const count = Math.min(faces.length, capacity)
  function pose(index: number) {
    if (!slots) return
    const angle = opponentAngle(index, count)
    const rise = count === 1 ? 0 : access ? -(angle ** 2) * .08 : 4 - angle ** 2 * .32
    // Reserve the visible part of the slot for points, even when the
    // next sleeve turns faceup. The closing flip inherits the same pose.
    return {
      '--angle': angle + 'deg', '--rise': rise + '%', '--hq-index': access ? index : undefined,
      '--points-x': access && index < count - 1 ? 'calc(var(--step) / 2)' : undefined,
    } as CSSProperties
  }
  const row = <>
    {shown.map((f, i) => {
      if (access && !f.id) return <button key={i} className="bare hqSleeve" style={{ zIndex: i + 1 }} aria-label={t('View') + ' ' + heading}
        aria-haspopup="dialog" onClick={() => peek()}>
        <FanBack index={i} count={count} side={opponent} back={controls.cardBacks?.[opponent]} />
      </button>
      const art = <><img src={faceArt(f)} alt="" /><AgendaValue face={f} /></>
      return <button key={access ? i + '/' + f.id : f.uid} className="bare" data-uid={slots ? undefined : f.uid}
        data-hq-pull={indices?.get(f.uid)} data-opponent-uid={slots ? f.uid : undefined} data-preview={faceArt(f)} style={pose(i)}
        aria-haspopup="dialog" aria-label={t('Inspect') + ' ' + cardLabel(title(f)) + (isAgenda(f) ? ', ' + t('agenda') : '')}
        onClick={() => peek(f)}>
        {access ? <span className="hqFace">{art}</span> : art}
      </button>
    })}
    {faces.length > shown.length && <button className="bare" aria-label={t('View all {0} cards', { 0: faces.length })}
      aria-haspopup="dialog" style={pose(shown.length)} onClick={() => peek()}>+{faces.length - shown.length}</button>}
  </>
  if (slots) return <div role="group" aria-label={heading} className="opponentHand" data-side={opponent}
    data-hand={mixed ? 'mixed' : 'open'} data-private-hq={access && true} data-hq-access={access && true} ref={fan}
    style={access ? { ...style, '--intervals': Math.max(1, count - 1) } as CSSProperties : style}>{row}</div>
  return <section className="openHand" aria-label={t('Open hand')}>
    {button}
    <div>{row}</div>
  </section>
}
