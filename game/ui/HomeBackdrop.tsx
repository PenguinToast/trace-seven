import { useState } from 'react'
import { SceneFrame } from './art/SceneFrame.tsx'
import { CharacterLayers } from './art/CharacterLayers.tsx'
import { homeFigures } from './art/homeFigures.ts'
import { PuzzleHand } from './art/PuzzleHand.tsx'
import { homeArt, type HomeScene } from './art/sources.ts'
import { HomeAtmosphere, homeAccessory } from './homeScenes.tsx'
import { useMotionPreferences } from './motionPreferences.tsx'

// Keep the bottom painting opaque. If several selections arrive during a
// fade, only the latest one follows it. Controls always use the live mode.
export function HomeBackdrop({ mode }: { mode: HomeScene }) {
  const { reduce, systemReduced } = useMotionPreferences()
  const [pictures, setPictures] = useState<HomeScene[]>([mode])
  const [base, incoming] = pictures
  if (reduce || systemReduced) {
    if (incoming || base !== mode) setPictures([mode])
  } else if (!incoming && base !== mode) setPictures([base, mode])

  return <div className="homeBackdrop" aria-hidden="true">
    {pictures.map(scene => {
      const { painting, tile } = homeArt[scene]
      const entering = scene === incoming
      return <div className="homeLayer" key={scene} data-entering={entering || undefined}
        onAnimationEnd={event => {
          if (entering && event.target === event.currentTarget) setPictures([scene])
        }}>
        <div className="homeScene" data-scene={scene}>
          <SceneFrame src={painting} preview={tile} playback={entering ? 'still' : incoming ? 'paused' : 'playing'}>
            <CharacterLayers src={painting} figures={homeFigures[scene]}>{homeAccessory(scene)}</CharacterLayers>
            {scene === 'puzzles' && <PuzzleHand />}
            <HomeAtmosphere mode={scene} />
          </SceneFrame>
        </div>
      </div>
    })}
  </div>
}
