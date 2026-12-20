import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'
import { creditDial, line } from './creditDial.ts'

// Hairlines on existing FFG bevels. Keep the print underneath for metallic
// reflections, faction textures and numerals. Coordinates use the tighter
// crop beginning with Up and Over. All strokes scale with the illustration.
const shade = (d: string, width = .75, opacity = .52) => line('#110f13', opacity, width, d)
const light = (d: string, width = .65, opacity = .56) => line('#fff', opacity, width, d)

// The rez dial uses two pairs of interlocking squares. The outermost
// corners fade into the scan. Leave the octagon's entire center clear.
const rez = '<g transform="translate(33 33)">' +
  '<radialGradient id="rezRings" cx="0" cy="0" r="30" gradientUnits="userSpaceOnUse">' +
    '<stop offset=".68" stop-color="#151224"/><stop offset="1" stop-color="#151224" stop-opacity="0"/></radialGradient>' +
  line('url(#rezRings)', .62, 1.05, 'M-18.6-18.6h37.2v37.2h-37.2ZM0-26.3 26.3 0 0 26.3-26.3 0Z' +
    'M-24.5-24.5h49v49h-49ZM0-34.6 34.6 0 0 34.6-34.6 0Z') +
  light('M-6.2-15h12.4l8.8 8.8v12.4l-8.8 8.8h-12.4l-8.8-8.8v-12.4Z', .55, .42) + '</g>'

// Ice has silver conductors alongside the artist and set credits. The
// five pairs of crossbars sit *between* the lamps. Preserve the breaks
// where the black troughs change sides. The outer track fades in midway.
const crossbars = [301.36, 317.5, 333.64, 349.78, 365.92]
  .map(y => `M284.5 ${y}v4.85h7.2M284.5 ${y}v-4.85h7.2`).join('')
const conductors =
  '<linearGradient id="iceWire" x1="0" x2="0" y1="130" y2="419" gradientUnits="userSpaceOnUse">' +
  '<stop stop-color="#fff" stop-opacity="0"/><stop offset=".34" stop-color="#fffcf7"/>' +
  '<stop offset=".68" stop-color="#d2d0da"/><stop offset="1" stop-color="#fff"/></linearGradient>' +
  '<linearGradient id="stripLight" x1="0" x2="0" y1="214" y2="419" gradientUnits="userSpaceOnUse">' +
  '<stop stop-color="#fff"/><stop offset=".62" stop-color="#fff"/>' +
  '<stop offset="1" stop-color="#f6f1e8" stop-opacity="0"/></linearGradient>' +
  shade('M264.7 213.5V389M275.35 213.5V354', .68, .63) +
  shade('M298.95 206V309L299.65 310V410', .68, .36) +
  line('url(#stripLight)', .85, .93, 'M265.66 213.5V408M274.4 213.5V371') +
  light('M269.96 351V420M275.1 362V420M281.2 370V420', .67, .53) +
  shade('M286.6 48V296M278.4 270V294M276.4 300V355M293.4 305V419M296.5 355V413', 1.3, .54) +
  shade('M279.8 369V419M286.5 370V419M290.4 372V419M295.9 288V308', 1, .67) +
  light('M287.9 42V296M277.5 355V419M281.9 369V419M284.5 370V419M288.5 370V419', .74, .69) +
  line('url(#iceWire)', .79, .8, 'M292.85 130V304H294.65V419M291.7 262V419M297.8 197V309L298.55 310V411') +
  light(crossbars, .73, .81) +
  light([306.3, 322.4, 338.6, 354.7].map(y => `M287.9 ${y}v6.35`).join(''), .57, .42)

// The bright left-hand cells vary in size. On the right the same three
// staggered columns meet the silver strip on every faction's frame.
const hex = 'M0-1 .866-.5V.5L0 1-.866.5V-.5Z'
const cells = [
  [12, 307, 7.3], [27.9, 316.7, 9.2], [44, 312, 9.1], [13.1, 325.7, 8.3],
  [24, 337, 7.3], [41.8, 330.4, 6.9], [49.2, 340.3, 4.8], [11.7, 346.8, 6.9],
  [32.2, 347.4, 5.3], [39.7, 350, 5.6],
].map(([x, y, r]) => `<use href="#iceCell" transform="translate(${x} ${y}) scale(${r})"/>`).join('')

// Accent just the rims, allowing the printed shading and illustration
// through. The last column disappears beneath the artist credit strip.
const darkCells = '<defs><clipPath id="iceStrip"><rect width="264.9" height="423"/></clipPath>' +
  '<g id="iceRim">' + shade(hex, .15, .24) + light(hex, .061, .32) + '</g></defs>' +
  '<g clip-path="url(#iceStrip)">' +
  [[248.83, 357.68, 3], [257.91, 308.03, 4], [266.17, 258.41, 2], [266.94, 324.51, 4]]
    .map(([x, y, count]) => Array.from({ length: count }, (_, i) =>
      `<use href="#iceRim" transform="translate(${x} ${(y + 33.05 * i).toFixed(2)}) scale(9.67)"/>`).join('')).join('') +
  '</g>'

const ice = rez + darkCells + conductors +
  '<defs><path id="iceCell" stroke="#fff" stroke-width=".088" opacity=".64" d="' + hex + '"/></defs>' + cells +
  light('M64 7.8H289.6V31H66M289.6 31 283.6 48V30.5L289.6 7.8' +
    'M65 45.5H271.9V212.6H44.5V65M10.3 64V296M35.2 67V296', 1, .9) +
  shade('M66 32.8H282M43 65V214H262M37.2 69V294', .55, .18) +
  light('M37.4 219 52 222.6V234.6L37.4 231.4M37.4 253.6 52 254.9V265.8H37.4' +
    'M37.4 287.3 52 286.6V297.1L44.3 301.7', .7, .58) +
  light('M0 357.2A36.8 36.8 0 0 1 32 420.7', .95, .84) +
  shade('M0 354.9A39 39 0 0 1 35.2 420.7', .76, .36)

const operation =
  // Operations share the Runner credit bezel, measured at 750 × 1050.
  '<g transform="scale(.4 .39905)" opacity=".82">' + creditDial + '</g>' +
  shade('M56.1 5.5Q56 7.4 59.1 10.4Q69 18.7 70.5 30.2M58 12.3Q65 19 67.5 27.7', .81, .68) +
  light('M57.6 6Q57.4 7.5 60 10Q69 17.7 71.6 28.1', .58) +
  shade('M54 7.4H297M71 30.5H300M11.5 384V231H286.7V395.2H129' +
    'M22.5 380V243.4H276.2V383.7H44M129 408.6H286.7V397', .85) +
  light('M56 5.6H296M71 28.1H300M13 383V232.5H285M23.7 381V244.6H275.1V382.4H26')

// A second set of stepped vents replaces the influence case on faction
// agendas. Neutral agendas have five sockets and a curved lower trim.
const vents =
  shade('M38 392.6H44.4V403.1H90V410.5H128M44.6 394.2H128M44.7 398.5H58.7L65.4 402.9' +
    'M73.4 402.8 67.1 398.5H89L97.5 404.2H90.4M99.8 398.5H117Q122 400.9 121.3 404.2H107.8Z', 1.05, .73) +
  light('M38 393.8H43.1V404.3H88.6V411.6H287M91.5 408.5H128M108.1 403.2H120.4' +
    'M46 402.1H62.9M74 402.1H89.9L91.2 403.2H94.1', .66, .56)

const advance =
  '<linearGradient id="socketSteel" x2=".25" y2="1">' +
  '<stop stop-color="#77767b"/><stop offset=".32" stop-color="#f6f6ff"/>' +
  '<stop offset=".55" stop-color="#aaa7a1"/><stop offset=".82" stop-color="#ede9e1"/>' +
  '<stop offset="1" stop-color="#353439"/></linearGradient>' +
  '<g transform="translate(271.6 23.3)"><circle r="20.7" stroke="#242329" stroke-width="1.06" opacity=".69"/>' +
  '<circle r="19.8" stroke="url(#socketSteel)" stroke-width=".88" opacity=".85"/>' +
  '<circle r="18.7" stroke="#fffefb" stroke-width=".96" opacity=".82"/>' +
  '<circle r="17.15" stroke="url(#socketSteel)" stroke-width=".73"/></g>'

const agenda = advance +
  // Nested elliptical arcs, interrupted at the headline and card edges.
  shade('M51.4 44A138 125.9 0 1 0 299 147.1M282.1 47.2A138 125.9 0 0 1 299 82.2', 1.05, .64) +
  light('M48.4 44A140.5 128.2 0 1 0 299 154.8M285.7 48.1A140.5 128.2 0 0 1 299 74.4', .83, .56) +
  shade('M245 12.5H16.4Q11.4 23 16.4 34.2H244M13 38.5H246M244 10.5H14L11.5 17.2V30L13 36.2' +
    'M22.9 376V260.4L39 259.4H212Q247 259.4 275.5 270.6V393.8H127M10.5 263V375M288.2 261V392M128 410.3H287') +
  light('M246 11.6H15.3Q9.4 23 15.3 35.5H242' +
    'M24.1 377V261.6L39 260.6H212Q247 260.6 274.2 271.3V391.9M12 263V375M128 408.6H287') +
  line('url(#socketSteel)', .7, .78, 'M244 8.7H14.4Q7.5 21.5 13.9 37.2H244') +
  shade('M-4 242H70V252.7H44V258.1Q19 259.1 0 264L-4 265M70 245.6H215' +
    'M300 223.5Q271 233.7 239.4 233.7V241.6H215.4V250.4Q269 251 300 267.8', 1.05, .7) +
  light('M-4 243.4H68.4V251H42V256.7Q19 257.7 0 262.3L-4 263.3M71.7 247H213.7' +
    'M300 225Q272 235 241.2 235.2V243.3H217V248.9Q269 249.8 300 266', .68, .64)

const asset = rez +
  shade('M18.9 68V172L34.6 187.7H72L81.5 197.2H132L138 203' +
    'M199 0 205.5 6.5H258.2V20.7L271.4 33.9V70L281.5 80.1V187L267 201.5' +
    'M0 185.6 22 207.6H300M0 215.9 13.9 229.8H300M44 381.6H300M129 392.5H286', .92) +
  light('M20.6 68V171.4L35 185.8H72.7L82.3 195.4H132.5L138.6 201.5' +
    'M256.5 8.1V21.5L269.8 34.8V70.5L279.8 80.5V186.5L265 201.3' +
    'M0 187.4 21.7 209.1H300M0 213.6 14.5 228.1H300M43 380H300') +
  light('M28 70V171L39 182M262.9 36.8V71.8L272.6 81.5V184.4', .85, .54)

const upgrade = '<g opacity=".56">' + rez + '</g>' +
  shade('M9.3 101V207M19.5 143V205M24.3 188V206M289.4 101V151M294.8 101V151M278.6 163V200' +
    'M9 209H225.5Q233.5 216 237.2 230.3H20.3Q16 217 9 209Z' +
    'M21.2 234Q27.4 250 27.4 281V375M276 235Q283 257 280.4 349M44 379.7H276M128 393.3H274') +
  light('M10.6 102V202M15.7 145V205M22.6 189V206M291.1 101V149M280.1 164V200' +
    'M11 210.5H225Q231.5 217 235.5 228.4H21.2Q17.5 218 11 210.5ZM28.9 281V378.5H255') +
  shade('M11.5 232V385M19.3 290.5V375M27.4 375V379.7H44M13.8 262a5.1 5.1 0 0 0 10.2 0M13.8 278a5.1 5.1 0 0 0 10.2 0') +
  light('M12.8 232V385M17.8 291V307M17.8 312V375M14 261a5 5 0 0 1 7.1-4.2M14 277a5 5 0 0 1 7.1-4.2')

const identity =
  shade('M0 10.5H14M44 10.5H252M0 41.3H14M44 41.3H216M0 63.3H199L221 41.3M20.6 67V267M21 344V301H300') +
  light('M0 15H14M44 15H276.6L251.5 40.1H44M0 61H198L216.7 42.3H44M0 42.3H14M16.4 67V269M27.4 348V305.5H300', .84) +
  light('M0 64.7H199.7L222.8 41.6M12.8 67V266M22.7 67V268M274.6 48V282', .65, .59)

const frames: Record<string, string> = { ice, agenda, asset, upgrade, operation, identity }

// Without a faction crest the panel bevels continue down to the sockets.
const neutralTrim: Record<string, string> = {
  asset: shade('M44 381.6H21.8L0 403.4M11 392.5H36') + light('M43 380H21.2L0 401.2'),
  agenda: shade('M0 389.1Q17.5 391.5 36.3 392.9M10.5 375V390M23 376V391.4M89.6 407V410.3H128') +
    light('M12 375V389.5M24.2 377V391.5M91.3 408.6H128'),
  operation: shade('M11.5 384V395.2H34.8M22.5 380V383.7H44M38 408.6H129') +
    light('M13 383V393.9H33M23.7 381V382.4H26'),
  upgrade: shade('M11.5 385V393.3H35M10.8 394Q7 401 10.8 408H128' +
    'M25 388 28.5 384.3H62.9M65.6 388 69 384.3H95.5M98.6 388 102 384.3H120M123 388 126 384.3H137', .69) +
    light('M12.8 385V392H35M12.8 406.8H40'),
}

// These marks sit between type and rules and move with the text panel.
const divider: Record<string, string> = {
  haas_bioroid: shade('M31 259.3H95.5M51 259.3l3.4 3.4H122.9l3.3-3.3H198.5l2.2 2.2H258.8' +
    'M61 259.3l-3.4 3.4M95.7 259.3a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0' +
    'M258.7 261.6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0' +
    'M182 261.5a1.25 1.25 0 1 0 .01 0l-2-1.9M193.4 261.5a1.25 1.25 0 1 0 .01 0l2-1.9', .59, .64),
  jinteki: line('#672b13', .32, .56, 'M40 260Q39.1 262.8 36.5 261Q37.8 256.6 42.8 259.4C52 266 61 256.1 68.2 258.6' +
    'M44 261.6Q50.4 259.9 55.5 261.5T63.2 260.6H72L77 261.6 81 260.5H262'),
  nbn: line('#b37807', .25, .68, 'M34 262H188'),
  weyland_consortium: line('#274735', .27, .51, 'M35 259.3l5 3 5-3 5 3 5-3 5 3 5-3 5 3 5-3M36 258.6H255M74 260.8H259'),
  neutral_corp: shade('M47 258.6H260M46 261.6H257', .54, .23),
}

export function corpRails(c: Card, code: string): string {
  if (c.side !== 'corp' || code >= '24000' || code === '23101') return ''
  const { x, y, sx, sy } = corpRegistration(code)
  const hb = c.faction === 'haas_bioroid'
  const shift = c.type === 'identity' ? (hb ? '5 70.5' : '3.6 70.8')
    : c.type === 'upgrade' ? (hb ? '6.7 -1.1' : '4.4 0')
    : c.type === 'agenda' ? (hb ? '0 24.3' : '-2.5 24.8')
    : c.type === 'operation' ? (hb ? '0 7.5' : '-2.5 7.9') : '0 0'
  const rule = c.type === 'ice' ? '' : divider[c.faction]
  return `<g fill="none" transform="translate(${x} ${y}) scale(${sx} ${sy})">` + frames[c.type] +
    (rule ? `<g transform="translate(${shift})">${rule}</g>` : '') +
    (c.faction === 'neutral_corp' ? neutralTrim[c.type] ?? '' : c.type === 'agenda' ? vents : '') + '</g>'
}
