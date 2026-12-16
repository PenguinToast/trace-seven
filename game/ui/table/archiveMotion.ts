import { cards } from '../../catalog.ts'
import { msg } from '../../engine/messages.ts'
import { duration } from '../animationSpeed.ts'
import type { Artwork } from '../cards/artwork.ts'
import { typeLabel } from '../cards/labels.ts'
import { archiveVisibility, type ArchiveLoss } from './archiveLoss.ts'
import { type CardFlight, pose } from './cardFlight.ts'
import { part } from './handPickup.ts'
import { midX, midY, previousFace } from './motionElements.ts'
import { startTogether, trackFlight } from './motionLifecycle.ts'
import { motionCard, motionText } from './motionText.ts'
import { sever } from './trashCut.ts'
import './archiveMotion.css'

type Spot = { x: number; y: number }
const clamp = (n: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, n))
// Keep the title readable at Quick without stretching the pause at Relaxed.
// A fast-forwarded replay can still shorten the whole sequence.
const hold = (ms: number) => ms / Math.max(1, duration(1))

function block(parent: HTMLElement, name: string, text?: string) {
  const node = document.createElement('div')
  node.className = name
  if (text) node.textContent = text
  parent.append(node)
  return node
}

function heading(parent: HTMLElement, loss: ArchiveLoss, count = '') {
  parent.dataset.private = String(loss.facedown)
  const header = block(parent, 'archiveRoute')
  const path = block(header, 'archivePath', motionText(msg('R&D')))
  path.append(document.createElement('span'), motionText(msg('Archives')) + count)
  block(header, 'archiveVisibility', motionText(archiveVisibility(loss.facedown)))
  return header
}

function caption(parent: HTMLElement, { id }: ArchiveLoss, recap = false) {
  const c = cards[id]
  const label = block(parent, 'archiveTitle', motionCard(c))
  if (c.type === 'agenda' && c.points != null)
    block(label, 'archivePoints', motionText(msg(c.points === 1 ? '{0} point' : '{0} points', c.points)))
  else if (recap)
    block(label, 'archiveKind', typeLabel(c.type, key => motionText(msg(key))))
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

export function revealArchive(
  batch: CardFlight, mat: DOMRect, source: Spot, end: Spot,
  loss: ArchiveLoss, art: Artwork, start: number,
) {
  const { layer, fx } = batch
  const area = stage(mat)
  const gap = area.height < 242 ? 44 : 54
  const height = Math.min(236, area.height - 2 * gap, (area.width - 20) * 1.4)
  const width = height / 1.4
  const x = midX(area), y = clamp(end.y - height / 2 - 60, area.top + height / 2 + gap, midY(area))
  const box = new DOMRect(x - width / 2, y - height / 2, width, height)
  const lift = 230, close = loss.facedown ? 145 : 0, read = lift + hold(1280) + close
  const tint = part(layer, 'archiveTint', area.x, area.y)
  Object.assign(tint.style, { width: area.width + 'px', height: area.height + 'px' })
  fade(batch, tint, start, read + 240)

  const scene = part(layer, 'archiveReveal', box.x, box.y)
  Object.assign(scene.style, { width: width + 'px', height: height + 'px' })
  scene.style.setProperty('--room', (area.width - 8) + 'px')
  fade(batch, heading(scene, loss), start + 50, read + 55)
  const piece = block(scene, 'archiveCard')
  const sheet = block(piece, 'revealSheet')
  const back = previousFace('corp')
  const face = previousFace('corp', { id: loss.id, uid: '' }, art)
  sheet.append(back, face)
  fx(piece, [
    { ...pose(source.x - x, source.y - y, -8, .22, 0), easing: 'cubic-bezier(.2,.7,.3,1)' },
    { opacity: 1, offset: 55 / read }, { ...pose(0, 0, 0, 1), offset: lift / read },
    { opacity: 1, offset: 1 }, { opacity: 0, offset: 1 },
  ], read, start)
  const up = { transform: 'rotateY(-180deg)' }, down = { transform: 'rotateY(0deg)' }
  fx(sheet, [
    down, { ...down, offset: 55 / read, easing: 'ease-in-out' }, { ...up, offset: lift / read },
    { ...up, offset: 1 - close / read, easing: 'ease-in-out' }, loss.facedown ? down : up,
  ], read, start)
  fade(batch, caption(scene, loss), start + 135, read - 95)

  // The cut masks normally paint from the first frame. Switch from the
  // whole card to both halves together, only after the final turn.
  const cut = part(layer, 'archiveCut', 0, 0)
  fx(cut, [{ opacity: 0 }, { opacity: 1 }], read, start, 'steps(1, end)')
  const image = (loss.facedown ? back : face).cloneNode(true) as HTMLElement
  return sever({ ...batch, layer: cut }, box, end, image, 'corp', start + read, false)
}

// When there's empty space between the task and tools on a short landscape
// phone, use it. A tall prompt, log or replay falls back to the mat.
function recapArea(table: Element, mat: DOMRect, end: Spot, n: number, bounds: Map<Element, DOMRect>) {
  if (mat.height < 390 && innerWidth > innerHeight) {
    const task = table.querySelector('.desk > .task:not([hidden])')
    const controls = task?.nextElementSibling
    if (task && controls?.matches('.tools:not([hidden])')) {
      const a = task.getBoundingClientRect(), b = controls.getBoundingClientRect()
      const room = b.top - a.bottom - 8
      if (a.left >= mat.right && a.width >= 174 && room >= 42 + Math.min(n, 4) * 29) {
        bounds.set(task, a)
        bounds.set(controls, b)
        return { x: midX(a), y: (a.bottom + b.top) / 2, w: a.width, rows: 4, list: true, height: room,
          rowHeight: Math.min(50, Math.floor((room - 42) / Math.min(n, 4))) }
      }
    }
  }
  const area = stage(mat)
  // Closing a sabotage can still be panning to the bottom of the hand.
  // Reserve its full height even if only part of the fan is visible now.
  const fan = table.querySelector<HTMLElement>('.arena .hand')?.offsetHeight ?? 0
  const bottom = area.bottom - fan
  const available = bottom - area.top
  const list = area.width >= 700 && available >= 60 + 56 * Math.min(n, 6)
  const compact = !list && available < 172
  const w = Math.min(list ? 310 : compact ? 508 : 414, area.width - 8)
  const rowHeight = compact ? 43 : list || mat.height < 390 ? 56 : 65
  const head = compact ? 48 : 60
  const rows = Math.max(1, Math.min(list ? 6 : 3, Math.floor((available - head) / rowHeight)))
  const height = head + Math.min(rows, list ? n : Math.ceil(n / 2)) * rowHeight
  // Beside Archives on desktop when both player panels leave space.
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
  return { x, y, w, list, rows, rowHeight, height }
}

export function recapArchive(
  batch: CardFlight, table: Element, mat: DOMRect, end: Spot,
  losses: ArchiveLoss[], art: Artwork, start: number, still = false,
) {
  const bounds = new Map<Element, DOMRect>()
  const { x, y, w, rows, list, rowHeight, height } = recapArea(table, mat, end, losses.length, bounds)
  // Prefer one group. Each page shares a visibility label, never applying
  // a private label to a public card. Bound work even for imported files.
  const capacity = rows * (list ? 1 : 2)
  for (let i = 0; i < Math.min(12, losses.length);) {
    let endIndex = i + 1
    while (endIndex < Math.min(losses.length, i + capacity, 12) &&
      losses[endIndex].facedown === losses[i].facedown) endIndex++
    const receipt = part(batch.layer, 'archiveRecap', x, y)
    receipt.style.width = w + 'px'
    receipt.style.setProperty('--row', rowHeight + 'px')
    receipt.dataset.layout = list ? 'list' : 'tiles'
    if (w < 280 || rowHeight < 48) receipt.dataset.compact = ''
    const count = !i && endIndex === losses.length ? ' +' + losses.length :
      ' · ' + (i + 1) + (i + 1 < endIndex ? '–' + endIndex : '') + '/' + losses.length
    heading(receipt, losses[i], count)
    const rowsEl = block(receipt, 'archiveRows')
    for (const loss of losses.slice(i, endIndex)) {
      const row = block(rowsEl, 'archiveRow')
      const thumb = block(row, 'archiveThumb')
      if (cards[loss.id].type === 'ice') thumb.dataset.ice = ''
      thumb.append(previousFace('corp', { id: loss.id, uid: '' }, art))
      caption(row, loss, true)
    }
    const span = hold(1600 + 270 * (endIndex - i))
    if (still) batch.fx(receipt, [{ opacity: 1 }, { opacity: 1 }], span, start)
    else fade(batch, receipt, start, span)
    start += span
    i = endIndex
  }
  return { bounds, fit() {
    // The mounted print and fallback fonts determine actual line breaks.
    // Measure pages together, then compact only those with oversized names.
    const pages = [...batch.layer.querySelectorAll<HTMLElement>('.archiveRecap')]
    for (const page of pages.filter(p => p.offsetHeight > height)) page.dataset.tight = ''
  } }
}

// A confirmed loss stays readable through automatic moves. User input
// finishes the cut, while reduced motion dismisses the stationary recap.
// Only a live receipt needs these geometry checks on the next decision.
export function readArchive({ layer, moves }: CardFlight, arena: Element, mat: DOMRect, anchors: Element[],
  recap?: ReturnType<typeof recapArchive>, still = false) {
  const bounds = recap?.bounds ?? new Map<Element, DOMRect>()
  anchors.push(...bounds.keys())
  bounds.set(arena, mat)
  if (!still) startTogether(moves)
  const stop = trackFlight(moves, () => layer.remove(), anchors, { input: still ? undefined : 'finish' })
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
