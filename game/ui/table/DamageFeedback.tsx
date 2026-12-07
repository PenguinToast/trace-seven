import type { Translate } from '../i18n/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useEffect, useState, type CSSProperties, type ReactNode } from 'react'
import type { View, DamageHit } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cards } from '../../catalog.ts'
import { damageCalculation } from './damageCalculation.ts'
import { feedbackLabel } from './feedbackText.ts'
import './damage.css'

type Impact = {
  revision: number
  hits: DamageHit[]
  visible: boolean
  factor: number
  lifetime: number
}

// Keep the cue independent of generic play flashes. Cleanup works even
// with CSS animations disabled. No animation ever gates a game command.
export function useDamageCue() {
  const [impact, set] = useState<Impact>()
  function show(revision: number, hits: DamageHit[]) {
    // Keep a fixed reading interval after the motion. Freeze the fade and
    // removal together, even if the player changes speed during a hit.
    const factor = duration(1)
    const lifetime = 2000 + duration(1200)
    set(prev => ({
      revision, visible: true, factor, lifetime,
      hits: prev?.visible ? [...prev.hits, ...hits] : hits,
    }))
  }
  useEffect(() => {
    if (!impact?.visible) return
    const timer = setTimeout(() => set(current =>
      current === impact ? { ...impact, visible: false } : current), impact.lifetime)
    return () => clearTimeout(timer)
  }, [impact])
  return { impact, show, reset: () => set(undefined) }
}

function damage(t: Translate, amount: number, type: string) {
  return t('{n} ' + type + ' damage', { n: amount })
}

// Keep the actual hit separate from damage that is still being modified.
export function IncomingDamage({ threat, grip, source }: {
  threat: NonNullable<View['incomingDamage']>
  grip: number
  source?: ReactNode
}) {
  const { t } = useLanguage()
  const { amount, type, prevented } = threat
  return <div className="incomingDamage" role="status" data-damage={type}>
    {source && <div>{source}</div>}
    <b key={amount}>{t('{n} ' + type + ' damage incoming', { n: amount })}</b>
    <div>{prevented > 0 && <span>{prevented} {t('prevented ·')} </span>}
      {grip} {t('in grip')}{amount > grip && <b> {t('· Flatline risk')}</b>}
    </div>
    <i key={'bar' + amount} aria-hidden="true" style={{
      '--pending': amount / (amount + prevented || 1),
    } as CSSProperties} />
  </div>
}

function Hit({ hits }: { hits: DamageHit[] }) {
  const language = useLanguage()
  const { t, card } = language
  const last = hits.at(-1)!
  // Combine consecutive hits from the same named source. A lethal hit
  // stands alone so its amount agrees with the grip check at flatline.
  let start = hits.length - 1
  while (start && !last.lethal && last.source &&
    hits[start - 1].type === last.type && hits[start - 1].source === last.source &&
    hits[start - 1].sourceUid === last.sourceUid) start--
  const burst = hits.slice(start)
  const amount = burst.reduce((n, hit) => n + hit.amount, 0)
  const lost = burst.flatMap(h => h.lost.map(loss => card(cards[loss.id]).title))
  const penalty = last.type === 'core' && !last.lethal
  return <div className="hitCard" data-damage={last.type}>
    <div className="hitLabel" data-hit-source={last.source}>
      <span>{last.source ? card(cards[last.source]).title : t('Runner hit')}</span>
      <strong>{damage(t, amount, last.type)}{burst.length > 1 && ' · ' + t(burst.length + ' hits')}</strong>
    </div>
    {burst.length === 1 && last.formula && <div className="hitFormula">{feedbackLabel(damageCalculation(last)!, language)}</div>}
    {(penalty || lost.length > 0 || last.lethal) && <div className="hitFoot">
      {last.lethal && <b>{t('Flatline')}</b>}
      {penalty && <b>{t('Grip limit −')}{amount}{lost.length > 0 && ' · '}</b>}
      {lost.length > 0 && <>{t('Trashed')} {lost.join(', ')}</>}
    </div>}
    {start > 0 && <div className="hitEarlier">
      {t('Earlier ·')} {hits.slice(0, start).map(h =>
        damage(t, h.amount, h.type) + (h.source ? ' (' + card(cards[h.source]).title + ')' : '')).join(', ')}
    </div>}
  </div>
}

// If a reaction opens a modal picker, show the receipt inside it until
// that decision ends so its buttons never move under the pointer.
export function DamageFeedback({ impact, picker = false }: { impact?: Impact; picker?: boolean }) {
  if (!impact || (!picker && !impact.visible)) return null
  return <div className={picker ? 'pickImpact' : 'hitRegion'} role="status" aria-atomic="true"
    style={{ '--play-duration': impact.factor, '--hit-time': impact.lifetime + 'ms' } as CSSProperties}>
    <Hit key={impact.revision} hits={impact.hits} />
  </div>
}
