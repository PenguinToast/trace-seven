import { duration } from '../animationSpeed.ts'
import type { IdentityCue, Landing } from './identityFeedback.ts'
import { clearOnInteraction, midX, midY, svgNS, trace, visibleBox } from './motionElements.ts'
import './identityRelay.css'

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

// Transient paint only. A second click, a scroll or a timeline jump can
// interrupt the entire effect without touching the pending game action.
export function showIdentityRelay(cues: IdentityCue[]) {
  if (!cues.length || document.documentElement.classList.contains('still')) return
  const mat = document.querySelector('.table')
  if (!mat || mat.matches('[data-intro-board],[data-seek]')) return
  const stops: (() => void)[] = []
  const frame = requestAnimationFrame(() => {
    if (!mat.isConnected || document.querySelector('dialog[open]') || document.documentElement.classList.contains('still')) return
    for (const cue of cues) {
      const seat = mat.querySelector('.pilot.' + cue.side)
      if (!seat || mat.querySelector('[data-identity-signature="' + CSS.escape(cue.id) + '"]')) continue
      // The tightest layout keeps the name but drops the portrait.
      const origin = anchor(seat, '.ident .avatar') ?? anchor(seat, '.ident h3')
      if (!origin) continue
      const layer = document.createElement('div')
      layer.className = 'identityRelay ' + cue.side
      layer.setAttribute('aria-hidden', 'true')
      const svg = document.createElementNS(svgNS, 'svg')
      layer.append(svg)
      mat.append(layer)
      const moves: Animation[] = []
      const from = origin.box, x = midX(from), y = midY(from)
      const ring = document.createElement('i')
      const portrait = origin.el.classList.contains('avatar')
      ring.className = portrait ? 'relayRing' : 'relayRing nameRing'
      Object.assign(ring.style, { left: from.left + 'px', top: from.top + 'px', width: from.width + 'px', height: from.height + 'px' })
      layer.append(ring)
      let last = ring.animate([
        { opacity: 0, scale: '.95' },
        { opacity: 1, scale: '1.04', offset: .18 },
        { opacity: 0, scale: portrait ? '1.5' : '1.12' },
      ], { duration: duration(360) })
      moves.push(last)

      // One caption and at most two routes per identity. All individual
      // receipts, including aggregate payments, stay in Recent changes.
      const anchors = new Set<Element>()
      for (const target of cue.landings) {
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
          const badge = document.createElement('span')
          badge.className = 'relayBadge'
          const name = document.createElement('span')
          name.textContent = cue.name
          const effect = document.createElement('b')
          effect.textContent = target.label
          badge.append(name, effect)
          layer.append(badge)
          // On a compact board, use the player byline above the identity
          // name. Placing a caption below the seats can cover server titles.
          const byline = anchor(seat, '.ident small')?.box
          const compact = !!anchor(seat, '.seatToggle')
          if (compact && byline) {
            badge.classList.add('inByline')
            badge.style.width = byline.width + 'px'
            badge.style.left = byline.left + 'px'
            badge.style.top = byline.top + 'px'
          } else {
            badge.style.left = Math.max(4, Math.min(innerWidth - badge.offsetWidth - 4, tx - badge.offsetWidth / 2)) + 'px'
            badge.style.top = Math.max(4, Math.min(innerHeight - badge.offsetHeight - 4, dest.box.top - badge.offsetHeight - 4)) + 'px'
          }
          last = badge.animate([
            { opacity: 0, translate: '0 4px' }, { opacity: 1, translate: '0', offset: .14 },
            { opacity: 1, offset: .73 }, { opacity: 0, translate: '0 -4px' },
          ], { duration: duration(480), delay: duration(180), fill: 'backwards' })
          moves.push(last)
        }
        if (anchors.size === 2) break
      }
      for (const a of moves) a.id = 'boardMotion'
      // The badge outlasts both trails. If a destination scrolled off the
      // board, the portrait still reacts without pointing to another card.
      stops.push(clearOnInteraction(last, () => {
        for (const a of moves) a.cancel()
        layer.remove()
      }, origin.el, ...anchors))
    }
  })
  return () => {
    cancelAnimationFrame(frame)
    for (const stop of stops) stop()
  }
}
