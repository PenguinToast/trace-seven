import { districtArt, landscape } from './painting.ts'
import './reflections.css'

// The foam and the boats are separate. This moves only the strips of
// light already painted on a river, a wet street or a puddle.
function reflections({ width, height, box }: typeof landscape) {
  return (x: number, y: number, w: number, h: number) => {
    const sample = {
      backgroundSize: 100 * width / w + '% ' + 100 * height / h + '%',
      backgroundPosition: 100 * x / (width - w) + '% ' + 100 * y / (height - h) + '%',
    }
    return <div className="reflections" style={box(x, y, w, h)}>
      <div style={sample} /><div style={sample} />
    </div>
  }
}

export const water = reflections(districtArt)
export const puddle = reflections(landscape)
