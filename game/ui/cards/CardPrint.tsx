import { fullArt, showLoadedPrint } from './cardArt.ts'

export function CardPrint({ art, alt = '', className }: { art: string; alt?: string; className?: string }) {
  const src = fullArt(art)
  return <img key={src} className={className} ref={showLoadedPrint} src={src} decoding="async" alt={alt} />
}
