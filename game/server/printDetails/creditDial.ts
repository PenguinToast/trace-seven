export const line = (ink: string, opacity: number, width: number, d: string) =>
  `<path stroke="${ink}" stroke-opacity="${opacity}" stroke-width="${width}" d="${d}"/>`

// Runner cards and Corp operations share this brass rim. Coordinates
// are on the enlarged print, 750 × 1050 units. Two opposite facets
// interrupt the round outer edge.
const arcs = (r: number) => {
  const d = +(r * .212).toFixed(2), e = +(r * .977).toFixed(2)
  return `M${84 - d} ${92 - e}A${r} ${r} 0 0 1 ${84 + e} ${92 + d}M${84 - e} ${92 - d}A${r} ${r} 0 0 0 ${84 + d} ${92 + e}`
}
const credit = 'M119 70C111 58 99 51.5 84 51.5A40.5 40.5 0 1 0 123.3 82L113 72V65M111 59L119 51L129 61V74L122 81'
// Paint inside the white ring before restoring its edges and the new numeral.
export const costPlate = '<linearGradient id="dialInset" x1="0" x2=".3" y2="1">' +
  '<stop stop-color="#56535a"/><stop offset=".53" stop-color="#242127"/>' +
  '<stop offset="1" stop-color="#0b0b0e"/></linearGradient>' +
  '<circle cx="84" cy="92" r="40.5" fill="url(#dialInset)"/>'
export const creditDial =
  '<defs><linearGradient id="brass" gradientUnits="userSpaceOnUse" x1="57" y1="15" x2="104" y2="168">' +
    '<stop stop-color="#fff4c9"/><stop offset=".35" stop-color="#ffdc85"/>' +
    '<stop offset=".62" stop-color="#b8863f"/><stop offset="1" stop-color="#573c25"/>' +
  '</linearGradient><linearGradient id="facet" x2="80%" y2="100%">' +
    '<stop stop-color="#694726"/><stop offset=".46" stop-color="#fff5c4"/>' +
    '<stop offset=".62" stop-color="#bc8642"/><stop offset="1" stop-color="#654125"/>' +
  '</linearGradient></defs>' +
  line('#201511', .9, 15, arcs(69)) +
  line('url(#brass)', .98, 11, arcs(69.5)) +
  line('#3a2519', .9, 2.7, arcs(70)) +
  line('#fff1c8', .74, 1.7, arcs(67.4)) +
  line('#fff6cf', .5, 1, arcs(73.9)) +
  line('#1c1716', .91, 2.4, 'M10 75A76 76 0 0 1 68 18M158 108A76 76 0 0 1 100 166') +
  '<path fill="url(#facet)" d="M99 168L100 154L145 108L159 108Q142 115 134 132Q124 148 108 156Z"/>' +
  '<path fill="#524029" d="M9 76A76 76 0 0 1 68 17L65 28L21 74Z"/>' +
  line('#c79854', .68, 1.7, 'M11 75A74 74 0 0 1 66 20M156 109A74 74 0 0 1 100 164') +
  '<path fill="#fff6df" d="M7 77L20 76L66 30L68 16Q61 30 43 41Q30 49 17 70Z"/>' +
  line('#ddb06a', .92, 2.3, 'M10 76H19L65 30L68 19') +
  line('#fff', .58, 1.6, 'M11 74H19L64 28L68 18M100 165L101 155L147 109H155') +
  line('#1d1c21', .9, 7.4, credit) + line('#fffdfa', 1, 4.5, credit)
