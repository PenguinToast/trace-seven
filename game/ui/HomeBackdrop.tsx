import { memo, useState } from 'react'
import { SceneFrame } from './art/SceneFrame.tsx'
import { CharacterLayers } from './art/CharacterLayers.tsx'
import { homeFigures } from './art/homeFigures.ts'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { homeArt, type HomeScene } from './art/sources.ts'
import { HomeAtmosphere, homeAccessory } from './homeScenes.tsx'
import { useMotionPreferences } from './motionPreferences.tsx'

// A pending painting can be replaced right up to the first frame. Once the
// wipe starts, finish it in the same direction, then take the latest selection.
export function HomeBackdrop({ mode, backward }: { mode: HomeScene; backward: boolean }) {
  const { reduce, systemReduced } = useMotionPreferences()
  const [base, show] = useState(mode)
  const [wipe, setWipe] = useState<{ scene: HomeScene; backward: boolean }>()
  if (reduce || systemReduced) {
    if (wipe) setWipe(undefined)
    if (base !== mode) show(mode)
  }
  const next = wipe?.scene ?? mode
  const pictures = next === base ? [base] : [base, next]

  return <div className="homeBackdrop" data-scene-viewport="" aria-hidden="true">
    {pictures.map(scene => {
      const entering = scene !== base
      return <div className="homeLayer" key={scene} data-entering={entering || undefined}
        data-backward={entering && (wipe?.backward ?? backward)}
        onAnimationStart={event => {
          if (entering && event.animationName === 'homeReveal') setWipe({ scene, backward })
        }}
        onAnimationEnd={event => {
          if (entering && event.animationName === 'homeReveal') {
            show(scene)
            setWipe(undefined)
          }
        }}>
        <Painting scene={scene} />
      </div>
    })}
  </div>
}

const Painting = memo(function Painting({ scene }: { scene: HomeScene }) {
  const { painting, tile } = homeArt[scene]
  return <div className="homeScene" data-scene={scene}>
    <SceneFrame src={painting} preview={tile}>
      <CharacterLayers src={painting} figures={homeFigures[scene]}>{homeAccessory(scene)}</CharacterLayers>
      {scene === 'puzzles' && <PuzzleHand />}
      <HomeAtmosphere mode={scene} />
    </SceneFrame>
  </div>
})
