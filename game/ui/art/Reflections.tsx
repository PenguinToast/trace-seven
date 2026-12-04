import { RainRings } from './Rain.tsx'
import { districtArt, landscape } from './painting.ts'
import * as styles from './reflections.module.css'

// The foam and the boats are separate. This moves only the strips of
// light already painted on a river, a wet street or a puddle.
function reflections({ width, height, box }: typeof landscape) {
  return (x: number, y: number, w: number, h: number, rain = false) => {
    const sample = {
      backgroundSize: 100 * width / w + '% ' + 100 * height / h + '%',
      backgroundPosition: 100 * x / (width - w) + '% ' + 100 * y / (height - h) + '%',
    }
    return <div className={styles.reflections} style={box(x, y, w, h)}>
      <div style={sample} /><div style={sample} />
      {rain && <svg viewBox={`0 0 ${w} ${h}`}>
        <RainRings x={w * .11} y={h * .22} w={w * .78} h={h * .56} count={8} />
      </svg>}
    </div>
  }
}

export const water = reflections(districtArt)
export const puddle = reflections(landscape)
