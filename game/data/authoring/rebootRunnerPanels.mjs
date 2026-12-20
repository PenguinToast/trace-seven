// Original ink sometimes reaches past the space reserved for localized text.
// Stop short of the type divider, corner badges and thin edges of flip tabs.
const panel = (x, y, w, h, white = false) => ({ box: [x, y, w, h], white })

export function panels(c, code) {
  const reverse = code.includes('/')
  switch (code === '51025/1' ? 'program' : c.type) {
    case 'identity': {
      const tall = code === '51015'
      return [
        panel(99, 14, 147, 15), panel(142, 37, 124, 11),
        panel(45, tall ? 199 : 311, 198, 16),
        tall ? panel(52, 223, 193, 194) : panel(52, 336, 194, 76),
      ]
    }
    case 'event':
      return [
        panel(67, 13, 211, 16, reverse), panel(31, 262, 213, 16),
        // Repurpose has a printed dot pattern below its rules.
        panel(36, 287, 240, code === '51027' ? 76 : code === '53018' ? 99 : 97),
        ...(['50004', '51025'].includes(code) ? [panel(187, 246, 74, 8, true)] : []),
      ]
    case 'hardware':
      return [
        panel(56, 212, 218, 15, reverse), panel(39, 247, 218, 15),
        panel(44, 271, 232, 113),
        ...(code === '50009' ? [panel(191, 187, 84, 7.5, true)] : []),
      ]
    case 'program':
      return [
        panel(14, 195, 198, 15, reverse), panel(29, 224, 227, 16),
        panel(37, 249, 235, code === '51023' ? 124 : 121),
        ...(['50001', '53024'].includes(code) ? [panel(198, 178, 25, 7.5, true)] : []),
      ]
    case 'resource':
      return [
        panel(70, 13, 215, 15), panel(18, 205, 198, 16), panel(23, 230, 223, 147),
      ]
    default: throw Error('Unknown Reboot Runner frame ' + code)
  }
}
