import './facedown.css'

// Keep the tint and stripe inside the print so they turn with ice and
// stay below the button's controls. A full-size preview uses the raw art.
export function CardPrint({ src, alt, facedown }: { src: string; alt: string; facedown?: boolean }) {
  const image = <img className={facedown ? undefined : 'cardart'} draggable={false} src={src} decoding="async" alt={alt} />
  return facedown ? <span className="cardart" data-facedown>{image}</span> : image
}
