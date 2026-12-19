import { cardReveal, type CardFlight } from './cardFlight.ts'
import { svgNS } from './motionElements.ts'
import { playDesign } from './playDesigns.ts'

// Static, card-local vectors. The flight owns the clock, DOM and cleanup.
type Pose = { transform: string; opacity: number; offset?: number; easing?: string }
type Off = Pose & { opacity: 0 }
type Ink = { d: string; fill: string; stroke?: string; width?: number }
export type Layer = {
  art: readonly Ink[]
  // Optional static SVG from the bundled designs. Never interpolate match data.
  svg?: string
  background?: string
  frames: [Off, ...Pose[], Off]
}
export type PlayAccent = {
  // Width of the whole effect, including travel, in printed card widths.
  width: number
  // Anchored to the illustration in front of the print. Paths can
  // extend laterally up to the declared width, clear of the title and rules.
  inset?: boolean
  layers: readonly [Layer, Layer?, Layer?, Layer?, Layer?]
}

export function accentPlay(id: string, name: string | undefined, card: HTMLElement, flight: CardFlight, faceWidth: number, space: number) {
  const accent = playDesign(id, name)
  if (!accent || faceWidth * accent.width > space) return
  drawAccent(accent, card, flight.fx)
}

let serial = 0

export function drawAccent(accent: PlayAccent, card: HTMLElement, fx: CardFlight['fx']) {
  const prefix = 'fx' + ++serial + '-'
  for (const layer of accent.layers) {
    if (!layer) continue
    const sprite = document.createElement('span')
    sprite.className = 'playAccent'
    if (accent.inset) sprite.dataset.inset = ''
    if (layer.background) sprite.style.background = layer.background
    const svg = document.createElementNS(svgNS, 'svg')
    svg.setAttribute('viewBox', '-50 -70 100 140')
    // Gradients can span sprites. Two overlapping flights must not share a definition.
    if (layer.svg) svg.innerHTML = layer.svg.replaceAll('id="', 'id="' + prefix).replaceAll('url(#', 'url(#' + prefix)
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
    fx(sprite, layer.frames, cardReveal.release - cardReveal.face, cardReveal.face)
  }
}
