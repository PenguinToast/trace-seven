import { useLayoutEffect, useRef, useState } from 'react'
import { useCel } from './art/useCel.ts'
import { HomeAtmosphere, painting, poses, tile, type HomeScene } from './homeScenes.tsx'

// Keep the outgoing picture and one interrupted cut underneath the new one.
// Only give the canvas to a scene that's fully arrived. Browsing quickly
// never queues poses or uploads every intervening painting to the GPU.
export function HomeBackdrop({ mode, backward }: { mode: HomeScene; backward: boolean }) {
  const [layers, setLayers] = useState([{ mode, backward, id: 0, settled: true }])
  const top = layers.at(-1)!
  if (top.mode !== mode) setLayers([...layers.slice(-2), { mode, backward, id: top.id + 1, settled: false }])
  const scene = useRef<HTMLDivElement>(null)
  const live = useCel(poses[layers[0].mode])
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
    {layers.map(({ mode, id, backward, settled }) =>
      <div className="homeLayer" key={id} data-switch={!!id} data-backward={backward}>
        <div className="homeScene" data-scene={mode}>
          <div className="celFrame">
            {mode !== 'welcome' && <img className="homeUnderlay" alt="" src={tile(mode)} />}
            <img className="homePainting" alt="" src={painting(mode)} fetchPriority="high"
              ref={settled ? live : undefined} onLoad={e => { e.currentTarget.dataset.ready = '' }} />
            <HomeAtmosphere mode={mode} />
          </div>
        </div>
      </div>
    )}
  </div>
}
