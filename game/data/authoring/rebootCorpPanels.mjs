// Inpaint text inside the Reteki booster frames. Coordinates are in the
// same 300 × 419 space as rebootCorpFrame, with room for existing ink
// beyond the typesetting area. Leave dials, faction crests and rules
// dividers intact. Project Genesis has a symbol-only reverse tab.
const panel = (x, y, w, h, white = false) => ({ box: [x, y, w, h], white })

export function panels(c, code) {
  const reverse = code.includes('/')
  switch (c.type) {
    case 'identity':
      return [
        panel(57, 23, 197, 19),
        panel(21, 49, 176, 15),
        panel(35, 311, 236, 15),
        panel(58, 337, 235, 77),
      ]
    case 'agenda':
      return [
        panel(22, 19, 225, 17),
        panel(32, 266, 194, 15),
        panel(36, 291, 236, 86),
        // Collaboration flavor credits approach the second faction crest.
        panel(38, 377, c.collaboration ? 224 : 234, 8),
        panel(44, 385, c.collaboration ? 214 : 228, 4),
        ...(code === '53007' ? [panel(222, 244, 62, 11, true)] : []),
      ]
    case 'operation':
      // Double Down's three subtypes span the whole header strip.
      return [panel(75, 15, 217, 17), panel(30, 249, code === '53009' ? 244.5 : 235, 15), panel(35, 274, 236, 106)]
    case 'asset':
      return [
        panel(26, 213, 259, 16, reverse), panel(32, 241, 232, 16),
        panel(35, 266, 232, 82), panel(35, 348, 219, 12), panel(35, 360, 215, 17),
      ]
    case 'upgrade':
      return [
        panel(26, 213, 198, 16, reverse), panel(38, 241, 231, 16),
        panel(41, 266, 226, 82), panel(41, 348, 214, 29),
      ]
    case 'ice':
      return [
        panel(72, 15, 204, 18, reverse), panel(18, 71, 16, 220),
        panel(63, 55, 206, 155),
        ...(['51005', '51009', '51011', '51013'].includes(code) ? [panel(48, 225, 12, 74, true)] : []),
      ]
    default: throw Error('Unknown Reboot Corp frame ' + code)
  }
}
