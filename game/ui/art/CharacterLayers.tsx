import { useId, type CSSProperties, type ReactNode } from 'react'
import type { Figure } from './figures.ts'
import * as styles from './cel.module.css'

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
  const { path, pivot: [x, y], rise = 3, reach = 0, period = 5.4 } = figure
  const lift = rise / 520
  const widen = reach ? reach / 540 : lift * .28
  const stretch = (amount: number) => 'scale(' + (1 + widen * amount) + ',' + (1 + lift * amount) + ')'
  const style = {
    '--hinge': x + 'px ' + y + 'px',
    '--inhale': stretch(1),
    '--speak': stretch(.38),
    '--cycle': period + 's',
    '--offset': index * .85 + 's',
  } as CSSProperties
  const clip = 'url(#' + id + ')'
  const pose = (content: ReactNode) => <g className={styles.celBreath}>
    <g className={styles.celAccent} data-speaking={speaking || undefined}>{content}</g>
  </g>
  return <g style={style}>
    <clipPath id={id}><path d={path} clipRule="evenodd" /></clipPath>
    <g clipPath={clip}>{pose(<use href={art} />)}</g>
    {pose(<g clipPath={clip}><use href={art} />{children}</g>)}
  </g>
}

export function CharacterLayers({ src, figures, speaker, children }: {
  src: string
  figures?: Figure[]
  speaker?: Figure['speaker']
  /** Details attached to the frontmost figure. */
  children?: ReactNode
}) {
  const id = useId()
  if (!figures?.length) return null
  return <svg className={styles.celFigures} viewBox="0 0 1672 940" preserveAspectRatio="none" aria-hidden="true">
    <defs>
      <image id={id} href={src} width="1672" height="940" preserveAspectRatio="xMinYMin slice" />
    </defs>
    {figures.map((figure, index) =>
      <Character key={index} figure={figure} index={index} art={'#' + id}
        speaking={!!speaker && speaker === figure.speaker}>{index === figures.length - 1 && children}</Character>)}
  </svg>
}
