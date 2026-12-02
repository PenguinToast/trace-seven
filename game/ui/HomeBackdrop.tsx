import { useLayoutEffect, useRef, useState } from 'react'
import './art/cel.css'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { HomeAtmosphere, painting, tile, type HomeScene } from './homeScenes.tsx'

// Keep the outgoing picture and one interrupted cut underneath the new one.
// The painting stays locked to the crop. Only overlays move within it.
export function HomeBackdrop({ mode, backward }: { mode: HomeScene; backward: boolean }) {
  const [layers, setLayers] = useState([{ mode, backward, id: 0, settled: true }])
  const top = layers.at(-1)!
  if (top.mode !== mode) setLayers([...layers.slice(-2), { mode, backward, id: top.id + 1, settled: false }])
  const scene = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const freeze = () => scene.current?.classList.toggle('paused', document.hidden)
    freeze()
    document.addEventListener('visibilitychange', freeze)
    return () => document.removeEventListener('visibilitychange', freeze)
  }, [])
  useLayoutEffect(() => {
    if (top.settled) return
    let active = true
    const settle = () => {
      if (active) setLayers([{ ...top, settled: true }])
    }
    const cut = scene.current!.lastElementChild!.getAnimations()[0]
    // A motion preference can suppress the cut or cancel it partway through.
    if (cut) void cut.finished.then(settle, settle)
    else settle()
    return () => { active = false }
  }, [top])
  return <div className="homeBackdrop" aria-hidden="true" ref={scene}>
    {layers.map(({ mode, id, backward }) =>
      <div className="homeLayer" key={id} data-switch={!!id} data-backward={backward}>
        <div className="homeScene" data-scene={mode}>
          <div className="celFrame">
            {mode !== 'welcome' && <img className="homeUnderlay" alt="" src={tile(mode)} />}
            <img className="homePainting" alt="" src={painting(mode)} fetchPriority="high"
              onLoad={e => { e.currentTarget.dataset.ready = '' }} />
            {mode === 'puzzles' && <PuzzleHand />}
            <HomeAtmosphere mode={mode} />
          </div>
        </div>
      </div>
    )}
  </div>
}
