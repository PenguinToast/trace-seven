import type { Snapshot } from '../../protocol.ts'
import type { BoundaryStyle } from './boundaryPolicy.ts'
import { midX, midY, visibleBox } from './motionElements.ts'

// Follow the same public targets as the board. In Audit the project is a
// bonus. Evidence suggests possible loot, but requires no particular server.
function openingTargets({ heist, mission }: Snapshot['view']) {
  if (!heist) return mission?.targets ?? []
  if (heist.project) return heist.targets.filter(id => id === 'hq' || id === 'rd')
  return heist.job === 'evidence' ? [] : heist.targets
}

export function startOpeningMotion(table: HTMLElement, root: HTMLElement, snap: Snapshot, style: BoundaryStyle, ms: number) {
  const layer = root.querySelector<HTMLElement>('.openingFx')!
  const cut = style === 'crosscut'
  const moves: Animation[] = []
  function play(el: Element, keys: Keyframe[], start: number, length: number, fill: FillMode = 'none') {
    const a = el.animate(keys, { delay: start * ms, duration: length * ms, fill, easing: 'cubic-bezier(.19,.72,.28,1)' })
    a.id = 'boardMotion'
    moves.push(a)
  }

  // Measure once before any cards or seats move. A compact seat may have
  // hidden its pile buttons. In that case the identity is the deck origin.
  const mat = table.querySelector<HTMLElement>('.arena')!
  const matBox = mat.getBoundingClientRect()
  const own = table.querySelector('.pilot.' + snap.view.side)
  const deck = snap.view.side === 'corp' ? table.querySelector('[data-central="rd"] .node') : own?.querySelector('[data-pile="deck"]')
  const origin = visibleBox(deck) ?? visibleBox(own?.querySelector('.ident')) ?? matBox
  const seats = ['corp', 'runner'].flatMap(side => {
    const el = table.querySelector<HTMLElement>('.pilot.' + side + ' .ident')
    const rect = visibleBox(el)
    return el && rect ? [{ el, rect, side }] : []
  })
  const servers = openingTargets(snap.view).flatMap(id => {
    const el = table.querySelector<HTMLElement>('[data-site="' + CSS.escape(id) + '"]')
    const rect = visibleBox(el?.querySelector('.node')) ?? visibleBox(el)
    return el && rect ? [{ el, rect }] : []
  })
  const anchors = servers.map(s => s.rect)
  if (!anchors.length) anchors.push(visibleBox(mat.querySelector('.turnTitle')) ?? matBox)

  const slots = [...mat.querySelectorAll<HTMLElement>('.hand .cardWrap')].flatMap(el => {
    const pic = el.querySelector<HTMLImageElement>('.face > img.cardart')
    if (!pic) return []
    const end = pic.getBoundingClientRect()
    const row = el.closest('.hand')!.getBoundingClientRect()
    if (!end.width || midX(end) < row.left || midX(end) > row.right) return []
    return [{ el, pic, end, width: pic.offsetWidth, angle: el.style.getPropertyValue('--angle') || '0deg' }]
  })
  const fan = mat.querySelector('.opponentFan')
  const stack = visibleBox(fan)
  const sleeves = fan && stack ? [...fan.querySelectorAll(':scope > span')].map(el => ({
    el, dx: midX(stack) - midX(el.getBoundingClientRect()),
  })) : []

  for (const { el, rect, side } of seats) {
    if (!cut) play(el, [{ opacity: .42, translate: '-8px 0' }, { opacity: 1, translate: '0 0' }], 0, .26)
    if (cut) continue
    const color = side === 'corp' ? 'var(--ember)' : 'var(--mint)'
    for (const dest of anchors) {
      const dx = midX(dest) - midX(rect), dy = midY(dest) - midY(rect)
      const beam = document.createElement('span')
      beam.className = 'openingBeam'
      Object.assign(beam.style, {
        left: midX(rect) + 'px', top: midY(rect) + 'px', width: Math.hypot(dx, dy) + 'px',
        transform: 'rotate(' + Math.atan2(dy, dx) + 'rad)', color,
      })
      const light = document.createElement('i')
      beam.append(light)
      layer.append(beam)
      play(light, [
        { transform: 'translateX(-100%)', opacity: 0 },
        { opacity: 1, offset: .22 },
        { transform: 'translateX(235%)', opacity: 1, offset: .79 },
        { transform: 'translateX(345%)', opacity: 0 },
      ], .045, .47, 'both')
    }
  }
  for (const { el } of servers) play(el, [
    { boxShadow: '0 0 0 transparent' },
    { boxShadow: '0 0 24px #73f5d78a, inset 0 0 0 2px var(--mint)', offset: .3 },
    { boxShadow: '0 0 0 transparent' },
  ], cut ? .59 : .36, .37)

  // Spread the anonymous sleeves from a stack just beyond the upper edge.
  // Keep each sleeve's resting transform and the fan's clipping intact.
  const start = cut ? .54 : .26
  for (const [i, { el, dx }] of sleeves.entries()) {
    const at = start + .12 * i / Math.max(1, sleeves.length - 1)
    play(el, [
      { translate: `${dx}px -64%`, opacity: 0 },
      { opacity: 1, offset: .4 },
      { translate: '0 0', opacity: 1 },
    ], at, .26, 'backwards')
  }

  // The hand's scroll container would clip a real card anywhere outside its
  // row. Fly a noninteractive copy of the visible face, then give the real
  // card its slot back. Pointer input cancels both sides of this handoff.
  const stagger = .19 / Math.max(1, slots.length - 1)
  for (const [i, { el, pic, end, width, angle }] of slots.entries()) {
    const copy = document.createElement('img')
    copy.src = pic.currentSrc || pic.src
    copy.alt = ''
    copy.className = 'openingCard'
    copy.style.width = width + 'px'
    layer.append(copy)
    const fromX = midX(origin), fromY = midY(origin), toX = midX(end), toY = midY(end)
    const at = start + i * stagger
    const flight = .246
    play(copy, [
      { transform: `translate(${fromX}px,${fromY}px) translate(-50%,-50%) rotate(-13deg) scale(.24)`, opacity: 0 },
      { opacity: 1, offset: .16 },
      { transform: `translate(${(fromX + toX) / 2}px,${(fromY + toY) / 2 - 32}px) translate(-50%,-50%) rotate(-6deg) scale(.74)`, offset: .49 },
      { opacity: 1, offset: .9 },
      { transform: `translate(${toX}px,${toY}px) translate(-50%,-50%) rotate(${angle})`, opacity: 0 },
    ], at, flight, 'both')
    play(el, [{ opacity: 0 }, { opacity: 1 }], at + flight * .83, flight * .17, 'backwards')
  }
  return () => {
    for (const a of moves) a.cancel()
    layer.replaceChildren()
  }
}
