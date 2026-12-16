import { cards } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import type { Side } from '../../types.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { typeLabel } from '../cards/labels.ts'
import { lossVisibility, type CardLoss } from './cardLoss.ts'
import { type CardFlight, cardReveal, pose } from './cardFlight.ts'
import { part } from './handPickup.ts'
import { midX, midY, previousFace } from './motionElements.ts'
import { startTogether, trackFlight } from './motionLifecycle.ts'
import { motionCard, motionText } from './motionText.ts'
import { sever } from './trashCut.ts'
import './lossMotion.css'

type Spot = { x: number; y: number }
type Scene = { side: Side; mat: DOMRect; end: Spot; art: Artwork }
const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n))
// Keep group recaps readable at Quick without stretching the pause at Relaxed.
// A fast-forwarded replay can still shorten the whole sequence.
const hold = (ms: number) => ms / Math.max(1, duration(1))

function block(parent: HTMLElement, name: string, text?: string) {
  const node = document.createElement('div')
  node.className = name
  if (text) node.textContent = text
  parent.append(node)
  return node
}

function heading(parent: HTMLElement, side: Side, loss: CardLoss, count = '') {
  const header = block(parent, 'lossRoute')
  const path = block(header, 'lossPath', motionText(msg(side === 'corp' ? 'R&D' : 'Grip')))
  path.append(document.createElement('span'), motionText(msg(side === 'corp' ? 'Archives' : 'Heap')) + count)
  block(header, 'lossVisibility', motionText(lossVisibility(loss.facedown))).prepend(document.createElement('i'))
  return header
}

function caption(parent: HTMLElement, { id }: CardLoss, recap = false) {
  const c = cards[id]
  const label = block(parent, 'lossTitle', motionCard(c))
  if (c.type === 'agenda' && c.points != null)
    block(label, 'lossPoints', motionText(msg(c.points === 1 ? '{0} point' : '{0} points', c.points)))
  else if (recap)
    block(label, 'lossKind', typeLabel(c.type, key => motionText(msg(key))))
  return label
}

function fade({ fx }: CardFlight, el: Element, start: number, span: number) {
  fx(el, [{ opacity: 0 }, { opacity: 1, offset: .09 }, { opacity: 1, offset: .91 }, { opacity: 0 }], span, start)
}

// On a folded mat borrow space from the seats above it. Keep the decision
// panel, which is beside or below the mat, completely outside the tint.
function stage(mat: DOMRect) {
  if (mat.height >= 152) return mat
  const top = Math.max(3, Math.min(mat.top, mat.bottom - 152))
  return new DOMRect(mat.x, top, mat.width, mat.bottom - top)
}

export function revealLoss(
  batch: CardFlight, { side, mat, end, art }: Scene, source: Spot, loss: CardLoss, start: number,
) {
  const { layer, fx } = batch
  // Damage reserves a strip above the card for the amount and source.
  // Put both labels beside the artwork on shallow mats.
  const area = side === 'corp' ? stage(mat) : mat
  const beside = side === 'runner' && area.height < 255
  const gap = area.height < 242 ? 44 : 54
  const height = beside ? Math.min(200, area.height - 12, area.width * .48)
    : Math.min(236, area.height - 2 * gap, (area.width - 20) * 1.4)
  const width = height / 1.4
  const room = beside ? Math.min(area.width - width - 20, 240) : area.width - 8
  const x = midX(area) - (beside ? (room + 8) / 2 : 0)
  const y = beside ? midY(area) : clamp(end.y - height / 2 - 60, area.top + height / 2 + gap, midY(area))
  const box = new DOMRect(x - width / 2, y - height / 2, width, height)
  const { turn, edge, peak, face: lift, settle, release, peakScale } = cardReveal
  const read = release + (loss.facedown ? 145 : 0)
  const tint = part(layer, 'lossTint', area.x, area.y)
  Object.assign(tint.style, { width: area.width + 'px', height: area.height + 'px' })
  fade(batch, tint, start, read + 240)

  const scene = part(layer, 'lossReveal', box.x, box.y)
  scene.dataset.private = String(loss.facedown)
  Object.assign(scene.style, { width: width + 'px', height: height + 'px' })
  scene.style.setProperty('--room', room + 'px')
  const labels = beside ? block(scene, 'lossBeside') : scene
  fade(batch, heading(labels, side, loss), start + 50, read + 55)
  const piece = block(scene, 'lossCard')
  const sheet = block(piece, 'revealSheet')
  const back = previousFace(side)
  const face = previousFace(side, { id: loss.id, uid: '' }, art)
  sheet.append(back, face)
  fx(piece, [
    { ...pose(source.x - x, source.y - y, -8, .22, 0), easing: 'cubic-bezier(.2,.7,.3,1)' },
    { opacity: 1, offset: turn / read },
    { ...pose(0, 0, 0, peakScale), offset: peak / read, easing: 'ease' },
    { ...pose(0, 0, 0, 1), offset: settle / read },
    { opacity: 1, offset: 1 }, { opacity: 0, offset: 1 },
  ], read, start)
  const up = { transform: 'rotateY(-180deg)' }, down = { transform: 'rotateY(0deg)' }
  fx(sheet, [
    down, { ...down, offset: turn / read, easing: 'ease-in' },
    { transform: 'rotateY(-90deg)', offset: edge / read, easing: 'ease-out' },
    { ...up, offset: lift / read }, { ...up, offset: release / read, easing: 'ease-in-out' }, loss.facedown ? down : up,
  ], read, start)
  fade(batch, caption(labels, loss), start + edge, read - edge + 40)

  // The cut masks normally paint from the first frame. Switch from the
  // whole card to both halves together, only after the final turn.
  const cut = part(layer, 'lossCut', 0, 0)
  fx(cut, [{ opacity: 0 }, { opacity: 1 }], read, start, 'steps(1, end)')
  const image = (loss.facedown ? back : face).cloneNode(true) as HTMLElement
  return sever({ ...batch, layer: cut }, box, end, image, side, start + read, false)
}

// When there's empty space between the task and tools on a short landscape
// phone, use it. A tall prompt, log or replay falls back to the mat.
function recapArea(table: Element, side: Side, mat: DOMRect, end: Spot, n: number, bounds: Map<Element, DOMRect>) {
  if (mat.height < 390 && innerWidth > innerHeight) {
    const task = table.querySelector('.desk .task:not([hidden])')
    const next = (task?.closest('.decisionSlot') ?? task)?.nextElementSibling
    // Run totals follow the prompt in the DOM but can sit above it.
    const totals = side === 'runner' && next?.matches('.basicActions.runTotals') ? next : undefined
    const controls = totals ? totals.nextElementSibling : next
    if (task && controls?.matches('.tools:not([hidden])')) {
      const a = task.getBoundingClientRect(), b = controls.getBoundingClientRect()
      const resources = totals?.getBoundingClientRect()
      const top = Math.max(a.bottom, resources?.bottom ?? 0)
      const room = b.top - top - 8
      const rows = Math.min(n, 4, Math.floor((room - 42) / 29))
      const minimum = side === 'runner' && mat.height < 92 ? 1 : Math.min(n, 4)
      if (a.left >= mat.right && a.width >= 174 && rows >= minimum) {
        if (totals && resources) bounds.set(totals, resources)
        bounds.set(task, a)
        bounds.set(controls, b)
        return { x: midX(a), y: (top + b.top) / 2, w: a.width, rows, list: true, height: room,
          rowHeight: Math.min(50, Math.floor((room - 42) / rows)) }
      }
    }
  }
  const area = side === 'corp' ? stage(mat) : mat
  if (area.height < 68) return
  // Closing a sabotage can still be panning to the bottom of HQ.
  // During a run HQ can be entirely off-screen behind the damage cue.
  const hand = table.querySelector<HTMLElement>('.arena .hand')
  const bottom = !hand ? area.bottom : side === 'corp' ? area.bottom - hand.offsetHeight
    : Math.min(area.bottom, hand.getBoundingClientRect().top)
  const available = bottom - area.top
  const list = area.width >= 700 && available >= 60 + 56 * Math.min(n, 6)
  const compact = !list && available < 172
  const short = side === 'runner' && available < 91
  const w = Math.min(list ? 310 : compact ? 508 : 414, area.width - 8)
  const rowHeight = short ? 35 : compact ? (side === 'runner' ? 38 : 43) : list || mat.height < 390 ? 56 : 65
  const head = short ? 33 : compact ? 48 : 60
  const rows = Math.max(1, Math.min(list ? 6 : 3, Math.floor((available - head) / rowHeight)))
  const height = head + Math.min(rows, list ? n : Math.ceil(n / 2)) * rowHeight
  // Beside the pile on desktop when both player panels leave space.
  if (list) {
    const runner = table.querySelector('.pilot.runner')!, corp = table.querySelector('.pilot.corp')!
    const a = runner.getBoundingClientRect(), b = corp.getBoundingClientRect()
    if (a.right <= mat.left && b.top - a.bottom >= height + 8 && end.x - a.left > w + 54) {
      bounds.set(runner, a)
      bounds.set(corp, b)
      return { x: a.left + w / 2 + 6, y: (a.bottom + b.top) / 2, w, list, rows, rowHeight, height }
    }
  }
  const x = list ? clamp(end.x - w / 2 - 54, area.left + w / 2 + 6, area.right - w / 2 - 6) : midX(area)
  const y = clamp(list ? end.y : end.y - 80 - height / 2, area.top + height / 2, bottom - height / 2)
  // Only one row fits here. Let a long localized title use its full width.
  return { x, y, w, list: list || (short && w < 350), rows, rowHeight, height }
}

export function recapLosses(
  batch: CardFlight, { side, mat, end, art }: Scene, table: Element, losses: CardLoss[], start: number, still = false,
) {
  const bounds = new Map<Element, DOMRect>()
  const area = recapArea(table, side, mat, end, losses.length, bounds)
  if (!area) return
  const { x, y, w, rows, list, rowHeight, height } = area
  // Prefer one group. Each page shares a visibility label, never applying
  // a private label to a public card. Bound work even for imported files.
  const capacity = rows * (list ? 1 : 2)
  // A rapid series of damage hits can overlap earlier receipts. Keep
  // the newest losses in that case. The live region retains every name.
  const first = side === 'runner' ? Math.max(0, losses.length - 12) : 0
  const limit = Math.min(first + 12, losses.length)
  for (let i = first; i < limit;) {
    let endIndex = i + 1
    while (endIndex < Math.min(limit, i + capacity) &&
      losses[endIndex].facedown === losses[i].facedown) endIndex++
    const receipt = part(batch.layer, 'lossRecap', x, y)
    receipt.style.width = w + 'px'
    receipt.style.setProperty('--row', rowHeight + 'px')
    receipt.dataset.layout = list ? 'list' : 'tiles'
    if (w < 280 || rowHeight < 48) receipt.dataset.compact = ''
    const count = !i && endIndex === losses.length ? ' +' + losses.length :
      ' · ' + (i + 1) + (i + 1 < endIndex ? '–' + endIndex : '') + '/' + losses.length
    receipt.dataset.private = String(losses[i].facedown)
    heading(receipt, side, losses[i], count)
    const rowsEl = block(receipt, 'lossRows')
    for (const loss of losses.slice(i, endIndex)) {
      const row = block(rowsEl, 'lossRow')
      const thumb = block(row, 'lossThumb')
      if (cards[loss.id].type === 'ice') thumb.dataset.ice = ''
      thumb.append(previousFace(side, { id: loss.id, uid: '' }, art))
      caption(row, loss, true)
    }
    const span = hold(1600 + 270 * (endIndex - i))
    if (still) batch.fx(receipt, [{ opacity: 1 }, { opacity: 1 }], span, start)
    // Move the page as a unit. Leave its centering translate intact.
    else batch.fx(receipt, [
      { opacity: 0, transform: 'translateY(5px)', easing: 'ease-out' },
      { opacity: 1, transform: 'none', offset: .09 },
      { opacity: 1, transform: 'none', offset: .93, easing: 'ease-in' },
      { opacity: 0, transform: 'translateY(-3px)' },
    ], span, start)
    start += span
    i = endIndex
  }
  return { bounds, fit() {
    // The mounted print and fallback fonts determine actual line breaks.
    // Measure pages together, then compact only those with oversized names.
    const pages = [...batch.layer.querySelectorAll<HTMLElement>('.lossRecap')]
    for (const page of pages.filter(p => p.offsetHeight > height)) page.dataset.tight = ''
  } }
}

// A confirmed loss stays readable through automatic moves. User input
// finishes the cut, while reduced motion dismisses the stationary recap.
// Only a live receipt needs these geometry checks on the next decision.
export function readLosses({ layer, moves }: CardFlight, arena: Element, mat: DOMRect, anchors: Element[],
  { recap, still, titles }: { recap?: ReturnType<typeof recapLosses>; still?: boolean; titles?: HTMLElement }) {
  const bounds = recap?.bounds ?? new Map<Element, DOMRect>()
  anchors.push(...bounds.keys())
  bounds.set(arena, mat)
  if (!still) startTogether(moves)
  // The live region still announces the names. Restore its text fallback
  // even if a resize, input or modal cuts the artwork short.
  if (titles) titles.dataset.illustrated = ''
  const stop = trackFlight(moves, () => {
    layer.remove()
    if (titles) delete titles.dataset.illustrated
  }, anchors, { input: still ? undefined : 'finish' })
  recap?.fit()
  stop.advance = () => {
    if (!layer.isConnected) return false
    for (const [el, box] of bounds) {
      const now = el.getBoundingClientRect()
      if (Math.abs(box.top - now.top) >= 1 || Math.abs(box.left - now.left) >= 1 ||
        Math.abs(box.width - now.width) >= 1 || Math.abs(box.height - now.height) >= 1) return false
    }
    return true
  }
  return stop
}
