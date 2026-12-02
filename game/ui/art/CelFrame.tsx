import { useLayoutEffect, useRef, type ReactNode } from 'react'
import './cel.css'

// Key the frame by shot so a speaker change keeps the ongoing breath and
// changing shots never puts a cutout on top of a different painting.
export function CelFrame({ src, preview, home, children }: {
  src: string
  preview?: string
  home?: boolean
  children: ReactNode
}) {
  const frame = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    const freeze = () => frame.current?.classList.toggle('frozen', document.hidden)
    freeze()
    document.addEventListener('visibilitychange', freeze)
    return () => document.removeEventListener('visibilitychange', freeze)
  }, [])
  return <div className="celFrame" ref={frame}>
    {preview && <img className="homeUnderlay" alt="" src={preview} />}
    <img className={home ? 'homePainting' : undefined} alt="" src={src} fetchPriority="high"
      onLoad={event => { event.currentTarget.dataset.ready = '' }} />
    {children}
  </div>
}
