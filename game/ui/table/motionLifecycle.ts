import { boardPanning } from './focus.ts'

// A single decision can launch several independent flights. Keep one set
// of listeners for the active batch, including the wait for a board pan.
type Stop = (event?: Event) => void
const watching = new Map<Stop, readonly Element[] | undefined>()
const inputs = ['pointerdown', 'keydown', 'resize', 'scroll']

function interrupt(event: Event) {
  const el = event.target
  for (const [stop, anchors] of watching) {
    // Preparing flights have no screen coordinates to invalidate yet.
    if (!anchors && (event.type === 'resize' || event.type === 'scroll')) continue
    if (event.type === 'scroll' && el instanceof Element) {
      // Auto-scrolling recent events can arrive a frame after a draw in
      // WebKit. Only interrupt a flight actually anchored inside that log.
      if (anchors?.length ? !anchors.some(a => el.contains(a)) : el.matches('.recentStream')) continue
    }
    stop(event)
  }
}

function watch(stop: Stop, anchors?: readonly Element[]) {
  if (!watching.size) for (const name of inputs) window.addEventListener(name, interrupt, true)
  watching.set(stop, anchors)
  return () => {
    if (!watching.delete(stop)) return false
    if (!watching.size) for (const name of inputs) window.removeEventListener(name, interrupt, true)
    return true
  }
}

type Target = HTMLElement | HTMLElement[]
type Start = () => Stop | undefined

// Hide only the destinations that a moving copy will replace. Most
// effects just need a stable anchor and shouldn't restyle the whole mat.
export function prepareFlight(target: Target, start: Start, ready?: () => boolean, hold?: HTMLElement) {
  return afterBoardScroll(target, start, { prepare: true, ready, hold })
}

// A new decision can shrink the mat or scroll a guided target into view.
// Wait for that scroll, but handle early input just as during flight.
export function afterBoardScroll(target: Target, start: Start, options: {
  prepare?: boolean; ready?: () => boolean; hold?: HTMLElement
} = {}) {
  const still = () => document.documentElement.classList.contains('still')
  if (still()) return
  const { prepare, ready, hold } = options
  const elements = Array.isArray(target) ? target : [target]
  if (prepare) for (const el of elements) el.dataset.preparing = ''
  if (hold) elements[0].closest('.table')?.append(hold)
  let clear: (() => void) | undefined
  const stopWaiting = watch(stop)
  function release() {
    if (!stopWaiting()) return
    cancelAnimationFrame(frame)
    hold?.remove()
    if (prepare) for (const el of elements) delete el.dataset.preparing
  }
  function stop() {
    release()
    clear?.()
    clear = undefined
  }
  const waiting = () => boardPanning() || ready && !ready()
  function settled() {
    if (waiting()) {
      frame = requestAnimationFrame(settled)
      return
    }
    frame = requestAnimationFrame(() => {
      if (waiting()) return settled()
      release()
      if (!still() && elements.every(el => el.isConnected)) clear = start()
    })
  }
  let frame = requestAnimationFrame(settled)
  return stop
}

// Staggered flights may have several destinations with different durations.
export function clearFlight(layer: Element | Element[], moves: Animation[], ...anchors: Element[]) {
  return trackFlight(moves, () => {
    if (Array.isArray(layer)) layer.forEach(node => node.remove())
    else layer.remove()
  }, anchors)
}

// Some sequences have a designated end cue (e.g. the face of a run
// event docking). Otherwise wait for the longest staggered animation.
export function trackFlight(moves: Animation[], remove: Stop, anchors: Element[], end?: Animation,
  keepInput?: (event: Event) => boolean) {
  let last = end
  let longest = -1
  for (const move of moves) {
    move.id = 'boardMotion'
    if (end) continue
    const time = Number(move.effect!.getComputedTiming().endTime)
    if (time >= longest) {
      longest = time
      last = move
    }
  }
  if (!last) {
    remove()
    return () => {}
  }
  return watchFlight(last, () => {
    for (const move of moves) move.cancel()
    remove()
  }, anchors, keepInput)
}

// Screen coordinates expire as soon as the layout or decision changes.
export function clearOnInteraction(last: Animation, remove: () => void, ...anchors: Element[]) {
  return watchFlight(last, remove, anchors)
}

function watchFlight(last: Animation, remove: Stop, anchors: Element[], keepInput?: (event: Event) => boolean) {
  const unwatch = watch(event => {
    if (!event || !keepInput?.(event)) clear()
  }, anchors)
  function clear() {
    if (!unwatch()) return
    last.removeEventListener('finish', clear)
    last.removeEventListener('cancel', clear)
    remove()
  }
  last.addEventListener('finish', clear)
  last.addEventListener('cancel', clear)
  return clear
}

export const playingBoardMotion = () => document.getAnimations().some(a => a.id === 'boardMotion' && a.playState === 'running')

// WebKit can skip the cancel event on overlapping ice when a replay
// seeks. The finished promise settles on both completion and cancellation.
export function onMotionEnd(move: Animation, clear: () => void) {
  void move.finished.then(clear, clear)
}

export function stopBoardAnimations() {
  for (const stop of watching.keys()) stop()
  // Stat flashes and memory ticks follow reduced motion and seeks,
  // but should never extend the wait for the next replay decision.
  for (const a of document.getAnimations()) if (a.id === 'boardMotion' || a.id === 'boardFeedback') a.cancel()
}
