import { type Artwork } from '../cards/artwork.ts'
import type { Face } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { boardFlash } from './motionElements.ts'
import { showRootRez } from './rootRez.ts'
import { faceArt } from './presentation.ts'
import type { BoardChange, RootRez } from './boardChanges.ts'
import type { ChangeRow } from './changeSummary.ts'

const local = {
  hand: '.seatHand, [data-pile=hand]',
  deck: '[data-pile=deck]',
  discard: '[data-discard]',
  aside: '[data-pile=aside]',
  resolving: '[data-pile=resolving]',
  removed: '[data-pile=removed]',
  other: '[data-pile=other]',
  score: '.track',
  clicks: '.clicks',
  badPub: '.seatStat[data-stat=badPub]',
  memory: '.seatStat[data-stat=memory]',
  purge: '.seatChanges',
}
const central = { hand: 'hq', deck: 'rd', discard: 'archives' }

// A single resolution can change a card, its host, a pile and both
// balances. Pulse each visible surface once, without moving hit targets.
export function pulseChanges(targets: BoardChange[], rows: ChangeRow[], active: Map<Element, Animation>, cardArt: Artwork) {
  if (document.documentElement.classList.contains('still')) return
  const mat = document.querySelector('.table')
  if (!mat) return
  const elements = new Map<Element, string>()
  const rezzes = new Map<string, RootRez>()
  const add = (root: Element | null, selector: string, color = '#91e2ff') => {
    for (const el of root?.querySelectorAll(selector) ?? []) elements.set(el, color)
  }
  const seat = { runner: mat.querySelector('.pilot.runner'), corp: mat.querySelector('.pilot.corp') }
  // The agenda flight has its own arrival pulse. Avoid a competing
  // outline on the same score row and point meter.
  const award = targets.findLast(t => t.award)?.award
  const shift = targets.some(t => t.target === 'turn')
  if (shift) {
    for (const el of mat.querySelectorAll('.clicks, .divider > small')) active.get(el)?.cancel()
  }
  for (const { side, target, server, uid, hosted, swept, rootRez } of targets) {
    if (swept) continue
    if (target === 'turn' || (shift && target === 'clicks')) continue
    if (target === 'mark') continue // The mark has its own reticle.
    if (award && ((target === 'score' && side === award.side) || (uid && uid === award.uid))) continue
    if (target === 'card' && uid) {
      if (rootRez) rezzes.set(uid, rootRez)
      const face = '[data-uid="' + CSS.escape(uid) + '"]'
      add(mat, hosted ? face + ', ' + face + ' ~ .hostTab' : face)
    } else if (target === 'server' && server) add(mat, '[data-site="' + CSS.escape(server) + '"] .sitename')
    else if (target === 'run') add(mat, '.divider > small')
    else if (target === 'mission') add(mat, '.objectiveTrack')
    else if (target !== 'card' && target !== 'server') {
      add(seat[side], local[target], target === 'removed' ? '#d0b1ff' : undefined)
      if (side === 'corp' && (target === 'hand' || target === 'deck' || target === 'discard'))
        add(mat, '[data-central="' + central[target] + '"] .sitename small')
    }
  }
  for (const { side, deltas } of rows) {
    // A rapid follow-up may use only a hosted card. Clear the previous
    // balance pulse so it doesn't look like a second charge to the pool.
    if (deltas.some(d => d.reason === 'paid')) {
      for (const el of seat[side]?.querySelectorAll('.money > *') ?? []) active.get(el)?.cancel()
    }
    for (const d of deltas) {
      if (d.kind === 'tags') add(seat[side], '.seatStat[data-stat=tags]', d.amount > 0 ? '#ff9991' : '#72f3cc')
      else if (d.kind === 'storedCredits') {
        // Installed cards have their own circuit. Resolving events can
        // pay from the ribbon even while the pool stays unchanged.
        if (d.bankUid) add(mat, '[data-run-source="' + CSS.escape(d.bankUid) + '"] .relayEffect', '#ffc081')
      } else add(seat[side], d.kind === 'runCredits' ? '.money > small' : '.money > span', d.amount > 0 ? '#72f3cc' : '#ffc081')
    }
  }
  // Compact and expanded boards share a snapshot but hide different
  // readouts. Check the whole batch before adding any animation layers.
  const visible = [...elements].filter(([el]) => el.checkVisibility?.() !== false)
  function track(el: Element, pulse: Animation) {
    active.set(el, pulse)
    pulse.onfinish = pulse.oncancel = () => {
      if (active.get(el) === pulse) active.delete(el)
    }
  }
  for (const [el, color] of visible) {
    active.get(el)?.cancel()
    const rez = rezzes.size && rezzes.get(el.getAttribute('data-uid') ?? '')
    if (rez && el.matches('.arena .roots .face')) {
      const pulse = showRootRez(el, rez, cardArt)
      if (pulse) track(el, pulse)
      continue
    }
    if (el.matches(':focus-visible')) continue
    if (el.hasAttribute('data-preparing') || el.querySelector('.iceHalo, .iceBlackout, .counterCircuit')) continue
    // Keep focus and cancellation on the button, but light just the
    // diamonds, even when a lesson puts a label alongside them.
    const pips = el.matches('.clicks') ? el.querySelector('.clickPips') : null
    const style = pips || el.matches('.money > *') ? 'readout'
      : el.matches('[data-uid], .hostTab, .objectiveTrack') ? 'ring' : 'wash'
    track(el, boardFlash(pips ?? el, { color, style, ms: 840, easing: 'ease-out' }))
  }
}

// An installed card can leave play for a hidden zone. Collapse it where
// it was, using only its previous face and no assumed destination.
export function animateDepartures(faces: Face[], positions: Map<string, DOMRect>, moves: Animation[], cardArt: Artwork) {
  const arena = document.querySelector('.arena')!
  const bounds = arena.getBoundingClientRect()
  for (const face of faces.slice(0, 6)) {
    const box = positions.get(face.uid)
    if (!box?.width) continue
    const x = box.left + box.width / 2, y = box.top + box.height / 2
    if (x < bounds.left || x > bounds.right || y < bounds.top || y > bounds.bottom) continue
    const art = faceArt(face)
    const tile = art ? document.createElement('img') : document.createElement('span')
    if (art) tile.setAttribute('src', cardArt(art))
    tile.className = 'flyingCard departingCard'
    tile.setAttribute('aria-hidden', 'true')
    tile.style.width = Math.min(box.width, box.height) + 'px'
    tile.style.height = Math.max(box.width, box.height) + 'px'
    tile.style.left = x + 'px'
    tile.style.top = y + 'px'
    tile.style.rotate = box.width > box.height ? '90deg' : '0deg'
    arena.parentElement!.append(tile)
    const fade = tile.animate([{ opacity: .88, scale: 1 }, { opacity: 0, scale: .45 }],
      { duration: duration(340), easing: 'ease-in', fill: 'forwards' })
    fade.onfinish = fade.oncancel = () => tile.remove()
    moves.push(fade)
  }
}
