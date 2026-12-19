import type { Layer, PlayAccent } from './playAccent.ts'

export const out = 'cubic-bezier(.16,.77,.28,1)'

export function ink(d: string, fill: string, stroke?: string, width?: number) {
  return { d, fill, stroke, width }
}
export function line(d: string, stroke: string, width = 1) {
  return ink(d, 'none', stroke, width)
}
export function circle(x: number, y: number, r: number) {
  return `M${x - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 -${2 * r} 0Z`
}
export function rect(x: number, y: number, w: number, h: number) {
  return `M${x} ${y}h${w}v${h}h-${w}Z`
}
export function star(x: number, y: number, r: number) {
  const w = r * .8 - 1, h = r - 1
  return `M${x} ${y - r}l1 ${h} ${w} 1 -${w} 1 -1 ${h} -1 -${h} -${w} -1 ${w} -1Z`
}
export function ticks(inner: number, outer: number, count: number) {
  return Array.from({ length: count }, (_, i) => {
    const a = Math.PI * 2 * i / count
    const point = (r: number) => `${+(r * Math.cos(a)).toFixed(2)} ${+(r * Math.sin(a)).toFixed(2)}`
    return 'M' + point(inner) + 'L' + point(outer)
  }).join('')
}
export function frame<T extends number>(offset: number, opacity: T, transform = 'none', easing = 'linear') {
  return { offset, opacity, transform, easing }
}
export function pose(x: number, y: number, angle = 0) {
  return `translate(${x}%,${y}%) rotate(${angle}deg)`
}
export function pair(part: (sign: number) => Layer) {
  return [part(-1), part(1)] as const
}

export function design(width: number, draw: () => PlayAccent['layers'], inset = false) {
  // Only paths and poses survive across matches. DOM nodes belong to a single flight.
  let accent: PlayAccent | undefined
  return () => accent ??= { width, inset, layers: draw() }
}
