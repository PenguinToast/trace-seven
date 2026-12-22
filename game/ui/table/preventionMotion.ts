import type { BoardEvent, DamagePrevention } from '../../types.ts'
import { damage, text } from '../../engine/logMessages.ts'
import { cardFlight, type CardFlight } from './cardFlight.ts'
import { afterBoardScroll, appendEffect, clearFlight } from './motionLifecycle.ts'
import { midX, midY, visibleBox } from './motionElements.ts'
import { motionText } from './motionText.ts'
import { pileAnchor } from './pileAnchor.ts'
import './preventionMotion.css'

// One shield at the Grip. Never sum separate hits or infer prevention
// from the size of the hand, a translated receipt or an old recording.
const guardIndex = (events: BoardEvent[]) => events.findLastIndex(e => e.kind === 'prevent' && e.damage?.prevented)

// Leave time for the blocked pips to turn over before the actual loss.
// Only the hit, never a pending remainder, can trigger a cut.
export function guardLead(events: BoardEvent[]) {
  const index = guardIndex(events)
  return index >= 0 && index < events.findIndex(e => e.kind === 'damage') ? 350 : 0
}

function part(parent: HTMLElement, name: string, label = '') {
  const el = document.createElement('span')
  el.className = name
  el.textContent = label
  parent.append(el)
  return el
}

function shield({ layer, fx }: CardFlight, prevented: number) {
  const plate = part(layer, 'guardPlate')
  part(part(plate, 'guardShield'), 'guardCount', String(prevented))
  fx(plate, [{ scale: '.7', translate: '0 10px' }, { scale: '1.06' }, { scale: '1' }], 214, 0, 'ease-out')
  const count = Math.min(3, prevented)
  for (let i = 0; i < count; i++) {
    const strike = part(plate, 'guardStrike')
    const x = (i - (count - 1) / 2) * 24
    strike.style.left = 50 + x + '%'
    strike.style.top = Math.abs(x) * .34 + '%'
    const delay = 96 + i * 45
    fx(part(strike, 'guardBolt'), [
      { opacity: 0, translate: '7px -22px' }, { opacity: 1, offset: .45 },
      { translate: '0', opacity: 1, offset: .8 }, { opacity: 0 },
    ], 143, delay)
    fx(part(strike, 'guardRipple'), [
      { scale: '.15', opacity: 0 }, { opacity: 1, offset: .18 }, { opacity: 0, scale: '1.1' },
    ], 196, delay + 104)
  }
}

function pips({ layer, fx }: CardFlight, { prevented, remaining }: DamagePrevention) {
  const row = part(layer, 'guardPips')
  // Larger hits use two counted symbols. Never clip away pending damage.
  const group = prevented + remaining > 6
  for (let i = 0; i < (group ? 2 : prevented + remaining); i++) {
    const blocked = i < (group ? 1 : prevented)
    const pip = part(row, 'guardPip', group ? String(blocked ? prevented : remaining) : '')
    const live = part(pip, 'guardLive')
    if (!blocked) continue
    const delay = 72 + i * 24
    const safe = part(pip, 'guardSafe')
    fx(live, [{ scale: '1' }, { scale: '0 1' }], 56, delay)
    fx(safe, [{ scale: '0 1' }, { scale: '1.12' }, { scale: '1' }], 102, delay + 56)
  }
}

// Anchor to the whole Grip (including anonymous sleeves) or its count.
// A folded hand never needs an individual card or a private identifier.
export function animatePrevention(table: HTMLElement, events: BoardEvent[]) {
  const event = events[guardIndex(events)]
  if (event?.kind !== 'prevent' || !event.damage) return
  const result = event.damage
  return afterBoardScroll(table, () => {
    if (table.matches('[data-seek]') || document.querySelector('dialog[open], .pickImpact')) return
    const arena = table.querySelector('.arena')!
    const bounds = arena.getBoundingClientRect()
    const hand = table.matches('.runner') ? table.querySelector('.hand') : null
    const box = visibleBox(hand)
    const grip = box && hand ? { el: hand, box } : pileAnchor(table, 'runner', 'hand')
    const anchor = grip?.box ?? table.querySelector('.pilot.runner')!.getBoundingClientRect()
    const { type, prevented, remaining } = result
    const flight = cardFlight('damageGuard')
    const { layer, moves, fx } = flight
    layer.dataset.damage = type
    layer.dataset.prevented = String(prevented)
    layer.dataset.remaining = String(remaining)
    layer.style.maxWidth = bounds.width - 8 + 'px'
    if (remaining) pips(flight, result)
    else shield(flight, prevented)
    part(layer, 'guardLabel', motionText(text('Prevented {damage}', { damage: damage(prevented, type) })))
    appendEffect(table, layer)
    const w = layer.offsetWidth / 2 + 4, h = layer.offsetHeight / 2 + 4
    // Keep clear of the controls when a small board folds the hand away.
    const top = Math.max(0, Math.min(bounds.top, anchor.top))
    const bottom = Math.min(innerHeight, Math.max(bounds.bottom, anchor.bottom))
    layer.style.left = Math.max(bounds.left + w, Math.min(bounds.right - w, midX(anchor))) + 'px'
    layer.style.top = Math.max(top + h, Math.min(bottom - h, midY(anchor))) + 'px'
    fx(layer, [{ opacity: 0 }, { opacity: 1, offset: .12 }, { opacity: 1, offset: .76 },
      { opacity: 0 }], events.some(e => e.kind === 'damage') ? 530 : 810)
    return clearFlight(layer, moves, arena, grip?.el ?? table)
  }, { cancelOnReframe: true })
}
