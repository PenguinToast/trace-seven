import { useId, type CSSProperties, type ReactNode } from 'react'
import type { Figure } from './figures.ts'
import { painting } from './painting.ts'
import * as styles from './cel.module.css'

function poseStyle({ rise = 3, reach = 0, period = 5.4 }: Figure, index: number, hinge: string) {
  const lift = rise / 520
  const widen = reach ? reach / 540 : lift * .28
  const stretch = (amount: number) => 'scale(' + (1 + widen * amount) + ',' + (1 + lift * amount) + ')'
  return {
    '--hinge': hinge,
    '--inhale': stretch(1),
    '--speak': stretch(.38),
    '--cycle': period + 's',
    '--offset': index * .85 + 's',
  } as CSSProperties
}

// Use the same pose under two masks. The moving mask carries the character.
// The fixed mask fills just the edge it leaves behind (e.g. below a lifted
// chin) from the adjacent paint. At rest both line up with the original.
export function Character({ figure, art, index = 0, speaking, children }: {
  figure: Figure
  art: string
  index?: number
  speaking?: boolean
  children?: ReactNode
}) {
  const id = useId()
  const { path, pivot: [x, y] } = figure
  const clip = 'url(#' + id + ')'
  const pose = (content: ReactNode) => <g className={styles.celBreath}>
    <g className={styles.celAccent} data-speaking={speaking || undefined}>{content}</g>
  </g>
  return <g style={poseStyle(figure, index, x + 'px ' + y + 'px')}>
    <clipPath id={id}><path d={path} clipRule="evenodd" /></clipPath>
    <g clipPath={clip}>{pose(<use href={art} />)}</g>
    {pose(<g clipPath={clip}><use href={art} />{children}</g>)}
  </g>
}

const { width, height, viewBox } = painting(1672, 940)

// For standalone paintings, move HTML layers so the browser can composite
// the still cutouts without repainting the SVG on every breath. Both the clip
// and the hinge scale with the painting, including when the scene is cropped.
export function CharacterLayers({ src, figures, speaker, children }: {
  src: string
  figures?: Figure[]
  speaker?: Figure['speaker']
  /** Details attached to the frontmost figure. */
  children?: ReactNode
}) {
  const id = useId()
  if (!figures?.length) return null
  return <div className={styles.celFigures} aria-hidden="true">
    <svg width="0" height="0"><defs>
      <image id={id} href={src} width={width} height={height} preserveAspectRatio="xMinYMin slice" />
      {figures.map(({ path }, index) =>
        <clipPath key={index} id={id + '-' + index} clipPathUnits="objectBoundingBox">
          <path d={path} clipRule="evenodd" transform={`scale(${1 / width} ${1 / height})`} />
        </clipPath>)}
    </defs></svg>
    {figures.map((figure, index) => {
      const [x, y] = figure.pivot
      const hinge = `${100 * x / width}% ${100 * y / height}%`
      const clip = { clipPath: `url(#${id}-${index})` }
      const speaking = speaker && speaker === figure.speaker
      const pose = (movingMask: boolean) => <div className={styles.celBreath}>
        <div className={styles.celAccent} data-speaking={speaking || undefined} style={movingMask ? clip : undefined}>
          <svg viewBox={viewBox} preserveAspectRatio="none" width="100%" height="100%">
            <use href={'#' + id} />
            {movingMask && index === figures.length - 1 && children}
          </svg>
        </div>
      </div>
      return <div key={index} style={poseStyle(figure, index, hinge)}>
        <div style={clip}>{pose(false)}</div>
        {pose(true)}
      </div>
    })}
  </div>
}
