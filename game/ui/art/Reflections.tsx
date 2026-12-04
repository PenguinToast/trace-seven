import { PuddleDrops } from './Rain.tsx'
import { districtArt, landscape } from './painting.ts'
import * as styles from './reflections.module.css'

// The foam and the boats are separate. This moves only the strips of
// light already painted on a river, a wet street or a puddle.
function reflections({ box, sample }: typeof landscape) {
  return (x: number, y: number, w: number, h: number, rain = false) => {
    const light = sample(x, y, w, h)
    return <div className={styles.reflections} style={box(x, y, w, h)}>
      <div style={light} /><div style={light} />
      {rain && <PuddleDrops w={w} h={h} />}
    </div>
  }
}

export const water = reflections(districtArt)
export const puddle = reflections(landscape)
