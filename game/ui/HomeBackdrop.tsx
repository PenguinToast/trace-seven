import { useLayoutEffect, useRef, useState } from 'react'
import { SceneFrame } from './art/SceneFrame.tsx'
import { CharacterLayers } from './art/CharacterLayers.tsx'
import { homeFigures } from './art/homeFigures.ts'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { homeArt, type HomeScene } from './art/sources.ts'
import { HomeAtmosphere, homeAccessory } from './homeScenes.tsx'

// Keep the outgoing picture and one interrupted cut underneath the new one.
// The painting stays locked to the crop. Only overlays move within it.
export function HomeBackdrop({ mode, backward }: { mode: HomeScene; backward: boolean }) {
  const [layers, setLayers] = useState([{ mode, backward, id: 0, settled: true }])
  const top = layers.at(-1)!
  if (top.mode !== mode) setLayers([...layers.slice(-2), { mode, backward, id: top.id + 1, settled: false }])
  const scene = useRef<HTMLDivElement>(null)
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
          <SceneFrame src={homeArt[mode].painting} preview={homeArt[mode].tile}>
            {settled && <CharacterLayers src={homeArt[mode].painting} figures={homeFigures[mode]}>
              {homeAccessory(mode)}
            </CharacterLayers>}
            {mode === 'puzzles' && <PuzzleHand />}
            <HomeAtmosphere mode={mode} />
          </SceneFrame>
        </div>
      </div>
    )}
  </div>
}
