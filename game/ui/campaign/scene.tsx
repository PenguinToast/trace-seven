import { useLayoutEffect, useRef } from 'react'
import { illustrations, type Line } from '../../story/index.ts'
import { poses, renderer } from './cel.ts'
import { Atmosphere } from './atmosphere.tsx'

const names = {
  radio: 'ambulance',
  desk: 'dispatch',
  roof: 'relay',
  windows: 'ice',
  clinic: 'clinic',
  storm: 'street',
  bench: 'workbench',
  stop: 'bus',
  poster: 'poster',
  blink: 'blink',
  link: 'link',
  beads: 'beads',
  live: 'live',
  handover: 'handover',
}
type Rig = NonNullable<ReturnType<typeof renderer>>
const still = () => document.documentElement.classList.contains('still')

export function Scene({ shot, speaker }: { shot: keyof typeof illustrations; speaker: Line['speaker'] }) {
  const art = illustrations[shot]
  const root = useRef<HTMLDivElement>(null)
  const rig = useRef<Rig | undefined>(undefined)
  const voice = useRef(speaker)
  useLayoutEffect(() => {
    voice.current = speaker
  }, [speaker])
  useLayoutEffect(
    () => () => {
      rig.current?.dispose()
    },
    [],
  )

  // Reuse the graphics context across shots. Advancing dialogue updates
  // the speaker without restarting any movement. No animation gates input.
  useLayoutEffect(() => {
    const panel = root.current!
    const image = panel.querySelector('img')!
    const canvas = panel.querySelector('canvas')!
    const entrance = still()
      ? undefined
      : panel.animate(
          [
            { opacity: 0, scale: 1.025 },
            { opacity: 1, scale: 1 },
          ],
          { duration: 720, easing: 'ease' },
        )
    let draw: ReturnType<Rig['stage']> | undefined
    let elapsed = 0,
      last = 0,
      timer = 0,
      lost = false
    let width = 0
    const resize = new ResizeObserver(([entry]) => {
      width = Math.min(1672, Math.ceil(entry.contentRect.width * devicePixelRatio))
    })
    resize.observe(image)
    function frame() {
      const now = performance.now()
      const dt = last ? Math.min(0.12, (now - last) / 1000) : 0
      last = now
      if (width && canvas.width !== width) {
        canvas.width = width
        canvas.height = Math.round((width * 940) / 1672)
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
      if (still()) entrance?.cancel()
      if (frozen || still() || lost || !poses[art] || !image.complete || !image.naturalWidth) return
      if (!draw) {
        rig.current ??= renderer(canvas)
        if (!rig.current) return
        draw = rig.current.stage(image, art)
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
      entrance?.cancel()
      canvas.hidden = true
    }
  }, [art])
  return (
    <div aria-hidden="true" ref={root} className={'storyArt scene' + art}>
      <div className="celFrame">
        <img key={shot} src={'/cel-' + names[shot] + '.webp'} alt="" />
        <canvas hidden width={1672} height={940} />
        <Atmosphere key={'fx' + shot} art={art} />
      </div>
    </div>
  )
}
