import type { BreakerBoost, View } from '../../types.ts'
import { cards } from '../../catalog.ts'
import { duration } from '../animationSpeed.ts'
import { cardLocations } from './choiceLabels.ts'
import { clearOnInteraction, visibleBox } from './motionElements.ts'
import './strengthSync.css'

function part(parent: Element, name: string) {
  const el = document.createElement('i')
  el.className = name
  el.setAttribute('aria-hidden', 'true')
  parent.append(el)
  return el
}

// One row per activation, even for a +3 or +9 ability. The real strength
// beneath the roll is already correct for the player's next action.
function roll(parent: Element, values: string[], ms: number, moves: Animation[], delay = 0) {
  const strip = part(part(parent, 'syncWindow'), 'syncRoll')
  strip.textContent = values.join('\n')
  moves.push(strip.animate(values.map((_, i) => ({
    translate: '0 -' + i + 'em', easing: 'ease-in-out',
  })), { duration: duration(ms), delay: duration(delay), fill: 'both' }))
}

function shield(uid: string) {
  return document.querySelector('.arena .face[data-uid="' + CSS.escape(uid) + '"] > .tokens > [data-stat=strength]')
}

export function animateBoost(boosts: BreakerBoost[], view: View, moves: Animation[]) {
  const { source, ice, from } = boosts[0]
  const { to, matched } = boosts.at(-1)!
  const card = view.rig.find(f => f.uid === source) ?? cardLocations(view).get(source)?.face
  if (!card?.id || card.strength === undefined) return 0
  const breaker = shield(source), target = shield(ice)
  const box = visibleBox(breaker), edge = visibleBox(target)
  let badge = breaker
  let dock: HTMLElement | undefined
  let outside = false
  if (badge && box) {
    const rig = badge.closest('.rig')
    outside = !!rig && !badge.closest('.cardWrap')?.previousElementSibling &&
      box.left - rig.getBoundingClientRect().left > 52
  } else {
    // Short boards keep the encountered ice in view. Bring the named
    // breaker shield to that card instead of scrolling the rig into view.
    if (!target || (!edge && !visibleBox(target.closest('.face')))) return 0
    const arena = target.closest('.arena')!.getBoundingClientRect()
    dock = part(target, 'syncTool')
    if ((edge ?? target.getBoundingClientRect()).bottom + 38 > arena.bottom) dock.classList.add('above')
    part(dock, 'syncName').textContent = card.title ?? cards[card.id].title
    badge = part(dock, 'syncBadge')
  }

  // Bound both the motion and the work for a very long shortcut. Sample
  // actual values rather than interpolating strength the breaker never had.
  const steps = boosts.length <= 4 ? boosts : [boosts[0], ...boosts.slice(-3)]
  const rise = [0, 127, 182, 231, 264][steps.length]
  const hold = 248, settle = rise + hold
  const layer = part(badge, 'strengthSync')
  const wheel = part(layer, 'syncShield')
  roll(wheel, [String(from), ...steps.map(b => String(b.to))], rise, moves)
  const beat = rise / steps.length
  if (!dock) {
    const gain = part(layer, 'syncGain')
    if (outside) gain.classList.add('outside')
    else if (badge.nextElementSibling) gain.classList.add('above')
    const deltas = steps.map(b => '+' + (b.to - from))
    if (steps.length === 1) gain.textContent = deltas[0]
    else roll(gain, deltas, rise - beat, moves, beat)
    moves.push(gain.animate([{ opacity: 0, translate: '0 5px' }, { opacity: 1, translate: '0', offset: .19 },
      { opacity: 1, offset: .76 }, { opacity: 0, translate: '0 -7px' }], duration(settle + 65)))
  }
  moves.push(wheel.animate([{ scale: 1 }, { scale: 1.23, offset: .55 }, { scale: 1 }],
    { duration: duration(beat), iterations: steps.length }))
  const lights: Element[] = []
  if (matched !== undefined) {
    const light = (token: Element, strength: number) => {
      const flash = part(token, 'syncShield syncMatch')
      flash.textContent = String(strength)
      lights.push(flash)
      moves.push(flash.animate([
        { opacity: 0, scale: 1 }, { opacity: 1, scale: 1.38, offset: .27 },
        { opacity: 1, scale: 1.24, offset: .74 }, { opacity: 0, scale: 1 },
      ], { delay: duration(rise - 10), duration: duration(hold + 20) }))
    }
    light(badge, to)
    if (target && edge && view.servers.some(s => s.ice.some(f => f.uid === ice && f.rezzed && f.strength === matched)))
      light(target, matched)
  }
  const end = (dock ?? wheel).animate([
    { opacity: 1 }, { opacity: 0, translate: dock || card.strength === to ? '0' : '0 .35em' },
  ], { delay: duration(settle), duration: duration(106), fill: 'both', easing: 'ease-in' })
  moves.push(end)
  clearOnInteraction(end, () => {
    // Dismiss the delayed break pulse too if the player acts mid-roll.
    if (end.playState === 'running' || end.playState === 'paused') for (const move of moves) move.cancel()
    if (dock) dock.remove()
    else layer.remove()
    for (const flash of lights) flash.remove()
  }, badge, ...(target ? [target] : []))
  return rise + 62
}
