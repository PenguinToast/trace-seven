import { illustrations, type Line } from '../../story/index.ts'
import { SceneFrame } from '../art/SceneFrame.tsx'
import { CharacterLayers } from '../art/CharacterLayers.tsx'
import { earlyFigures } from '../art/earlyFigures.ts'
import { lateFigures } from '../art/lateFigures.ts'
import { Atmosphere } from './atmosphere.tsx'
import { sceneArt } from '../art/sources.ts'

const figures = { ...earlyFigures, ...lateFigures }

// In chapter eight Luz deliberately tries closing her new eye. The other
// eye is already shut in the painting. Play the gesture once on arrival.
function FirstBlink() {
  return <g className="firstBlink">
    <path fill="#9e4d24" d="M884 319 Q903 262 952 254 Q988 249 1000 296 L990 321 Q938 313 885 335Z" />
    <path fill="#622e1e" d="M884 311 Q903 264 956 262 Q901 272 884 311" />
    <path fill="#171116" d="M883 331 Q925 297 977 303 Q990 306 999 299 L988 309 1001 310
      Q977 318 950 314 Q914 313 883 331 M973 310l18 10 -26-9 M959 310l14 10 -24-9"/>
  </g>
}

type Shot = keyof typeof illustrations

// A match result returns to the briefing location. Keep the ambient
// layers, without replaying dialogue gestures or the scripted blink.
export function StoryPainting({ shot, speaker }: { shot: Shot; speaker?: Line['speaker'] }) {
  const src = sceneArt(shot)
  return <SceneFrame src={src}>
    <CharacterLayers src={src} figures={figures[shot]} speaker={speaker}>
      {speaker !== undefined && shot === 'blink' && <FirstBlink />}
    </CharacterLayers>
    <Atmosphere art={illustrations[shot]} />
  </SceneFrame>
}

export function Scene({ shot, speaker }: { shot: Shot; speaker: Line['speaker'] }) {
  return <div aria-hidden="true" key={shot} className={'storyArt scene' + illustrations[shot]}>
    <StoryPainting shot={shot} speaker={speaker} />
  </div>
}
