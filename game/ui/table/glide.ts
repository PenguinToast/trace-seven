import { duration } from '../animationSpeed.ts'

export type Glide = { move: Animation; x: number; y: number; zoom: number; zoomY: number }
// Pointerdown only needs the pieces still moving, even on a crowded mat.
const glides = new Map<Element, Glide>()

// A fixed trail needs both endpoints at rest. Check just their ancestry,
// without reading geometry or waiting for unrelated motion on the mat.
export function gliding(el: Element) {
  if (glides.size) for (let node: Element | null = el; node; node = node.parentElement) {
    if (glides.has(node)) return true
  }
  return false
}

function remaining({ move }: Glide) {
  return 1 - (move.effect?.getComputedTiming().progress ?? 1)
}

// A disappearing remote can move the whole row, Archives and its icon
// together. The flight lands after the glides settle, at the final center.
export function settledCenter(el: Element, box: DOMRect) {
  let x = box.left + box.width / 2, y = box.top + box.height / 2
  for (let node: Element | null = el; node; node = node.parentElement) {
    const motion = glides.get(node)
    if (!motion) continue
    const left = remaining(motion)
    x -= motion.x * left
    y -= motion.y * left
  }
  return { x, y }
}

// A row and its surviving cards may both be gliding. Save the destination
// of each slot for the next move, not the first frame of either animation.
export function settledBox(el: Element, box = el.getBoundingClientRect()) {
  const { x, y } = settledCenter(el, box)
  return new DOMRect(x - box.width / 2, y - box.height / 2, box.width, box.height)
}

// Offset from the new layout slot, including the eased remainder of
// an earlier move when a player acts again before it has settled.
export function glide(
  el: HTMLElement, previous: Glide | undefined, x: number, y = 0,
  ms = duration(155), zoom = 1, zoomY = zoom, easing = 'cubic-bezier(.2,.72,.3,1)',
): Glide | undefined {
  if (previous && glides.get(el) !== previous) previous = undefined
  if (!x && !y && zoom === 1 && zoomY === 1) return previous
  if (previous) {
    const left = remaining(previous)
    x += previous.x * left
    y += previous.y * left
    zoom *= 1 + (previous.zoom - 1) * left
    zoomY *= 1 + (previous.zoomY - 1) * left
    previous.move.cancel()
  }
  if (Math.max(Math.abs(x), Math.abs(y)) < 2 && Math.max(Math.abs(zoom - 1), Math.abs(zoomY - 1)) < .01) return
  const from: Keyframe = { translate: x + 'px ' + y + 'px' }
  const to: Keyframe = { translate: '0px' }
  if (zoom !== 1 || zoomY !== 1) {
    from.transform = 'scale(' + zoom + ', ' + zoomY + ')'
    to.transform = 'scale(1)'
  }
  const move = el.animate([from, to], { duration: ms, easing })
  return trackGlide(el, { move, x, y, zoom, zoomY })
}

export function trackGlide(el: HTMLElement, motion: Glide) {
  const { move } = motion
  move.id = 'boardMotion'
  glides.set(el, motion)
  move.onfinish = move.oncancel = () => {
    if (glides.get(el) === motion) glides.delete(el)
  }
  return motion
}

// Touch browsers can hit-test the click again after pointerup, even
// when both pointer events went to the same card. Hold the row under
// the finger, and reject a redirected click if the board changed.
export function holdGlides() {
  const listeners = new AbortController()
  const options = { capture: true, signal: listeners.signal }
  const control = (event: Event) => (event.target as Element).closest('button, [data-site], .hand, .rig, .serverrow')
  let pressed: Element | null = null
  let held: Animation[] = []
  let release = 0
  const resume = () => {
    cancelAnimationFrame(release)
    for (const move of held) if (move.playState === 'paused') move.play()
    held = []
  }
  document.addEventListener('pointerdown', event => {
    if (!event.isPrimary) return
    resume()
    const row = (event.target as Element).closest('.arena :is(.hand, .opponentHand, .rig, .serverrow), .desk .task, .deskFeeds, .hostFan, .quickArchives')
    pressed = row && event.pointerType === 'touch' ? control(event) : null
    if (!row) return
    // Hold both sides of the moving decision and chat boundary
    // together. The feed must not pass a button held under a finger.
    // A stacked turn panel and the fan share a moving edge.
    const region = row.closest('dialog, [data-turn-slide]') ?? row.closest('.desk') ?? row
    for (const [target, { move }] of glides)
      if (region.contains(target) && move.playState === 'running') held.push(move)
    for (const move of held) {
      const time = move.currentTime
      move.pause()
      // Do not advance another compositor frame before pausing.
      if (time !== null) move.currentTime = time
    }
  }, options)
  document.addEventListener('click', event => {
    if (event.detail && pressed && control(event) !== pressed) {
      event.preventDefault()
      event.stopPropagation()
    }
    pressed = null
  }, options)
  document.addEventListener('pointerup', () => {
    if (held.length) release = requestAnimationFrame(resume)
  }, options)
  document.addEventListener('pointercancel', resume, options)
  window.addEventListener('blur', resume, { signal: listeners.signal })
  return () => {
    listeners.abort()
    resume()
  }
}
