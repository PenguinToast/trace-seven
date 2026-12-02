import { useCallback, useLayoutEffect, useRef } from 'react'
import { renderer, type Pose } from './cel.ts'
import './cel.css'

type Rig = NonNullable<ReturnType<typeof renderer>>

// A single movable canvas follows the live painting through scene changes.
// The original image stays in place for reduced motion and unavailable WebGL.
export function useCel(actors?: Pose[], speaker = '') {
  const surface = useRef<HTMLCanvasElement | null>(null)
  const rig = useRef<Rig | undefined>(undefined)
  const voice = useRef(speaker)
  useLayoutEffect(() => {
    voice.current = speaker
  }, [speaker])
  useLayoutEffect(() => () => rig.current?.dispose(), [])

  return useCallback((element: HTMLImageElement | null) => {
    if (!element) return
    const image = element
    const panel = image.closest<HTMLElement>('.celFrame')!
    const reduced = matchMedia('(prefers-reduced-motion: reduce)')
    const still = () => reduced.matches || document.documentElement.classList.contains('still')
    const canvas = (surface.current ??= document.createElement('canvas'))
    canvas.hidden = true
    image.after(canvas)
    let draw: ReturnType<Rig['stage']> | undefined
    let elapsed = 0,
      last = 0,
      timer = 0,
      lost = false
    let width = 0
    const resize = new ResizeObserver(([entry]) => {
      const wasSized = !!width
      width = Math.min(1672, Math.ceil(entry.contentRect.width * devicePixelRatio))
      if (wasSized !== !!width) sync()
    })
    resize.observe(image)
    function frame() {
      const now = performance.now()
      const dt = last ? Math.min(0.12, (now - last) / 1000) : 0
      last = now
      const height = Math.round(width * 940 / 1672)
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width
        canvas.height = height
      }
      elapsed += dt
      draw!(elapsed, dt, voice.current)
      canvas.hidden = false
      // Animate on twos, at 12 poses per second. Let the compositor
      // handle the lights and weather independently of this clock.
      timer = window.setTimeout(frame, 1000 / 12)
    }
    function sync() {
      clearTimeout(timer)
      last = 0
      const frozen = document.hidden || !!document.querySelector('dialog[open]')
      panel.classList.toggle('frozen', frozen)
      if (still()) canvas.hidden = true
      if (frozen || still() || lost || !width || !actors || !image.complete || !image.naturalWidth) return
      if (!draw) {
        rig.current ??= renderer(canvas)
        if (!rig.current) return
        draw = rig.current.stage(image, actors)
      }
      frame()
    }
    function contextLost(event: Event) {
      event.preventDefault()
      lost = true
      rig.current = draw = undefined
      canvas.hidden = true
      sync()
    }
    function restore() {
      lost = false
      sync()
    }
    const events = new AbortController()
    const opts = { signal: events.signal }
    canvas.addEventListener('webglcontextlost', contextLost, opts)
    canvas.addEventListener('webglcontextrestored', restore, opts)
    image.addEventListener('load', sync, opts)
    document.addEventListener('visibilitychange', sync, opts)
    reduced.addEventListener('change', sync, opts)
    // A dialog may be removed directly when dismissed. Watch for removal
    // as well as opening so the clock always resumes on return.
    const watch = new MutationObserver(() => {
      if (
        panel.classList.contains('frozen') !== (document.hidden || !!document.querySelector('dialog[open]'))
      )
        sync()
    })
    watch.observe(document.body, {
      childList: true,
      subtree: true,
      attributes: true,
      attributeFilter: ['open'],
    })
    const pref = new MutationObserver(sync)
    pref.observe(document.documentElement, { attributes: true, attributeFilter: ['class'] })
    sync()
    return () => {
      clearTimeout(timer)
      events.abort()
      watch.disconnect()
      pref.disconnect()
      resize.disconnect()
      canvas.remove()
      canvas.hidden = true
    }
  }, [actors])
}
