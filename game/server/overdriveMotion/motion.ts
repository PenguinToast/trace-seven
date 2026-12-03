// All coordinates are in the original 600 × 488 illustration window.
// Clip first, then transform a cutout, so scenery stays registered.
export const art = '<use href="#painting"/>'
export const crop = (id: string, d: string, body: string) =>
  `<clipPath id="${id}"><path d="${d}"/></clipPath><g clip-path="url(#${id})">${body}</g>`

export const pulse = (seconds: number, values: string, body: string, begin = 0) =>
  `<g><animate attributeName="opacity" dur="${seconds}s" begin="${begin}s" values="${values}" repeatCount="indefinite"/>${body}</g>`

export const move = (type: 'translate' | 'scale' | 'rotate' | 'skewX' | 'skewY', seconds: number, values: string, body: string, begin = 0) =>
  `<g><animateTransform attributeName="transform" type="${type}" dur="${seconds}s" begin="${begin}s" values="${values}" repeatCount="indefinite"/>${body}</g>`

const colors = {
  white: '#fff', cyan: '#79f6ff', amber: '#ffb452', pink: '#ff91d6',
  blue: '#639cff', jade: '#85ffcb', red: '#ff5745',
}
export const motionDefs = '<defs>' + Object.entries(colors).map(([name, color]) =>
  `<radialGradient id="light-${name}"><stop stop-color="${color}"/><stop offset=".35" stop-color="${color}" stop-opacity=".5"/><stop offset="1" stop-color="${color}" stop-opacity="0"/></radialGradient>`
).join('') + '</defs>'

export const glow = (x: number, y: number, rx: number, ry: number, color: keyof typeof colors = 'white', opacity = 1) =>
  `<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" opacity="${opacity}" fill="url(#light-${color})"/>`
