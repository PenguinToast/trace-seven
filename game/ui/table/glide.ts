import { duration } from '../animationSpeed.ts'

export type Glide = { move: Animation; x: number; y: number; zoom: number; zoomY: number }
const glides = new WeakSet<Animation>()

// Offset from the new layout slot, including the eased remainder of
// an earlier move when a player acts again before it has settled.
export function glide(
  el: HTMLElement, previous: Glide | undefined, x: number, y = 0,
  ms = duration(155), zoom = 1, zoomY = zoom, easing = 'cubic-bezier(.2,.72,.3,1)',
): Glide | undefined {
  if (!x && !y && zoom === 1 && zoomY === 1) return previous
  if (previous) {
    const left = 1 - (previous.move.effect!.getComputedTiming().progress ?? 1)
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
  move.id = 'boardMotion'
  glides.add(move)
  return { move, x, y, zoom, zoomY }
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
    const row = (event.target as Element).closest('.arena :is(.hand, .rig, .serverrow)')
    pressed = row && event.pointerType === 'touch' ? control(event) : null
    if (!row) return
    held = row.getAnimations({ subtree: true }).filter(a => glides.has(a) && a.playState === 'running')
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
