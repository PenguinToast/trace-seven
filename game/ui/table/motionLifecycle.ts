import { boardPanning } from './focus.ts'

// Inserting or removing a direct sibling of the arena can make Chrome
// restyle the board. Share a parent with no layout box for these effects.
export function appendEffect(table: Element, layer: Element) {
  table.querySelector(':scope > .tableEffects')!.append(layer)
}

// Read with the takeoff rectangle so registering the overlay doesn't
// have to force layout on a board that's at its scroll origin.
export function measureFlightMat(arena: Element) {
  return { arena, box: arena.getBoundingClientRect(), scrolled: arena.scrollTop !== 0 || arena.scrollLeft !== 0 }
}
export type FlightMat = ReturnType<typeof measureFlightMat>
type Anchor = Element | FlightMat
const element = (anchor: Anchor) => anchor instanceof Element ? anchor : anchor.arena

// A single decision can launch several independent flights. Keep one set
// of listeners for the active batch, including the wait for a board pan.
type Stop = (event?: Event) => void
const watching = new Map<Stop, readonly Anchor[] | undefined>()
const inputs = ['pointerdown', 'keydown', 'resize', 'scroll']

function interrupt(event: Event) {
  const el = event.target
  for (const [stop, anchors] of watching) {
    // Local effects and pending flights have no viewport coordinates.
    if (!anchors && (event.type === 'resize' || event.type === 'scroll')) continue
    if (event.type === 'scroll' && el instanceof Element) {
      // Auto-scrolling recent events can arrive a frame after a draw in
      // WebKit. Only interrupt a flight actually anchored inside that log.
      if (anchors?.length ? !anchors.some(a => el.contains(element(a))) : el.matches('.recentStream')) continue
    }
    stop(event)
  }
}

function watch(stop: Stop, anchors?: readonly Anchor[]) {
  if (!watching.size) for (const name of inputs) window.addEventListener(name, interrupt, true)
  watching.set(stop, anchors)
  return () => {
    if (!watching.delete(stop)) return false
    if (!watching.size) for (const name of inputs) window.removeEventListener(name, interrupt, true)
    return true
  }
}

type Target = HTMLElement | HTMLElement[]
// Only advancing the current timeline can finish a confirmed departure.
// Seeking, replacing the board and geometry changes always invalidate it.
export type FlightStop = (() => void) & { advance?: () => boolean }

export function advanceFlight(stop?: FlightStop) {
  if (stop?.advance?.()) return true
  stop?.()
  return false
}
// Keep ownership of flights that are finishing across decisions so a
// rewind can still cancel them. A staged deal can itself be a member.
export function groupFlights(initial: (FlightStop | undefined)[] = []) {
  let active = initial.filter((fn): fn is FlightStop => !!fn)
  const stop = () => { for (const fn of active.splice(0)) fn() }
  stop.add = (fn?: FlightStop) => { if (fn) active.push(fn) }
  stop.advance = () => {
    active = active.filter(advanceFlight)
    return active.length > 0
  }
  return stop
}

type Start = () => FlightStop | undefined

// Hide only the destinations that a moving copy will replace. Most
// effects just need a stable anchor and shouldn't restyle the whole mat.
export function prepareFlight(target: Target, start: Start, ready?: () => boolean, hold?: HTMLElement) {
  return afterBoardScroll(target, start, { prepare: true, ready, hold })
}

// A new decision can shrink the mat or scroll a guided target into view.
// Wait for that scroll, but handle early input just as during flight.
export function afterBoardScroll(target: Target, start: Start, options: {
  prepare?: boolean; ready?: () => boolean; hold?: HTMLElement; receipt?: boolean; cancelOnReframe?: boolean
} = {}) {
  const still = () => document.documentElement.classList.contains('still')
  const stationary = still()
  if (stationary && !options.receipt) return
  const { prepare, ready, hold } = options
  const elements = Array.isArray(target) ? target : [target]
  if (prepare) for (const el of elements) el.dataset.preparing = ''
  const table = hold && elements[0].closest('.table')
  if (hold && table) appendEffect(table, hold)
  let clear: FlightStop | undefined
  const stopWaiting = watch(stop)
  // Optional cues can wait for automatic pans but yield to a new
  // viewport or manual wheel. Pointer and keyboard input already stop them.
  const reframe = options.cancelOnReframe ? new AbortController() : undefined
  if (reframe) for (const type of ['wheel', 'resize'])
    window.addEventListener(type, stop, { capture: true, passive: true, signal: reframe.signal })
  function release() {
    if (!stopWaiting()) return
    reframe?.abort()
    cancelAnimationFrame(frame)
    if (prepare) for (const el of elements) delete el.dataset.preparing
  }
  function stop() {
    release()
    hold?.remove()
    clear?.()
    clear = undefined
  }
  // An automatic reply can arrive before a confirmed receipt has even
  // been measured. Its owner still cancels it on a new prompt or loss.
  stop.advance = () => clear?.advance?.() ?? (!!options.receipt && watching.has(stop))
  const waiting = () => boardPanning() || ready && !ready()
  function settled() {
    if (waiting()) {
      frame = requestAnimationFrame(settled)
      return
    }
    frame = requestAnimationFrame(() => {
      if (waiting()) return settled()
      release()
      // The hold is outside board layout. Leave it in place through
      // the anchor reads so its removal paints with the new flight.
      try {
        if (still() === stationary && elements.every(el => el.isConnected)) clear = start()
      } finally { hold?.remove() }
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

// These cards have left play. A new decision can shorten their inert
// trip to the pile without cutting a card or its destination flash off.
export function finishDeparture(layer: Element, moves: Animation[], ...anchors: Anchor[]) {
  return trackFlight(moves, () => layer.remove(), anchors, { input: 'finish', advance: () => layer.isConnected })
}

// Both ends move with the same board element. A pan or keypress can't
// invalidate this geometry, but a seek or reduced motion still can.
export function trackLocalMotion(moves: Animation[], remove: () => void) {
  return trackFlight(moves, remove, undefined, { input: 'keep' })
}

// Layout and compositor animations can start a frame apart. Use this
// for overlapping surfaces that must stay aligned through a handoff.
export function startTogether(moves: Animation[]) {
  const start = document.timeline.currentTime
  if (start !== null) for (const move of moves) move.startTime = start
}

// Automatic moves can leave a readable receipt in place. A reframe
// invalidates its screen coordinates even if the same cards are present.
export function trackReceipt({ layer, moves }: { layer: Element; moves: Animation[] }, mat: FlightMat,
  { bounds, anchors, still, restore, control }: { bounds?: Map<Element, DOMRect>; anchors: Element[]; still?: boolean; restore?: () => void; control?: Element }) {
  if (!still) startTogether(moves)
  const stop = trackFlight(moves, () => {
    layer.remove()
    restore?.()
  }, [mat, ...(bounds?.keys() ?? []), ...anchors], { input: still ? undefined : 'finish', control })
  stop.advance = () => {
    if (!layer.isConnected || reframed(mat.arena, mat.box)) return false
    if (bounds) for (const [el, box] of bounds) if (reframed(el, box)) return false
    return true
  }
  return stop
}

function reframed(el: Element, box: DOMRect) {
  const now = el.getBoundingClientRect()
  return Math.abs(box.top - now.top) >= 1 || Math.abs(box.left - now.left) >= 1 ||
    Math.abs(box.width - now.width) >= 1 || Math.abs(box.height - now.height) >= 1
}

// Some sequences have a designated end cue (e.g. the face of a run
// event docking). Otherwise wait for the longest staggered animation.
type FlightOptions = {
  end?: Animation
  input?: 'keep' | 'finish'
  control?: Element
  advance?: () => boolean
}

export function trackFlight(moves: Animation[], remove: () => void, anchors: Anchor[] | undefined,
  { end, input, advance, control }: FlightOptions = {}): FlightStop {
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
  // Change clocks together so a moving image, its clip and its
  // destination remain aligned. Never seek the artwork to a later pose.
  const finish = () => {
    const rate = (Number(last.effect!.getComputedTiming().endTime) - Number(last.currentTime)) / 180
    for (const move of moves) {
      if (move.playState === 'running' && move.playbackRate < rate) move.updatePlaybackRate(rate)
    }
  }
  const clear: FlightStop = watchFlight(last, () => {
    for (const move of moves) move.cancel()
    remove()
  }, anchors, (input || control) && (event => {
    if (event.type === 'pointerdown' && control && event.target instanceof Node && control.contains(event.target)) return true
    if (!input) return false
    if (event.type !== 'keydown' && event.type !== 'pointerdown') return false
    if (input === 'finish') {
      if (event instanceof KeyboardEvent && event.key === 'Escape') return false
      finish()
    }
    return true
  }))
  if (advance) clear.advance = () => {
    if (!advance()) return false
    finish()
    return true
  }
  return clear
}

// Screen coordinates expire as soon as the layout or decision changes.
export function clearOnInteraction(last: Animation, remove: () => void, ...anchors: Element[]) {
  return watchFlight(last, remove, anchors)
}

const origin = { top: 0, left: 0, range: 0 }
function watchFlight(last: Animation, remove: () => void, anchors: Anchor[] | undefined, keepInput?: (event: Event) => boolean) {
  const stage = anchors?.find((a): a is FlightMat => !(a instanceof Element))
  const mat = stage?.arena
  // Only a scrolled mat can clamp upward. Its final range can still
  // change as the other animations start, especially on short phones.
  const start = mat && stage?.scrolled
    ? { top: mat.scrollTop, left: mat.scrollLeft, range: mat.scrollHeight - mat.clientHeight }
    : origin
  const unwatch = watch(event => {
    // WebKit can clamp the mat up a pixel while the hand closes a gap.
    // The animation still adds to scrollHeight, so its reported range
    // can exceed the new bottom. Bound total displacement from takeoff.
    if (event?.type === 'scroll' && mat && event.target === mat && mat.scrollLeft === start.left) {
      const shift = start.top - mat.scrollTop
      if (!shift) return // queued before takeoff
      if (shift > 0 && shift <= 1 && mat.scrollHeight - mat.clientHeight < start.range) return
    }
    if (!event || !keepInput?.(event)) clear()
  }, anchors)
  function clear() {
    if (!unwatch()) return
    remove()
  }
  onMotionEnd(last, clear)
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
