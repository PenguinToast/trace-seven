import { duration } from '../animationSpeed.ts'
import { sides } from '../../protocol.ts'
import type { IdentityCue, Landing } from './identityFeedback.ts'
import { afterBoardScroll, clearOnInteraction, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { paymentTally, type cardPayouts, type ChangeRow, type tagChange } from './changeSummary.ts'
import { animateDeposit } from './deposit.ts'
import { showPaymentTally } from './paymentTally.ts'
import { animateTags } from './tagMotion.ts'
import './effectRelay.css'

function anchor(parent: Element, selector: string) {
  for (const el of parent.querySelectorAll(selector)) {
    const box = visibleBox(el)
    if (box) return { el, box }
  }
}

function landing(mat: Element, target: Landing) {
  const seat = mat.querySelector('.pilot.' + target.side)
  if (!seat) return
  switch (target.zone) {
    case 'credits': return anchor(seat, '.money > span')
    case 'runCredits': return anchor(seat, '.money > small')
    case 'hand': return anchor(seat, '.seatHand, [data-pile=hand]')
    case 'tags': return anchor(seat, '[data-stat=tags]')
    case 'card': return anchor(mat, '.arena .face[data-uid="' + CSS.escape(target.slot) + '"]')
    case 'server': return anchor(mat, '.arena [data-site="' + CSS.escape(target.slot) + '"] .sitename')
  }
}

function installedOrigin(mat: Element, uid: string) {
  const key = CSS.escape(uid)
  const from = anchor(mat, '.arena :is(.face[data-uid="' + key + '"], .hostTab[data-hosting~="' + key + '"])')
  // A different copy can cover the midpoint of an overlapped card.
  if (from && from.el.contains(document.elementFromPoint(midX(from.box), midY(from.box)))) return from
}

function relay(mat: Element, style: string) {
  const layer = document.createElement('div')
  layer.className = 'effectRelay ' + style
  layer.setAttribute('aria-hidden', 'true')
  const svg = document.createElementNS(svgNS, 'svg')
  layer.append(svg)
  mat.append(layer)
  const moves: Animation[] = []
  function caption(name: string, label: string, target: DOMRect, inline?: DOMRect, delay = 180) {
    const badge = document.createElement('span')
    badge.className = 'relayBadge'
    const source = document.createElement('span')
    source.textContent = name
    const effect = document.createElement('b')
    effect.textContent = label
    badge.append(source, effect)
    layer.append(badge)
    if (inline) {
      badge.classList.add('inReminder')
      badge.style.width = inline.width + 'px'
      badge.style.left = inline.left + 'px'
      badge.style.top = inline.top + 'px'
    } else {
      badge.style.left = Math.max(4, Math.min(innerWidth - badge.offsetWidth - 4, midX(target) - badge.offsetWidth / 2)) + 'px'
      badge.style.top = Math.max(4, Math.min(innerHeight - badge.offsetHeight - 4, target.top - badge.offsetHeight - 4)) + 'px'
    }
    const flash = badge.animate([
      { opacity: 0, translate: inline ? '0' : '0 4px' }, { opacity: 1, translate: '0', offset: .14 },
      { opacity: 1, offset: .73 }, { opacity: 0, translate: inline ? '0' : '0 -4px' },
    ], { duration: duration(520), delay: duration(delay), fill: 'backwards' })
    moves.push(flash)
    return flash
  }
  function finish(last: Animation, ...anchors: Element[]) {
    for (const a of moves) a.id = 'boardMotion'
    return clearOnInteraction(last, () => {
      for (const a of moves) a.cancel()
      layer.remove()
    }, ...anchors)
  }
  return { layer, svg, moves, caption, finish }
}

// Transient paint only. A second click, a scroll or a timeline jump can
// interrupt the entire effect without touching the pending game action.
export function showEffectRelays(cues: IdentityCue[], rows: ChangeRow[], tags: ReturnType<typeof tagChange>,
  { gains, deposits }: ReturnType<typeof cardPayouts>, prior: ReadonlyMap<string, DOMRect>) {
  if (document.documentElement.classList.contains('still')) return
  const tally = paymentTally(rows)
  if (!cues.length && !gains.length && !deposits.length && !tags && !tally) return
  const mat = document.querySelector('.table')
  if (!mat || mat.matches('[data-intro-board],[data-seek]')) return
  const players = mat.querySelector<HTMLElement>('.players')
  if (!players) return
  // Collapsing an encounter panel can enqueue a scroll even without a pan.
  // Wait until both endpoints settle before arming scroll cancellation.
  return afterBoardScroll(players, () => {
    if (document.querySelector('dialog[open]')) return
    const stops: (() => void)[] = []
    if (tally) {
      const stop = showPaymentTally(mat, players, tally)
      if (stop) stops.push(stop)
    }
    const readout = tags && anchor(players, '.pilot.runner [data-stat=tags]')
    if (tags && readout) {
      const { sourceUid, identity } = tags.source ?? {}
      const cue = identity && cues.find(c => c.id === identity)
      const from = sourceUid ? installedOrigin(mat, sourceUid)
        : cue ? anchor(players, '.pilot.' + cue.side + ' .avatar') : undefined
      const flight = relay(mat, 'tagFlight')
      const last = animateTags(flight, tags, readout, from)
      stops.push(flight.finish(last, readout.el, ...(from ? [from.el] : [])))
    }
    for (const cue of cues) {
      const seat = mat.querySelector('.pilot.' + cue.side)
      if (!seat || mat.querySelector('[data-identity-signature="' + CSS.escape(cue.id) + '"]')) continue
      const origin = anchor(seat, '.ident .avatar') ?? anchor(seat, '.ident h3')
      if (!origin) continue
      const { layer, svg, moves, caption, finish } = relay(mat, 'identityRelay ' + cue.side)
      const from = origin.box, x = midX(from), y = midY(from)
      const ring = document.createElement('i')
      // Outline the strip, but keep the travel path anchored to its artwork.
      const strip = anchor(seat, '.ident')?.box ?? from
      ring.className = 'relayRing'
      Object.assign(ring.style, { left: strip.left + 'px', top: strip.top + 'px', width: strip.width + 'px', height: strip.height + 'px' })
      layer.append(ring)
      let last = ring.animate([
        { opacity: 0 },
        { opacity: 1, offset: .18 },
        { opacity: 0 },
      ], { duration: duration(360) })
      moves.push(last)

      // One caption and at most two routes per identity. All individual
      // receipts, including aggregate payments, stay in Recent changes.
      const anchors = new Set<Element>()
      for (const target of cue.landings) {
        if (target.zone === 'tags' && readout) continue
        const dest = landing(mat, target)
        if (!dest || anchors.has(dest.el)) continue
        const first = !anchors.size
        anchors.add(dest.el)
        const tx = midX(dest.box), ty = midY(dest.box)
        const dx = tx - x, dy = ty - y
        const r = Math.max(Math.hypot(dx, dy), 1)
        const bend = Math.min(26, r * .23)
        const mx = (x + tx) / 2 + dy / r * bend
        const my = (y + ty) / 2 - dx / r * bend
        trace(svg, moves, `M${x} ${y} Q${mx} ${my} ${tx} ${ty}`, first ? 55 : 105, 285)
        if (first) {
          // On compact boards temporarily replace the reminder. The player
          // name, identity title, counters and the playmat all stay readable.
          const inline = anchor(seat, '.seatToggle') && anchor(seat, '.identityReminder')?.box
          last = caption(cue.name, target.label, dest.box, inline)
        }
        if (anchors.size === 2) break
      }
      stops.push(finish(last, origin.el, ...anchors))
    }

    for (const side of sides) {
      const income = gains.filter(p => p.side === side)
      const collected = deposits.filter(p => p.side === side)
      if (!income.length && !collected.length) continue
      const seat = mat.querySelector('.pilot.' + side)
      const pool = seat && anchor(seat, '.money > span')
      if (!seat || !pool) continue
      if (collected.length) {
        const flight = relay(mat, 'deposit')
        const { last, anchors } = animateDeposit(flight, pool, collected, prior)
        stops.push(flight.finish(last, pool.el, ...anchors))
      }
      if (!income.length) continue
      const { svg, moves, caption, finish } = relay(mat, 'cardPayout')
      const origins: Element[] = []
      // Follow the break signal with a short return to the pool.
      const from = income.length === 1 && installedOrigin(mat, income[0].uid)
      let source: DOMRect | undefined
      if (from) {
        const x = midX(from.box), y = midY(from.box)
        const tx = midX(pool.box), ty = midY(pool.box)
        trace(svg, moves, `M${x} ${y} Q${(x + tx) / 2} ${y} ${tx} ${ty}`, 140, 265)
        origins.push(from.el)
        source = new DOMRect(x, y, 0, 0)
      }
      // A burst of income gets one total. Offscreen cards use the reminder
      // strip so the score and credit counters remain visible throughout.
      const inline = !source && !mat.querySelector('.identityRelay.' + side + ' .inReminder')
        ? anchor(seat, '.identityReminder')?.box : undefined
      const name = income.length === 1 ? income[0].source :
        income.every(p => p.source === income[0].source) ? income.length + ' × ' + income[0].source : income.length + ' cards'
      const amount = income.reduce((sum, p) => sum + p.amount, 0)
      const badge = caption(name, '+' + amount + '₡', source ?? pool.box, inline, 112)
      stops.push(finish(badge, pool.el, ...origins))
    }
    return () => { for (const stop of stops) stop() }
  })
}
