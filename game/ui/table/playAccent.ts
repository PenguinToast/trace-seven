import { cardReveal, type CardFlight } from './cardFlight.ts'
import { svgNS } from './motionElements.ts'

// Static, card-local vectors. The flight owns the clock, DOM and cleanup.
type Pose = { transform: string; opacity: number; offset?: number; easing?: string }
type Off = Pose & { opacity: 0 }
type Ink = { d: string; fill: string; stroke?: string; width?: number }
type Layer = {
  art: readonly Ink[]
  frames: [Off, ...Pose[], Off]
}
export type PlayAccent = {
  // Width of the whole effect, including travel, in printed card widths.
  width: number
  layers: readonly [Layer, Layer?, Layer?, Layer?]
}

// Only opt in approved designs, keyed by the public play's canonical ID.
const accents = new Map<string, PlayAccent>()

export function accentPlay(id: string, card: HTMLElement, flight: CardFlight, faceWidth: number, space: number) {
  const accent = accents.get(id)
  if (!accent || faceWidth * accent.width > space) return
  for (const layer of accent.layers) {
    if (!layer) continue
    const sprite = document.createElement('span')
    sprite.className = 'playAccent'
    const svg = document.createElementNS(svgNS, 'svg')
    svg.setAttribute('viewBox', '-50 -70 100 140')
    for (const ink of layer.art) {
      const path = document.createElementNS(svgNS, 'path')
      path.setAttribute('d', ink.d)
      path.setAttribute('fill', ink.fill)
      if (ink.stroke) path.setAttribute('stroke', ink.stroke)
      if (ink.width !== undefined) path.setAttribute('stroke-width', String(ink.width))
      svg.append(path)
    }
    sprite.append(svg)
    card.append(sprite)
    flight.fx(sprite, layer.frames, cardReveal.release - cardReveal.face, cardReveal.face)
  }
}
