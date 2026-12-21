import { type Artwork } from '../cards/artwork.ts'
import type { Face, Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { turnFace } from './faceTurn.ts'
import { motionTargets } from './motionTargets.ts'
import { boardFlash, cancelCardFlip, previousFace, visibleFanCard } from './motionElements.ts'
import { showRootPower } from './rootPower.ts'
import type { CardAnimations } from '../../cardAnimations.ts'
import { showStrengthChange } from './strengthSync.ts'
import { faceArt } from './presentation.ts'
import type { BoardChange } from './boardChanges.ts'
import type { CardPayout, ChangeRow } from './changeSummary.ts'
import { depositArrival } from './deposit.ts'
import { showMemory } from './memoryMotion.ts'

const local = {
  hand: '.seatHand, [data-pile=hand]',
  deck: '[data-pile=deck]',
  discard: '[data-discard]',
  aside: '[data-pile=aside]',
  resolving: '[data-pile=resolving]',
  removed: '[data-pile=removed]',
  other: '[data-pile=other]',
  score: '.track',
}
const central = { hand: 'hq', deck: 'rd', discard: 'archives' }

// The badge belongs to the board state. Only the passing edge is transient,
// so cancelling, seeking or skipping the animation never changes the cue.
function muteSweep(el: Element, direction: 'on' | 'off') {
  const layer = document.createElement('span')
  layer.className = 'muteSweep'
  layer.setAttribute('aria-hidden', 'true')
  const line = document.createElement('span')
  layer.append(line)
  el.append(layer)
  const move = line.animate([
    { translate: '-72% 0', opacity: 0 }, { opacity: 1, offset: .22 },
    { opacity: 1, offset: .7 }, { translate: '72% 0', opacity: 0 },
  ], { duration: duration(290), direction: direction === 'off' ? 'normal' : 'reverse', easing: 'ease-in-out' })
  move.id = 'boardMotion'
  const remove = () => layer.remove()
  move.addEventListener('finish', remove)
  move.addEventListener('cancel', remove)
  return move
}

// A single resolution can change a card, its host, a pile and both
// balances. Pulse each visible surface once, without moving hit targets.
export function preparePulses(changes: BoardChange[], rows: ChangeRow[], active: Map<Element, Animation>) {
  if (document.documentElement.classList.contains('still')) return
  const mat = document.querySelector('.table')
  if (!mat) return
  const targets = motionTargets(changes, visibleFanCard)
  const elements = new Map<Element, string>()
  const cardEffects = new Map<string, BoardChange>()
  const add = (root: Element | null, selector: string, color = '#91e2ff') => {
    for (const el of root?.querySelectorAll(selector) ?? []) elements.set(el, color)
  }
  const seat = { runner: mat.querySelector('.pilot.runner'), corp: mat.querySelector('.pilot.corp') }
  const actions = mat.querySelector<HTMLElement>('.basicActions')
  const totals = (side: Side) => actions?.dataset.side === side ? actions : null
  // The agenda flight has its own arrival pulse. Avoid a competing
  // outline on the same score row and point meter.
  const awards = targets.filter(t => t.award)
  if (targets.some(t => t.target === 'turn'))
    for (const el of mat.querySelectorAll('.divider > small')) active.get(el)?.cancel()
  let memory: BoardChange['memory']
  for (const change of targets) {
    const { side, target, server, uid, hosted, swept } = change
    if (swept || change.handLimit) continue
    if (target === 'turn' || target === 'clicks') continue
    if (target === 'mark') continue // The mark has its own reticle.
    if (target === 'memory') {
      memory = change.memory
      continue
    }
    if (awards.some(a => (target === 'score' && side === a.side) || (uid && uid === a.award!.uid))) continue
    if (target === 'card' && uid) {
      if (!hosted && (change.rootPower || change.strength || change.suppression)) cardEffects.set(uid, change)
      if (change.turnFrom) {
        const { uid: copy } = change.turnFrom
        cardEffects.set(copy, change)
        if (hosted) add(mat, '.arena [data-hosted-uid="' + CSS.escape(copy) + '"]')
      }
      const face = '[data-uid="' + CSS.escape(uid) + '"]'
      if (change.fan) elements.set(change.fan, '#91e2ff')
      else add(mat, hosted ? face + ' ~ .hostTab' : face)
    } else if (target === 'server' && server) add(mat, '[data-site="' + CSS.escape(server) + '"] .sitename')
    else if (target === 'run' || target === 'purge') add(mat, '.divider > small')
    else if (target === 'mission') add(mat, '.objectiveTrack:not(:has(.objectiveRoute))')
    else if (target !== 'card' && target !== 'server') {
      add(seat[side], local[target], target === 'removed' ? '#d0b1ff' : undefined)
      if (target === 'hand') add(totals(side), '[data-resource=hand] .basicValue')
      if (side === 'corp' && (target === 'hand' || target === 'deck' || target === 'discard'))
        add(mat, '[data-central="' + central[target] + '"] .sitename small')
    }
  }
  for (const { side, deltas } of rows) {
    // A rapid follow-up may use only a hosted card. Clear the previous
    // balance pulse so it doesn't look like a second charge to the pool.
    if (deltas.some(d => d.reason === 'paid')) {
      for (const root of [seat[side], totals(side)])
        for (const el of root?.querySelectorAll('.creditPool') ?? []) active.get(el)?.cancel()
    }
    for (const d of deltas) {
      if (d.kind === 'tags' || d.kind === 'badPub') {
        const color = d.amount > 0 ? '#ff9991' : '#72f3cc'
        add(seat[side], '.seatStat[data-stat=' + d.kind + ']', color)
        if (d.kind === 'tags') add(totals(side), '[data-resource=tags] .basicValue', color)
      } else if (d.kind === 'storedCredits') {
        // Installed cards have their own circuit. Resolving events can
        // pay from the ribbon even while the pool stays unchanged.
        if (d.bankUid) add(mat, '[data-run-source="' + CSS.escape(d.bankUid) + '"] .relayEffect', '#ffc081')
      } else if (d.kind === 'credits') {
        for (const root of [seat[side], totals(side)]) add(root, '.creditPool', d.amount > 0 ? '#72f3cc' : '#ffc081')
      }
    }
  }
  // Compact and expanded boards share a snapshot but hide different
  // readouts. Check the whole batch before adding any animation layers.
  const visible = [...elements].filter(([el]) => el.checkVisibility?.() !== false)
  return { active, mat, seat, totals, visible, memory, cardEffects, targets }
}

export function pulseChanges(batch: ReturnType<typeof preparePulses>, cardArt: Artwork, deposits: CardPayout[], corp?: CardAnimations) {
  if (!batch) return
  const { active, mat, seat, totals, visible, memory, cardEffects } = batch
  function track(el: Element, pulse: Animation) {
    pulse.id ||= 'boardFeedback'
    active.set(el, pulse)
    pulse.onfinish = pulse.oncancel = () => {
      if (active.get(el) === pulse) active.delete(el)
    }
  }
  if (memory && !mat.hasAttribute('data-seek')) {
    const badge = seat.runner?.querySelector('.seatStat[data-stat=memory]')
    if (badge) {
      for (const [el, animation] of active) if (badge.contains(el)) animation.cancel()
      showMemory(badge, memory, track)
    }
  }
  for (const [el, color] of visible) {
    active.get(el)?.cancel()
    const effect = cardEffects.size ? cardEffects.get(el.getAttribute('data-uid') ?? el.getAttribute('data-hosted-uid') ?? '') : undefined
    if (effect?.turnFrom && !mat.hasAttribute('data-seek') && el.matches('.arena :is(.face, .hostArt), .hostFan .face, .currentDock')) {
      const front = el.firstElementChild
      if (front && !el.hasAttribute('data-preparing')) {
        const ice = el.matches('.icebank .face')
        if (!ice && !effect.hosted) cancelCardFlip(front)
        turnFace(front, previousFace(effect.side, effect.turnFrom, cardArt), ice ? 'X' : 'Y')
      }
      continue
    }
    if (effect?.rootPower && el.matches('.arena .roots .face')) {
      const pulse = showRootPower(el, effect.rootPower, cardArt, corp)
      if (pulse) track(el, pulse)
      continue
    }
    if (effect?.strength && el.matches('.arena .face, .hostFan .face')) {
      const pulse = showStrengthChange(el, effect.strength)
      if (pulse) {
        track(el, pulse)
        continue
      }
    }
    if (effect?.suppression && el.matches('.ident, .arena .face, .hostFan .face')) {
      if (!mat.hasAttribute('data-seek')) track(el, muteSweep(el, effect.suppression))
      continue
    }
    if (el.matches(':focus-visible')) continue
    if (el.hasAttribute('data-preparing') || el.querySelector('.iceHalo, .iceBlackout, .counterCircuit')) continue
    const style = el.matches('.creditPool') ? 'readout'
      : el.matches('[data-uid], .hostTab, .objectiveTrack') ? 'ring' : 'wash'
    const incoming = deposits.length && el.matches('.creditPool') &&
      deposits.some(d => seat[d.side]?.contains(el) || totals(d.side)?.contains(el))
    track(el, boardFlash(el, incoming
      ? { color, style, delay: depositArrival - 74, ms: 422, peak: .18 }
      : { color, style, ms: 840, easing: 'ease-out' }))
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
