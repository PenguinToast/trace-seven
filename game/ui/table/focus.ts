import type { Side } from '../../types.ts'
import { settledCenter } from './glide.ts'

export const discardButton = (s: Side) =>
  // Keep the dialog's opener focused when the board highlights a pile choice.
  document.querySelector<HTMLElement>('[data-pile-cue="' + s + '"]:focus') ||
  document.querySelector<HTMLElement>('.sitename[data-discard="' + s + '"]') ||
  document.querySelector<HTMLElement>('.zones [data-discard="' + s + '"]')

export const runTarget = () =>
  document.querySelector<HTMLElement>('.icebank .encounter') ??
  document.querySelector<HTMLElement>('[data-run-ice=current] .face') ??
  document.querySelector<HTMLElement>('.site[data-replacement="breach"] .roots') ??
  document.querySelector<HTMLElement>('.site.invasion .roots')

// Measure the settled fan. Hover and deal animations can extend scrollWidth.
export function handEdges(row: HTMLElement, fan: HTMLElement) {
  const end = fan.offsetWidth - row.clientWidth
  return { left: end > 1 && row.scrollLeft > 1, right: end > 1 && row.scrollLeft < end - 1 }
}

export const handInset = (row: HTMLElement) => parseFloat(getComputedStyle(row).scrollPaddingInlineStart) || 0

const rowInset = 6

function visibleHand(row: HTMLElement, fan: HTMLElement, bounds: DOMRect) {
  // The paging arrows may still be catching up with a resize.
  const edges = handEdges(row, fan)
  const inset = handInset(row)
  return {
    left: bounds.left + (edges.left ? inset : 0),
    right: bounds.right - (edges.right ? inset : 0),
  }
}

// Keep the player's place in a wide hand if an eligible copy is already
// there. Otherwise reveal the first legal card, even beyond the arrows.
export function handChoiceTarget(table: HTMLElement) {
  const choices = table.querySelectorAll<HTMLElement>('.hand [data-hand-choice]')
  if (choices.length < 2) return choices[0]
  const row = choices[0].closest<HTMLElement>('.hand')!
  const fan = choices[0].closest('.cardWrap')!.parentElement!
  const { left, right } = visibleHand(row, fan, row.getBoundingClientRect())
  for (const card of choices) {
    const tile = card.closest('.cardWrap')!.getBoundingClientRect()
    if (tile.left >= left && tile.right <= right) return card
  }
  return choices[0]
}

// Keep a deliberate pan to a remote when a card lights up several servers.
// Keyboard navigation starts at the first legal destination as usual.
export function serverChoice(row: HTMLElement | null, keyboard: boolean) {
  if (!row) return
  const choices = row.querySelectorAll<HTMLElement>('.site:not(:has([data-root-host])) [data-action].sitename, [data-root-host] .face, .siteRun, .addSite')
  if (!keyboard && row.scrollLeft > 0) {
    const bounds = row.getBoundingClientRect()
    for (const choice of choices) {
      const site = choice.closest('.site')!.getBoundingClientRect()
      if (site.left >= bounds.left + rowInset && site.right <= bounds.right - rowInset) return choice
    }
  }
  return choices[0]
}

export function reveal(button: HTMLElement, localOnly = false) {
  const row = button.closest<HTMLElement>('.hand, .rig, .serverrow')
  if (!row) {
    if (!localOnly) button.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    return
  }
  // Use the wrapper for hand cards, whose faces tilt and slide as they enter.
  const site = button.closest<HTMLElement>('.site')
  const tile = site && site.offsetWidth + 12 <= row.clientWidth ? site : button.closest('.cardWrap, .site')!
  const bounds = row.getBoundingClientRect()
  const rect = tile.getBoundingClientRect()
  const hand = row.matches('.hand')
  const { left, right } = hand ? visibleHand(row, tile.parentElement!, bounds)
    : { left: bounds.left + rowInset, right: bounds.right - rowInset }
  // A decision may arrive while the hand is still moving. Aim for its
  // landing spot, clear of the prompt.
  if (hand && button.matches('[data-guide], [data-hand-choice]')) {
    const shift = settledCenter(row, bounds).y - (bounds.top + bounds.height / 2)
    bounds.y += shift
    rect.y += shift
  }
  if (rect.left < left || rect.right > right)
    row.scrollLeft += rect.left - bounds.left - (row.clientWidth - rect.width) / 2
  if (row.matches('.serverrow')) {
    // Keep the target clear of the server name, pinned at the Corp end.
    const area = button.closest('.icebank > div, .roots, .siteVerb')
    if (area && row.scrollHeight > row.clientHeight) {
      const style = getComputedStyle(row)
      const top = bounds.top + (parseFloat(style.scrollPaddingTop) || 0)
      const bottom = bounds.bottom - (parseFloat(style.scrollPaddingBottom) || 0)
      const r = area.getBoundingClientRect()
      if (r.top < top || r.bottom > bottom)
        row.scrollTop += r.top - top - Math.max(6, (bottom - top - r.height) / 2)
    }
  }
  // A docked fan pans horizontally but never scrolls the board above it.
  if (hand && getComputedStyle(row).position === 'absolute') return
  const arena = row.closest<HTMLElement>('.arena')!
  const scroller = getComputedStyle(arena).overflowY === 'auto'
  const { top: ceiling, bottom: floor } = scroller
    ? arena.getBoundingClientRect()
    : { top: 0, bottom: innerHeight }
  // The action tab faces the Runner and the mark faces the Corp.
  // Anchor to the row so neither clips as the last install settles.
  const rowFits = bounds.height <= floor - ceiling
  if (scroller && !rowFits &&
      (button.matches('.siteVerb, .markFlag, .sitename[data-guide]') || button.matches('[data-replacement] > .roots'))) {
    const corp = !!arena.closest('.table.corp')
    const alignTop = button.matches('.siteVerb') ? corp : !corp
    arena.scrollTop += alignTop ? bounds.top - ceiling : bounds.bottom - floor
    return
  }
  // A selected hand card lifts above its neighbors. Keep the rest of
  // the fan in view too when there is room for the whole row.
  const r = rowFits && row.matches('.serverrow, .hand')
    ? bounds
    : row.matches('.serverrow') ? button.getBoundingClientRect() : rect
  // A hosted install lands on the exposed strip above its host.
  const top = Math.max(bounds.top, button.matches('.rig .hostTab') ? button.getBoundingClientRect().top - 5 : r.top - 12)
  const bottom = Math.min(bounds.bottom, r.bottom + 8)
  if (top < ceiling || bottom > floor) {
    const delta = Math.min(top - ceiling, bottom > floor ? bottom - floor : 0)
    if (scroller) arena.scrollTop += delta
    else if (!localOnly) window.scrollBy(0, delta)
  }
}

export const focusTarget = (button?: HTMLElement | null) => {
  if (button) {
    reveal(button)
    button.focus({ preventScroll: true })
  }
}

// Rotation can move the only legal lesson target outside either scroll
// area. Recover the relevant part of the mat without changing focus or
// any pending selection.
export function reframeBoard() {
  const table = document.querySelector<HTMLElement>('.table')
  if (!table || table.querySelector('.arena[inert]')) return
  const dialog = document.querySelector('dialog[open]')
  if (dialog) {
    // The Field guide can stay open through rotation, and Rewind can
    // restore a guided move before its confirmation dialog closes.
    if (table.hasAttribute('data-lesson') || table.querySelector('[data-hand-choice]'))
      dialog.addEventListener('close', reframeBoard, { once: true })
    return
  }
  pan?.stop()
  frameDecision(table, table.querySelector<HTMLElement>('button[data-guide], button[data-hint]') ?? handChoiceTarget(table))
}

function frameDecision(table: HTMLElement, mark: HTMLElement | null) {
  if (table.matches('.guided')) {
    // Keep the attacked server in view where possible. On a tight mat
    // the actual control (e.g. a breaker in the rig) takes precedence.
    const ice = runTarget()
    if (mark && ice) reveal(ice)
  }
  const tray = table.querySelector('.discardHand') ??
    (table.dataset.phase === 'mulligan' || table.dataset.topic === 'hand' ? table.querySelector('.hand') : null)
  tray?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
  if (mark) reveal(mark)
  else if (!tray) {
    const target = runTarget() ?? table.querySelector<HTMLElement>('.site.target .sitename[data-action], .site.target .siteRun, .addSite') ??
      table.querySelector<HTMLElement>('.hand .picked .face')
    if (target) reveal(target)
  }
}

// Pan the real scrollports together so hit testing stays with the cards.
// The next step retargets from the current frame. Manual input always wins.
let pan: { stop: () => void; destination: ReturnType<typeof scrollPorts> } | undefined
export const boardPanning = () => !!pan
export const stopPan = () => pan?.stop()

// A decision can shrink the mat during a pan. The hand's glide still
// extends scrollHeight. Aim at the new layout edge so the browser won't
// keep clamping scrollTop after the pan and cancel the next card flight.
export function clampPan(arena: HTMLElement, bottom: number) {
  const target = pan?.destination.find(p => p.el === arena)
  if (target) target.y = Math.min(target.y, bottom)
}

// Replays have no next action to focus. Only pan if the event's actual
// card or server is out of sight, and never move the page or transport.
export function followReplay(target: HTMLElement, speed: number) {
  const table = target.closest<HTMLElement>('.table')!
  const tile = target.getBoundingClientRect()
  const x = tile.left + tile.width / 2, y = tile.top + tile.height / 2
  const ports = [target.closest('.rig, .serverrow'), target.closest('.arena')]
  if (ports.every(port => {
    const r = port?.getBoundingClientRect()
    return !r || (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom)
  })) return
  panBoard(table, () => reveal(target, true), speed)
}

// Live play follows the entire actionable target. Keep keyboard navigation
// immediate, but ease automatic reframing inside the board scrollports.
export function followPlay(button: HTMLElement) {
  const table = button.closest<HTMLElement>('.table')!
  panBoard(table, () => reveal(button))
}

export function followLesson(button: HTMLElement) {
  const table = button.closest<HTMLElement>('.table')!
  panBoard(table, () => frameDecision(table, button))
}

// A reference can point away from the next action. Pan without moving
// keyboard focus, and remember the previous framing for dismissal.
export function peekBoard(button: HTMLElement) {
  const table = button.closest<HTMLElement>('.table')!
  const restore = rememberBoard(table)
  panBoard(table, () => reveal(button))
  return restore
}

export function rememberBoard(table: HTMLElement) {
  // Moving quickly between names may interrupt the return glide.
  // Remember its destination, never a frame halfway back.
  const ports = pan?.destination ?? scrollPorts(table)
  return () => panBoard(table, () => {
    for (const { el, x, y } of ports) el.scrollTo(x, y)
  })
}

function scrollPorts(table: HTMLElement) {
  return [...table.querySelectorAll<HTMLElement>('.arena, .serverrow, .hand, .rig')]
    .map(el => ({ el, x: el.scrollLeft, y: el.scrollTop }))
}

function panBoard(table: HTMLElement, position: () => void, speed = 1) {
  pan?.stop()
  if (table.closest('.still')) return position()
  const ports = scrollPorts(table)
  // Measure the clamped destination with sticky titles and nested rows in
  // their final positions. Restore the previous view before the first paint.
  position()
  const destination = ports.map(({ el }) => ({ el, x: el.scrollLeft, y: el.scrollTop }))
  const moves = ports.map((p, i) => ({ ...p, to: destination[i] }))
    .filter(p => Math.max(Math.abs(p.to.x - p.x), Math.abs(p.to.y - p.y)) > 4)
  if (!moves.length) return
  const place = (t: number) => {
    for (const { el, x, y, to } of moves) el.scrollTo(x + (to.x - x) * t, y + (to.y - y) * t)
  }
  place(0)
  const input = new AbortController()
  const stop = () => {
    input.abort()
    cancelAnimationFrame(frame)
    pan = undefined
  }
  pan = { stop, destination }
  for (const event of ['pointerdown', 'keydown', 'wheel', 'resize'])
    window.addEventListener(event, stop, { capture: true, passive: true, signal: input.signal })
  const start = performance.now()
  const ms = Math.min(260, 125 + Math.max(...moves.map(p => Math.hypot(p.to.x - p.x, p.to.y - p.y))) / 2) / speed
  function step() {
    if (!table.isConnected) return stop()
    const t = table.closest('.still') ? 1 : Math.min(1, (performance.now() - start) / ms)
    place(t * t * (3 - 2 * t))
    if (t === 1) stop()
    else frame = requestAnimationFrame(step)
  }
  let frame = requestAnimationFrame(step)
}
