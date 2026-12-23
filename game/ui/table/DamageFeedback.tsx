import { receiptKey } from '../../engine/recordedLinks.ts'
import { cardLabel } from '../cards/names.ts'
import { eventRef } from '../../engine/eventWindow.ts'
import { damage } from '../../engine/logMessages.ts'
import type { References } from './boardReferences.ts'
import { LessonContent } from './LessonText.tsx'
import { cardName, msg, named } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useState, type CSSProperties } from 'react'
import type { BoardEvent, EventRef, View } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cards } from '../../catalog.ts'
import { damageCalculationMessage } from './damageCalculation.ts'
import { gripLosses, lossVisibility, type CardLoss } from './cardLoss.ts'
import './damage.css'

type HitEvent = Extract<BoardEvent, { kind: 'damage' }>
type Impact = {
  damageEvent: EventRef
  revision: number
  hits: HitEvent[]
  visible: boolean
  factor: number
  lifetime: number
  losses?: CardLoss[]
}

// Keep the cue independent of generic play flashes. Cleanup works even
// with CSS animations disabled. No animation ever gates a game command.
export function useDamageCue() {
  const [impact, set] = useState<Impact>()
  function show(view: View, revision: number, recent: HitEvent[], illustrate: boolean) {
    // Keep a fixed reading interval after the motion. Freeze the fade and
    // removal together, even if the player changes speed during a hit.
    const factor = duration(1)
    const lifetime = 2000 + duration(1200)
    const hits = impact?.visible ? [...impact.hits, ...recent] : recent
    const losses = illustrate && recent.some(h => h.lost.length) ? gripLosses(hits) : undefined
    const last = recent.at(-1)!
    set({ damageEvent: eventRef(view, last) ?? last.at, revision, visible: true, factor, lifetime, hits, losses })
    return losses
  }
  useEffect(() => {
    if (!impact?.visible) return
    const timer = setTimeout(() => set(current =>
      current === impact ? { ...impact, visible: false } : current), impact.lifetime)
    return () => clearTimeout(timer)
  }, [impact])
  return { impact, show, reset: () => set(undefined) }
}

// Keep the actual hit separate from damage that is still being modified.
export function IncomingDamage({ threat, grip, references, hideSource }: {
  threat: NonNullable<View['incomingDamage']>
  grip: number
  references?: References
  hideSource?: boolean
}) {
  const { t, translate, parts } = useLanguage()
  const { amount, type, prevented, source } = threat
  return <div className="incomingDamage" role="status" data-damage={type}>
    {source && !hideSource && <div><LessonContent references={references} namesOnly>{parts(cardName(cards[source]))}</LessonContent></div>}
    <b key={amount}>{translate(named(type === 'net' ? '{n} net damage incoming'
      : type === 'meat' ? '{n} meat damage incoming' : '{n} core damage incoming', { n: amount }))}</b>
    <div>{prevented > 0 && <span>{prevented} {t('prevented ·')} </span>}
      {grip} {t('in grip')}{amount > grip && <b> {t('· Flatline risk')}</b>}
    </div>
    <i key={'bar' + amount} aria-hidden="true" style={{
      '--pending': amount / (amount + prevented || 1),
    } as CSSProperties} />
  </div>
}

function Hit({ hits, losses, damageEvent }: Impact) {
  const language = useLanguage()
  const { t, card, translate } = language
  const last = hits.at(-1)!
  // Combine consecutive hits from the same named source. A lethal hit
  // stands alone so its amount agrees with the grip check at flatline.
  let start = hits.length - 1
  while (start && !last.lethal && last.source &&
    hits[start - 1].type === last.type && hits[start - 1].source === last.source &&
    hits[start - 1].sourceUid === last.sourceUid) start--
  const burst = hits.slice(start)
  const amount = burst.reduce((n, hit) => n + hit.amount, 0)
  const lost = losses ? [] : burst.flatMap(h => h.lost.map(loss => cardLabel(card(cards[loss.id]).title)))
  const penalty = last.type === 'core' && !last.lethal
  return <div className="hitCard" data-damage={last.type}>
    <div className="hitLabel" data-hit-event={receiptKey(damageEvent)}>
      <span>{last.source ? cardLabel(card(cards[last.source]).title) : t('Runner hit')}</span>
      <strong>{translate(damage(amount, last.type))}{burst.length > 1 && ' · ' + translate(msg('{0} hits', burst.length))}</strong>
    </div>
    {burst.length === 1 && last.formula && <div className="hitFormula">{translate(damageCalculationMessage(last)!)}</div>}
    {(penalty || lost.length > 0 || last.lethal) && <div className="hitFoot">
      {last.lethal && <b>{t('Flatline')}</b>}
      {penalty && <b>{t('Grip limit −')}{amount}{lost.length > 0 && ' · '}</b>}
      {lost.length > 0 && <>{t('Trashed')} {lost.join(', ')}</>}
    </div>}
    {start > 0 && <div className="hitEarlier">
      {t('Earlier ·')} {hits.slice(0, start).map(h =>
        translate(damage(h.amount, h.type)) + (h.source ? ' (' + cardLabel(card(cards[h.source]).title) + ')' : '')).join(', ')}
    </div>}
    {losses && <div className="hitLosses"><div className="hitFoot">
      {t('Trashed')} {losses.map(({ id }) => cardLabel(card(cards[id]).title)).join(', ')}
      <span className="changeAnnouncement"> · {t('From Grip to Heap')} · {translate(lossVisibility(false))}</span>
    </div></div>}
  </div>
}

// If a reaction opens a modal picker, show the receipt inside it until
// that decision ends so its buttons never move under the pointer.
export function DamageFeedback({ impact, picker = false }: { impact?: Impact; picker?: boolean }) {
  if (!impact || (!picker && !impact.visible)) return null
  return <div className={picker ? 'pickImpact' : 'hitRegion'} role="status" aria-atomic="true"
    style={{ '--play-duration': impact.factor, '--hit-time': impact.lifetime + 'ms' } as CSSProperties}>
    <Hit key={impact.revision} {...impact} />
  </div>
}
