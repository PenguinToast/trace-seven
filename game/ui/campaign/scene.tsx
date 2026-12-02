import { illustrations, type Line } from '../../story/index.ts'
import { useCel } from '../art/useCel.ts'
import { poses } from './cel.ts'
import { Atmosphere } from './atmosphere.tsx'
import { sceneArt } from './sceneArt.ts'

export function Scene({ shot, speaker }: { shot: keyof typeof illustrations; speaker: Line['speaker'] }) {
  const art = illustrations[shot]
  const live = useCel(poses[art], speaker)
  return (
    <div aria-hidden="true" key={shot} className={'storyArt scene' + art}>
      <div className="celFrame">
        <img ref={live} src={sceneArt(shot)} alt="" />
        <Atmosphere art={art} />
      </div>
    </div>
  )
}
