import { motionText } from './motionText.ts'
import { duration } from '../animationSpeed.ts'
import { sides } from '../../protocol.ts'
import type { IdentityCue, Landing } from './identityFeedback.ts'
import { installedSelector, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import { afterBoardScroll, trackFlight } from './motionLifecycle.ts'
import { paymentTally, type cardPayouts, type ChangeRow, type RunCreditCue, type statusChange } from './changeSummary.ts'
import { pileAnchor } from './pileAnchor.ts'
import { animateDeposit, depositLayout } from './deposit.ts'
import { animateRunPass, trailToPass } from './runCreditMotion.ts'
import { showPaymentTally } from './paymentTally.ts'
import { animateStatus } from './statusMotion.ts'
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
    case 'runCredits': return anchor(seat, '.runPass')
    case 'hand':
    case 'deck':
    case 'discard': return pileAnchor(mat, target.side, target.zone)
    case 'badPub':
    case 'tags': return anchor(seat, '[data-stat=' + target.zone + ']')
    case 'card': return anchor(mat, '.arena ' + installedSelector(target.slot))
  }
}

function installedOrigin(mat: Element, uid: string) {
  const from = anchor(mat, '.arena ' + installedSelector(uid))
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
    source.textContent = motionText(name)
    const effect = document.createElement('b')
    effect.textContent = motionText(label)
    badge.append(source, effect)
    layer.append(badge)
    if (inline) {
      badge.classList.add('inReminder')
      badge.style.width = inline.width + 'px'
      badge.style.left = inline.left + 'px'
      badge.style.top = inline.top + 'px'
    } else {
      const width = badge.offsetWidth, height = badge.offsetHeight
      badge.style.left = Math.max(4, Math.min(innerWidth - width - 4, midX(target) - width / 2)) + 'px'
      badge.style.top = Math.max(4, Math.min(innerHeight - height - 4, target.top - height - 4)) + 'px'
    }
    const flash = badge.animate([
      { opacity: 0, translate: inline ? '0' : '0 4px' }, { opacity: 1, translate: '0', offset: .14 },
      { opacity: 1, offset: .73 }, { opacity: 0, translate: inline ? '0' : '0 -4px' },
    ], { duration: duration(520), delay: duration(delay), fill: 'backwards' })
    moves.push(flash)
    return flash
  }
  function finish(last: Animation, ...anchors: Element[]) {
    return trackFlight(moves, () => layer.remove(), anchors, last)
  }
  return { layer, svg, moves, caption, finish }
}

// Transient paint only. A second click, a scroll or a timeline jump can
// interrupt the entire effect without touching the pending game action.
type Effects = {
  cues: IdentityCue[]
  rows: ChangeRow[]
  tags: ReturnType<typeof statusChange>
  badPub: ReturnType<typeof statusChange>
  pass?: RunCreditCue
}

export function showEffectRelays({ cues, rows, tags, badPub, pass }: Effects,
  { gains, deposits }: ReturnType<typeof cardPayouts>, prior: ReadonlyMap<string, DOMRect>) {
  if (document.documentElement.classList.contains('still')) return
  const tally = paymentTally(rows)
  const other = cues.length || gains.length || deposits.length || tags || badPub || tally
  if (!other && !pass) return
  const mat = document.querySelector('.table')
  if (!mat || mat.matches('[data-intro-board],[data-seek]')) return
  const players = mat.querySelector<HTMLElement>('.players')
  if (!players) return
  // The ticket lives entirely in the player panel. Start its flip before
  // paint, even when the board underneath is still panning to the server.
  let stopTrail: (() => void) | undefined
  if (pass?.kind === 'open' && pass.badPub && !document.querySelector('dialog[open]')) {
    const from = anchor(players, '.pilot.corp [data-stat=badPub]')
    const to = anchor(players, '.runPass')
    if (from && to) {
      const flight = relay(mat, 'runCreditTrail')
      const last = trailToPass(flight, from, to, pass.badPub)
      stopTrail = flight.finish(last, from.el, to.el)
    }
  }
  const slot = pass && players.querySelector<HTMLElement>('.runSlot')
  const stopPass = slot && pass ? animateRunPass(slot, pass) : undefined
  const stopTicket = () => { stopTrail?.(); stopPass?.() }
  if (!other) return stopTicket
  // Collapsing an encounter panel can enqueue a scroll even without a pan.
  // Wait until both endpoints settle before arming scroll cancellation.
  const stopRoutes = afterBoardScroll(players, () => {
    if (document.querySelector('dialog[open]')) return
    const stops: (() => void)[] = []
    if (tally) {
      const stop = showPaymentTally(mat, players, tally)
      if (stop) stops.push(stop)
    }
    const statuses = { tags, badPub }
    for (const kind of ['tags', 'badPub'] as const) {
      const change = statuses[kind]
      const readout = change && anchor(players, '[data-stat=' + kind + ']')
      if (!change || !readout) continue
      const { sourceUid, identity } = change.source ?? {}
      const cue = identity && cues.find(c => c.id === identity)
      const from = sourceUid ? installedOrigin(mat, sourceUid)
        : cue ? anchor(players, '.pilot.' + cue.side + ' .avatar') : undefined
      const flight = relay(mat, 'statusFlight')
      const last = animateStatus(flight, kind, change, readout, from)
      stops.push(flight.finish(last, readout.el, ...(from ? [from.el] : [])))
    }
    for (const cue of cues) {
      const seat = mat.querySelector('.pilot.' + cue.side)
      if (!seat || mat.querySelector('[data-identity-signature="' + CSS.escape(cue.id) + '"]')) continue
      const origin = anchor(seat, '.ident .avatar') ?? anchor(seat, '.ident h3')
      if (!origin) continue
      // Measure both routes before drawing either one. The caption shares
      // the first visible destination, even if two effects go to one pile.
      const destinations: { el: Element; box: DOMRect; label: string }[] = []
      for (const target of cue.landings) {
        if ((target.zone === 'tags' || target.zone === 'badPub') && statuses[target.zone]) continue
        const dest = landing(mat, target)
        if (!dest || destinations.some(d => d.el === dest.el)) continue
        destinations.push({ ...dest, label: target.label })
        if (destinations.length === 2) break
      }
      const inline = destinations.length && anchor(seat, '.seatToggle') ? anchor(seat, '.identityReminder')?.box : undefined
      const from = origin.box, x = midX(from), y = midY(from)
      // Outline the strip, but keep the travel path anchored to its artwork.
      const strip = anchor(seat, '.ident')?.box ?? from
      const { layer, svg, moves, caption, finish } = relay(mat, 'identityRelay ' + cue.side)
      const ring = document.createElement('i')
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
      for (const [i, { box, label }] of destinations.entries()) {
        const tx = midX(box), ty = midY(box)
        const dx = tx - x, dy = ty - y
        const r = Math.max(Math.hypot(dx, dy), 1)
        const bend = Math.min(26, r * .23)
        const mx = (x + tx) / 2 + dy / r * bend
        const my = (y + ty) / 2 - dx / r * bend
        trace(svg, moves, `M${x} ${y} Q${mx} ${my} ${tx} ${ty}`, i ? 105 : 55, 285)
        if (!i) {
          // On compact boards temporarily replace the reminder. The player
          // name, identity title, counters and the playmat all stay readable.
          last = caption(cue.name, label, box, inline)
        }
      }
      stops.push(finish(last, origin.el, ...destinations.map(d => d.el)))
    }

    for (const side of sides) {
      const income = gains.find(p => p.side === side)
      const collected = deposits.filter(p => p.side === side)
      if (!income && !collected.length) continue
      const seat = mat.querySelector('.pilot.' + side)
      const pool = seat && anchor(seat, '.money > span')
      if (!seat || !pool) continue
      if (collected.length) {
        const layout = depositLayout(mat, pool, collected, prior)
        const flight = relay(mat, 'deposit')
        const { last, anchors } = animateDeposit(flight, layout)
        stops.push(flight.finish(last, pool.el, ...anchors))
      }
      if (!income) continue
      const from = installedOrigin(mat, income.uid)
      // Offscreen cards use the reminder strip to keep the score visible.
      const inline = !from && !mat.querySelector('.identityRelay.' + side + ' .inReminder')
        ? anchor(seat, '.identityReminder')?.box : undefined
      const { svg, moves, caption, finish } = relay(mat, 'cardPayout')
      const origins: Element[] = []
      // Follow the break signal with a short return to the pool.
      let source: DOMRect | undefined
      if (from) {
        const x = midX(from.box), y = midY(from.box)
        const tx = midX(pool.box), ty = midY(pool.box)
        trace(svg, moves, `M${x} ${y} Q${(x + tx) / 2} ${y} ${tx} ${ty}`, 140, 265)
        origins.push(from.el)
        source = new DOMRect(x, y, 0, 0)
      }
      const badge = caption(income.source, '+' + income.amount + '₡', source ?? pool.box, inline, 112)
      stops.push(finish(badge, pool.el, ...origins))
    }
    return () => { for (const stop of stops) stop() }
  })
  return () => { stopTicket(); stopRoutes?.() }
}
