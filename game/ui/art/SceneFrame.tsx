import { useMotionPreferences } from '../motionPreferences.tsx'
import { createContext, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactNode } from 'react'
import { obscured, watchVisibility } from '../visibility.ts'
import { landscape } from './painting.ts'
import './sceneFrame.css'

export const ScenePlaying = createContext(false)

// The still painting always works on its own. A cutout moving away from
// an object must wait for the exposed paint beneath it, too. WebKit can
// deliver cached SVG load events before React connects the handlers.
function Motion({ src, paused, children }: { src: string; paused: boolean; children: ReactNode }) {
  const layer = useRef<HTMLDivElement>(null)
  const [ready, show] = useState(false)
  const [inView, visible] = useState(false)
  const blocked = useSyncExternalStore(watchVisibility, () => obscured(layer.current))
  useLayoutEffect(() => {
    const node = layer.current!
    const watch = new IntersectionObserver(([entry]) => visible(entry.isIntersecting))
    watch.observe(node)
    let current = true
    const sources = new Set([src, ...Array.from(node.querySelectorAll('image'), image => image.href.baseVal)])
    Promise.all(Array.from(sources, url => {
      const image = new Image()
      image.src = url
      return image.decode()
    })).then(() => { if (current) show(true) }, () => {})
    return () => { current = false; watch.disconnect() }
  }, [src])
  const playing = ready && inView && !blocked && !paused
  return <div className="sceneFit sceneMotion" ref={layer} data-ready={ready || undefined} data-playing={playing || undefined}>
    <ScenePlaying value={playing}>{children}</ScenePlaying>
  </div>
}

export function SceneFrame({ src, size = landscape, stretch, preview, backlight, playback = 'playing', children }: {
  src: string
  size?: typeof landscape
  stretch?: boolean
  preview?: string
  backlight?: ReactNode
  playback?: 'playing' | 'paused' | 'still'
  children: ReactNode
}) {
  const { animateArt } = useMotionPreferences()
  const style = {
    '--scene-width': size.width, '--scene-height': size.height, '--scene-art': 'url("' + src + '")',
  } as CSSProperties
  return <div className="sceneFrame" style={style} data-stretch={stretch || undefined} aria-hidden="true" key={src}>
    {preview && <img className="sceneFit scenePreview" alt="" src={preview} />}
    <img className="sceneFit sceneBase" alt="" src={src} fetchPriority="high"
      onLoad={event => { event.currentTarget.dataset.ready = '' }} />
    {backlight}
    {animateArt && playback !== 'still' && <Motion src={src} paused={playback === 'paused'}>{children}</Motion>}
  </div>
}
