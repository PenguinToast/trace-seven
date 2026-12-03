import { useCardArt } from '../cards/artwork.ts'
import { useEffect, useState, type CSSProperties, type ReactNode } from 'react'
import type { View, DamageHit } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { cards } from '../../catalog.ts'
import { faceArt } from './presentation.ts'
import { damageCalculation } from './damageCalculation.ts'
import './damage.css'

type Flight = { uid: string; art: string; style: CSSProperties }
type Impact = {
  revision: number
  hits: DamageHit[]
  flights: Flight[]
  visible: boolean
  factor: number
  lifetime: number
}

// A grip card keeps its handle when it enters the heap. Animate only
// confirmed losses whose previous positions were visible to this seat.
function lostCards(previous: View, view: View, hits: DamageHit[], boxes: Map<string, DOMRect>): Flight[] {
  if (view.side !== 'runner' || !boxes.size || document.documentElement.classList.contains('still')) return []
  const lost = hits.flatMap(hit => hit.lost)
  const arena = document.querySelector('.arena')?.getBoundingClientRect()
  if (!lost.length || !arena) return []
  const heap = document.querySelector('[data-discard="runner"]')?.getBoundingClientRect()
  const flights: Flight[] = []
  for (const loss of lost) {
    const f = previous.runner.hand.find(card => card.uid === loss.uid)
    if (!f) continue
    const pos = boxes.get(f.uid)
    const art = faceArt(f)
    if (!pos || !art) continue
    const x = pos.x + pos.width / 2, y = pos.y + pos.height / 2
    if (x < arena.left || x > arena.right || y < arena.top || y > arena.bottom) continue
    // On compact boards the heap may be folded away. Collapse in place.
    flights.push({ uid: f.uid, art, style: {
      left: x, top: y, width: pos.width,
      '--play-duration': duration(1),
      animationDelay: duration(flights.length * 55) + 'ms',
      '--heapX': (heap?.width ? heap.x + heap.width / 2 - x : 0) + 'px',
      '--heapY': (heap?.width ? heap.y + heap.height / 2 - y : -40) + 'px',
    } as CSSProperties })
    if (flights.length >= 5) break
  }
  return flights
}

// Keep the cue independent of generic play flashes. Cleanup works even
// with CSS animations disabled. No animation ever gates a game command.
export function useDamageCue() {
  const [impact, set] = useState<Impact>()
  function show(revision: number, hits: DamageHit[], previous: View, view: View, boxes: Map<string, DOMRect>) {
    const flights = lostCards(previous, view, hits, boxes)
    // Keep a fixed reading interval after the motion. Freeze the fade and
    // removal together, even if the player changes speed during a hit.
    const factor = duration(1)
    const lifetime = 2000 + duration(1200)
    set(prev => ({
      revision, visible: true, factor, lifetime,
      flights: prev?.visible ? [...prev.flights, ...flights].slice(-5) : flights,
      hits: prev?.visible ? [...prev.hits, ...hits] : hits,
    }))
  }
  useEffect(() => {
    if (!impact?.visible) return
    const timer = setTimeout(() => set(current =>
      current === impact ? { ...impact, visible: false, flights: [] } : current), impact.lifetime)
    return () => clearTimeout(timer)
  }, [impact])
  return { impact, show, reset: () => set(undefined) }
}

// Keep the actual hit separate from damage that is still being modified.
export function IncomingDamage({ threat, grip, source }: {
  threat: NonNullable<View['incomingDamage']>
  grip: number
  source?: ReactNode
}) {
  const { amount, type, prevented } = threat
  return <div className="incomingDamage" role="status" data-damage={type}>
    {source && <div>{source}</div>}
    <b key={amount}>{amount} {type} damage incoming</b>
    <div>{prevented > 0 && <span>{prevented} prevented · </span>}
      {grip} in grip{amount > grip && <b> · Flatline risk</b>}
    </div>
    <i key={'bar' + amount} aria-hidden="true" style={{
      '--pending': amount / (amount + prevented || 1),
    } as CSSProperties} />
  </div>
}

function Trace({ lethal }: { lethal: boolean }) {
  return <svg viewBox="0 0 74 39" aria-hidden="true">
    <path pathLength="1" fill="none" stroke="currentColor" strokeWidth="2"
      d={'M0 19 H12 L16 13 L19 28 L24 2 L31 36 L38 12 L44 19 ' +
        (lethal ? 'H74' : 'H52 L56 25 L61 11 L65 19 H74')} />
  </svg>
}

function Hit({ hits }: { hits: DamageHit[] }) {
  const last = hits.at(-1)!
  // Combine consecutive hits from the same named source. A lethal hit
  // stands alone so its amount agrees with the grip check at flatline.
  let start = hits.length - 1
  while (start && !last.lethal && last.source &&
    hits[start - 1].type === last.type && hits[start - 1].source === last.source) start--
  const burst = hits.slice(start)
  const amount = burst.reduce((n, hit) => n + hit.amount, 0)
  const lost = burst.flatMap(h => h.lost.map(loss => cards[loss.id].title))
  const penalty = last.type === 'core' && !last.lethal
  return <div className="hitCard" data-damage={last.type}>
    <div className="hitAmount">
      <Trace lethal={last.lethal} />
      <strong>{amount}</strong>
    </div>
    <div className="hitLabel">
      <strong>{last.type} damage{burst.length > 1 && ' · ' + burst.length + ' hits'}</strong>
      <span>{last.source ? cards[last.source].title : 'Runner hit'}</span>
    </div>
    {burst.length === 1 && last.formula && <div className="hitFormula">{damageCalculation(last)}</div>}
    {(penalty || lost.length > 0 || last.lethal) && <div className="hitFoot">
      {last.lethal && <b>Flatline</b>}
      {penalty && <b>Grip limit −{amount}{lost.length > 0 && ' · '}</b>}
      {lost.length > 0 && <>Trashed {lost.join(', ')}</>}
    </div>}
    {start > 0 && <div className="hitEarlier">
      Earlier · {hits.slice(0, start).map(h =>
        h.amount + ' ' + h.type + (h.source ? ' (' + cards[h.source].title + ')' : '')).join(', ')}
    </div>}
  </div>
}

// If a reaction opens a modal picker, show the receipt inside it until
// that decision ends so its buttons never move under the pointer.
export function DamageFeedback({ impact, picker = false }: { impact?: Impact; picker?: boolean }) {
  const cardArt = useCardArt()
  if (!impact || (!picker && !impact.visible)) return null
  return <>
    <div className={picker ? 'pickImpact' : 'hitRegion'} role="status" aria-atomic="true"
      style={{ '--play-duration': impact.factor, '--hit-time': impact.lifetime + 'ms' } as CSSProperties}>
      <Hit key={impact.revision} hits={impact.hits} />
    </div>
    {!picker && impact.flights.map(f => (
      <img key={f.uid} alt="" aria-hidden="true"
        className="damageLoss" style={f.style} src={cardArt(f.art)} />
    ))}
  </>
}
