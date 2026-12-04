import { useId, type CSSProperties, type ReactNode } from 'react'

// The source paths share a length of 100. Keep each section of the line
// fixed and crossfade neighbours instead of redrawing the stroke every frame.
export function LightTrail({ className, sections, children }: {
  className: string
  sections: number
  children: ReactNode
}) {
  const id = useId()
  const step = 100 / sections
  return <g className={className} fill="none" strokeDasharray={step + ' 110'}>
    <defs><g id={id}>{children}</g></defs>
    {Array.from({ length: sections }, (_, i) =>
      <use key={i} href={'#' + id} strokeDashoffset={-step * i} style={{ '--step': i / sections } as CSSProperties} />)}
  </g>
}
