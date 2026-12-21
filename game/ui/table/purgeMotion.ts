import { msg } from '../../engine/messages.ts'
import { motionText } from './motionText.ts'
import type { VirusRemoval } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import { counterStamp } from '../cards/CardTokens.tsx'
import { boardFlash, installedSelector, midX, midY, visibleBox, visibleFanCard } from './motionElements.ts'
import { afterBoardScroll, clearFlight } from './motionLifecycle.ts'
import './purgeMotion.css'

type Hit = { el: Element; box: DOMRect; amount: number }
const travel = 505

// Multiple hosted programs may share one socket. Sum them there, separately
// from any counters on the ice itself. Don't pan the board to chase a loss.
function targets(mat: Element, removed: VirusRemoval[]) {
  const hits = new Map<Element, Hit>()
  for (const { uid, amount } of removed) {
    const el = visibleFanCard(uid) ?? mat.querySelector('.arena ' + installedSelector(uid))
    if (!el || !amount) continue
    const hit = hits.get(el)
    if (hit) hit.amount += amount
    else {
      const box = visibleBox(el)
      if (box) hits.set(el, { el, box, amount })
    }
  }
  return [...hits.values()]
}

function at(layer: Element, el: HTMLElement, x: number, y: number) {
  el.style.left = x + 'px'
  el.style.top = y + 'px'
  layer.append(el)
  return el
}

function sweep(layer: Element, hits: Hit[], boxes: DOMRect[], moves: Animation[]) {
  if (!hits.length) return
  const start = Math.min(...boxes.map(b => b.left)) - 18
  const span = Math.max(...boxes.map(b => b.right)) + 18 - start
  const top = Math.min(...boxes.map(b => b.top)) - 23
  const bar = at(layer, document.createElement('div'), start, top)
  bar.className = 'purgeBar'
  bar.style.height = Math.max(...boxes.map(b => b.bottom)) + 23 - top + 'px'
  moves.push(bar.animate([
    { opacity: 0, transform: 'translateX(0)' }, { opacity: 1, offset: .09 },
    { opacity: 1, offset: .92 }, { opacity: 0, transform: 'translateX(' + span + 'px)' },
  ], { duration: duration(travel) }))
  for (const { el, box, amount } of hits) {
    const hosted = el.matches('.hostTab')
    const ice = !hosted && el.closest('.icebank')
    const x = ice || hosted ? midX(box) : box.right - Math.min(20, box.width / 2)
    // Leave two distinct lanes even when a compact socket is only 32px
    // across and both it and the ice are losing counters.
    const y = ice ? box.top + 4 : hosted ? box.bottom - 1 : box.bottom - 11
    const hit = travel * (x - start) / span
    const zero = hosted && el.querySelector('.hostBadge[data-stat=virus]')
    if (zero) moves.push(zero.animate([{ opacity: 0 }, { opacity: 0 }], { duration: duration(hit + 460) + 155 }))
    const old = at(layer, counterStamp('virus', String(amount)), x, y)
    moves.push(old.animate([{ opacity: 1 }, { opacity: 0 }], { delay: duration(hit), duration: 1, fill: 'backwards' }))
    const loss = at(layer, counterStamp('virus', '−' + amount), x, hosted || ice ? y : y - 24)
    moves.push(loss.animate([
      { opacity: 0, translate: '0 5px' },
      { opacity: 1, translate: '0 0', scale: 1.08, offset: .13 },
      { scale: 1, offset: .26 },
      { opacity: 1, translate: '0 0', offset: .78 },
      { opacity: 0, translate: '0 -6px' },
    ], { duration: duration(505) + 155, delay: duration(hit + 10) }))
    moves.push(boardFlash(el, { color: '#ffad69', style: 'rim', peak: .18, delay: hit - 60, ms: 355 }))
    for (let i = 0; i < 8; i++) {
      const spark = at(layer, document.createElement('i'), x + (i % 4 - 1.5) * 6, y - i % 3 * 4)
      const dx = (i % 4 - 1.5) * 10, dy = -13 - i * 23 % 55
      moves.push(spark.animate([
        { opacity: 0, transform: 'none' }, { opacity: 1, offset: .13 }, { opacity: .8, offset: .42 },
        { opacity: 0, transform: 'translate(' + dx + 'px,' + dy + 'px) rotate(135deg) scale(.3)' },
      ], { duration: duration(250 + i % 3 * 35), delay: duration(hit + i * 3), easing: 'ease-out' }))
    }
  }
}

export function showPurge(removed: VirusRemoval[]) {
  const mat = document.querySelector('.table:not([data-seek], [data-intro-board])')
  const arena = mat?.querySelector<HTMLElement>('.arena')
  if (!mat || !arena || document.querySelector('dialog[open]')) return
  return afterBoardScroll(arena, () => {
    const hits = targets(mat, removed)
    const rig = hits.filter(h => h.el.closest('.rig'))
    const servers = hits.filter(h => !h.el.closest('.rig, .hostFan'))
    const fan = hits.filter(h => h.el.closest('.hostFan'))
    // Cross the whole rig, including unaffected cards, but only light up
    // the counters that were actually removed.
    const row = rig.length ? [...mat.querySelectorAll('.rig .face')].flatMap(el => visibleBox(el) ?? []) : []
    const turn = visibleBox(mat.querySelector('.divider .turnTitle'))
    if (!turn && !hits.length) return
    const layer = document.createElement('div')
    layer.className = 'purgeSweep'
    layer.setAttribute('aria-hidden', 'true')
    mat.append(layer)
    const layers = [layer]
    const moves: Animation[] = []
    if (fan.length) {
      // Keep this part of the sweep inside the portal. Closing the fan
      // removes it without hiding the sweep on the rest of the board.
      const overlay = layer.cloneNode() as HTMLDivElement
      fan[0].el.closest('.hostFan')!.append(overlay)
      layers.push(overlay)
      sweep(overlay, fan, fan.map(h => h.box), moves)
    }
    sweep(layer, rig, row.concat(rig.map(h => h.box)), moves)
    sweep(layer, servers, servers.map(h => h.box), moves)
    if (turn) {
      const total = removed.reduce((sum, p) => sum + p.amount, 0)
      const caption = at(layer, document.createElement('b'), midX(turn), midY(turn))
      caption.textContent = motionText(msg(total === 1 ? '{0} virus counter purged' : '{0} virus counters purged', total))
      moves.push(caption.animate([
        { opacity: 0, scale: .78 }, { opacity: 1, scale: 1.045, offset: .14 }, { scale: 1, offset: .3 },
        { opacity: 1, scale: 1, offset: .81 }, { opacity: 0, scale: .94 },
      ], { delay: duration(travel - 42), duration: duration(620) }))
    }
    return clearFlight(layers, moves)
  })
}
