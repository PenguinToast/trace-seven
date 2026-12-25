import { msg } from '../../engine/messages.ts'
import type { Action, BoardEvent, Face, View } from '../../types.ts'
import type { Artwork } from '../cards/artwork.ts'
import { accessPick, asideBatch, asideReturns } from './asideAccess.ts'
import { cardFlight, pose, type CardFlight } from './cardFlight.ts'
import type { HandSlot } from './handOrigins.ts'
import { midX, midY, previousFace, visibleBox } from './motionElements.ts'
import { afterBoardScroll, appendEffect, startTogether, trackFlight, type FlightStop } from './motionLifecycle.ts'
import { motionText } from './motionText.ts'
import { pileAnchor, pileDestination } from './pileAnchor.ts'
import './asideMotion.css'

type Slot = Pick<HandSlot, 'box' | 'width' | 'angle'>
const size = (box: DOMRect) => Math.min(box.width, box.height * 5 / 7)
const clamp = (n: number, low: number, high: number) => Math.max(low, Math.min(n, high))

function tiles(table: HTMLElement, view: View) {
  const list = table.querySelector('dialog[open] .pickList')
  if (!list || list.querySelector('.pickReveal')) return []
  const grid = list.getBoundingClientRect()
  const actions = new Map(view.actions.filter(accessPick).map(a => [a.key, a]))
  return [...list.querySelectorAll<HTMLElement>('.pickCard[data-action]')].flatMap(button => {
    const action = actions.get(button.dataset.action!)
    const image = button.querySelector<HTMLImageElement>('img')
    const box = visibleBox(button)
    if (!box || !image || !action?.id || midY(box) < grid.top || midY(box) > grid.bottom ||
        midX(box) < grid.left || midX(box) > grid.right) return []
    return [{ button, action, box, grid, image }]
  })
}

function print(f: CardFlight, front: HTMLElement, uid: string) {
  const piece = document.createElement('div')
  piece.className = 'asideFlight'
  piece.dataset.uid = uid
  const turn = document.createElement('div')
  turn.append(front, previousFace('corp'))
  piece.append(turn)
  f.layer.append(piece)
  return { piece, turn }
}

function caption(f: CardFlight, count?: number) {
  const label = document.createElement('span')
  label.className = 'asideCaption'
  label.textContent = motionText(count ? msg('{0} +{1}', msg('R&D'), count) : msg('R&D'))
  f.layer.append(label)
  return label
}

const back = { transform: 'rotateY(-180deg)' }
const edge = { transform: 'rotateX(10deg) rotateY(-90deg)' }
const face = { transform: 'rotateY(0deg)' }

// A press on a still-hidden pick turns the batch over, without spending
// a click. Inspection, visible picks and navigation always work at once.
function dealInputs(unseen: Map<Element, Animation>, stop: () => void, signal: AbortSignal) {
  function press(e: Event) {
    const target = (e.target as Element).closest?.('.pickCard')
    const inspect = e instanceof MouseEvent && (e.button !== 0 || e.shiftKey || e.ctrlKey)
    if (target && !inspect && unseen.get(target)?.playState === 'running') {
      if (e.type === 'pointerdown') {
        const pair = new AbortController()
        const options = { capture: true, signal: pair.signal }
        target.addEventListener('click', click => {
          if ((click as MouseEvent).detail) click.stopImmediatePropagation()
          pair.abort()
        }, options)
        target.addEventListener('pointerdown', down => { if (down !== e) pair.abort() }, options)
      } else {
        e.preventDefault()
        e.stopImmediatePropagation()
      }
    }
    stop()
  }
  for (const name of ['pointerdown', 'click'])
    window.addEventListener(name, press, { signal, capture: true })
  // Slot shortcuts dispatch a click from the chooser's key handler. Let
  // that click identify its own target before revealing any unseen picks.
  window.addEventListener('keydown', e => {
    if (!e.defaultPrevented && (e.key === 'Enter' || e.key === ' ')) press(e)
    else stop()
  }, { signal })
}

function deal(table: HTMLElement, view: View, ids: readonly string[]) {
  const rows = tiles(table, view)
  if (!rows.length || rows.some(t => !ids.includes(t.action.id!))) return
  const dialog = rows[0].button.closest('dialog')!
  const { grid } = rows[0]
  const portrait = grid.top - dialog.getBoundingClientRect().top > 110
  const w = clamp(grid.width * .115, 33, 61)
  const x = Math.min(innerWidth - w, grid.right + w * (portrait ? -.73 : .58))
  const y = portrait ? grid.top - w : grid.bottom - w
  const rd = pileAnchor(table, 'corp', 'deck')
  const sx = rd ? midX(rd.box) : x, sy = rd ? midY(rd.box) : y
  const f = cardFlight('asideDeal')
  const unseen = new Map<Element, Animation>()
  const inputs = new AbortController()
  const gap = Math.min(57, 374 / Math.max(1, rows.length - 1))
  const lift = 106, travel = 236, last = lift + (rows.length - 1) * gap
  for (const [i, { button, action, box, image }] of rows.entries()) {
    const front = new Image()
    front.src = image.src
    const { piece, turn } = print(f, front, action.card ?? action.key)
    piece.style.zIndex = String(rows.length - i)
    const dx = midX(box), dy = midY(box), scale = size(box) / 100
    const launch = lift + i * gap, span = launch + travel
    const packet = pose(x + i * .54, y + i * .7, 5, w / 100)
    f.fx(piece, [pose(sx, sy, 5, w / 140, 0),
      { ...packet, offset: lift / span }, { ...packet, offset: launch / span, easing: 'ease-in' },
      { ...pose((x + dx) / 2, (y + dy) / 2 - 16 * scale, -9, w / 200 + scale * .59),
        offset: (launch + travel * .42) / span, easing: 'ease-out' },
      { ...pose(dx, dy, 0, scale), offset: (launch + travel * .8) / span },
      pose(dx, dy, 0, scale, 0)], span)
    const turnTime = travel * .7
    unseen.set(button, f.fx(turn, [back, edge, face], turnTime, launch, 'ease-in-out'))
    for (const content of button.children)
      f.fx(content, [{ opacity: 0 }, { opacity: 1 }], travel - turnTime, launch + turnTime)
  }
  const label = caption(f)
  label.style.zIndex = String(rows.length + 1)
  f.fx(label, [pose(sx, sy, 0, 1, 0), { ...pose(x, y, 0, 1), offset: lift / (last + 56) },
    { ...pose(x, y, 0, 1), offset: last / (last + 56) }, pose(x, y, 0, 1, 0)], last + 56)
  dialog.append(f.layer)
  startTogether(f.moves)
  const stop = trackFlight(f.moves, () => { inputs.abort(); f.layer.remove() },
    [rows[0].button], { input: 'keep' })
  dealInputs(unseen, stop, inputs.signal)
  return stop
}

function gather(table: HTMLElement, faces: Face[], slots: Map<string, Slot>, fallback: DOMRect | undefined,
  art: Artwork, wait: number) {
  return afterBoardScroll(table, () => {
    const arena = table.querySelector('.arena')!
    const mat = arena.getBoundingClientRect()
    const deck = pileDestination(table, 'corp', mat, 'deck')
    const w = clamp(mat.width * .15, 39, 64)
    const x = clamp(deck.x - mat.width * .13, mat.left + 1.4 * w, mat.right - 1.4 * w)
    const y = clamp(deck.y + 1.2 * w, mat.top + .81 * w, mat.bottom - .81 * w)
    const f = cardFlight('asideGather', { wait })
    // The desk may have moved up or to the side since the last access.
    f.layer.style.clipPath = 'inset(0 ' + (innerWidth - mat.right) + 'px ' +
      (innerHeight - mat.bottom) + 'px ' + mat.left + 'px)'
    faces.forEach((card, i) => {
      const { piece, turn } = print(f, previousFace('corp', card, art), card.uid)
      const rank = faces.length < 2 ? 0 : i * 2 / (faces.length - 1) - 1
      const slot = slots.get(card.uid), origin = slot?.box ?? fallback
      const px = x + rank * w * .73, py = y + w * .085 * rank * rank
      const shift = Math.min(36, i * 5), time = 344 + shift
      f.fx(piece, [pose(origin ? midX(origin) : px, origin ? midY(origin) : py,
        slot?.angle ?? 0, (slot?.width ?? w * .6) / 100, slot && !wait ? 1 : 0),
        { ...pose(px, py, rank * 16, w / 100), offset: (125 + shift) / time, easing: 'ease-in-out' },
        { ...pose(deck.x, deck.y, 0, w / 168), offset: .9 },
        pose(deck.x, deck.y, 0, w / 185, 0)], time)
      f.fx(turn, [face, edge, back], 143, 138 + shift, 'ease-in-out')
    })
    const label = caption(f, faces.length)
    label.style.left = deck.x + 'px'
    label.style.top = Math.max(14, deck.y - w * .86) + 'px'
    f.fx(label, [{ opacity: 0 }, { opacity: 1, offset: .25 }, { opacity: 1, offset: .75 }, { opacity: 0 }], 302, 130)
    appendEffect(table, f.layer)
    startTogether(f.moves)
    return trackFlight(f.moves, () => f.layer.remove(), [deck.el ?? arena])
  }, { cancelOnReframe: true })
}

export class AsideMotion {
  private selected?: { id: string; uid?: string; box: DOMRect }
  private pile?: DOMRect
  private slots = new Map<string, Slot>()

  clear() {
    this.pile = this.selected = undefined
    this.slots.clear()
  }

  // The chooser is unmounted before the confirmed access arrives.
  remember(table: HTMLElement, view: View, action?: Action) {
    this.clear()
    if (!asideBatch(view)) return
    this.pile = pileAnchor(table, 'corp', 'aside')?.box
    for (const t of tiles(table, view)) {
      if (t.action.card) this.slots.set(t.action.card, { box: t.box, width: size(t.box), angle: 0 })
      if (t.action.key === action?.key) this.selected = { id: t.action.id!, uid: t.action.card, box: t.box }
    }
  }

  origin(view: View) {
    if (view.focus?.otherZone !== 'aside') return
    const { selected } = this
    const box = selected && selected.id === view.focus.id && (!selected.uid || selected.uid === view.focus.uid)
      ? selected.box : undefined
    const known = !!box || asideBatch(view)?.event.ids?.length !== 1
    return { known, box: box ?? (known ? this.pile : undefined) }
  }

  advance(table: HTMLElement, before: View, view: View, events: readonly BoardEvent[], art: Artwork,
    outgoing?: HandSlot): { stop?: FlightStop; delay?: number } | undefined {
    if (!events.length || (!before.corp.other.length && !view.corp.other.length)) return
    const batch = asideBatch(view)
    if (batch && events.includes(batch.event)) {
      this.clear()
      if (batch.full && view.phase === 'choice') return { stop: deal(table, view, batch.event.ids!) }
    }
    if (batch) return
    const returned = asideReturns(before, view, events)
    const slots = new Map(this.slots), pile = this.pile
    this.clear()
    if (!returned) return
    if (outgoing && before.focus?.otherZone === 'aside') slots.set(before.focus.uid, outgoing)
    const wait = events.some(e => e.kind === 'steal') ? 455 : events.some(e => e.kind === 'trash') ? 150 : 0
    return { stop: gather(table, returned.faces, slots, pile, art, wait), delay: wait + 366 }
  }
}
