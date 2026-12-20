import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'

// Hairlines on existing FFG bevels. Keep the print underneath for metallic
// reflections, faction textures and numerals. Coordinates use the tighter
// crop beginning with Up and Over. All strokes scale with the illustration.
function stroke(d: string, color: string, width: number, opacity: number) {
  return `<path stroke="${color}" stroke-width="${width}" opacity="${opacity}" d="${d}"/>`
}
const shade = (d: string, width = .75, opacity = .52) => stroke(d, '#110f13', width, opacity)
const light = (d: string, width = .65, opacity = .56) => stroke(d, '#fff', width, opacity)

// The rez dial uses two pairs of interlocking squares. The outermost
// corners fade into the scan. Leave the octagon's entire center clear.
const rez = '<g transform="translate(33 33)">' +
  '<radialGradient id="rezRings" cx="0" cy="0" r="30" gradientUnits="userSpaceOnUse">' +
    '<stop offset=".68" stop-color="#151224"/><stop offset="1" stop-color="#151224" stop-opacity="0"/></radialGradient>' +
  stroke('M-18.6-18.6h37.2v37.2h-37.2ZM0-26.3 26.3 0 0 26.3-26.3 0Z' +
    'M-24.5-24.5h49v49h-49ZM0-34.6 34.6 0 0 34.6-34.6 0Z', 'url(#rezRings)', .91, .46) +
  light('M-6.2-15h12.4l8.8 8.8v12.4l-8.8 8.8h-12.4l-8.8-8.8v-12.4Z', .49, .3) + '</g>'

const ice = rez +
  light('M64 7.8H289.6V31H66M289.6 31 283.6 48V30.5L289.6 7.8' +
    'M65 45.5H271.9V212.6H44.5V65M10.3 64V296M35.2 67V296', 1, .9) +
  shade('M66 32.8H282M43 65V214H262M37.2 69V294', .55, .18) +
  light('M287.9 46V293M293.2 132V412M0 357.2A36.8 36.8 0 0 1 32 420.7', .85, .68) +
  shade('M286.7 51V293M291.9 141V412M0 354.9A39 39 0 0 1 35.2 420.7', .76, .36)

const operation =
  // The white ring breaks at the arrow that points into the cost socket.
  light('M48.8 31.1A16 16 0 1 1 44.9 25.1M45.4 24.7 49 20.7 52.1 23.7V28.5L48.5 32.2 46 29.9V27.3', 1.05, .82) +
  shade('M54 7.4H297M71 30.5H300M11.5 384V231H286.7V395.2H129' +
    'M22.5 380V243.4H276.2V383.7H44M129 408.6H286.7V397', .85) +
  light('M56 5.6H296M71 28.1H300M13 383V232.5H285M23.7 380V244.6H275.1V382.4H45')

const agenda =
  // Nested elliptical arcs, interrupted at the headline and card edges.
  shade('M51.4 44A138 125.9 0 1 0 299 147.1M282.1 47.2A138 125.9 0 0 1 299 82.2', 1.05, .64) +
  light('M48.4 44A140.5 128.2 0 1 0 299 154.8M285.7 48.1A140.5 128.2 0 0 1 299 74.4', .83, .56) +
  shade('M244 12.5H16.4Q11.4 23 16.4 34.2H244M13 38.5H246M244 10.5H14' +
    'M250.9 23.3a20.7 20.7 0 1 0 41.4 0a20.7 20.7 0 1 0-41.4 0Z' +
    'M22.9 376V260.4L39 259.4H212Q247 259.4 275.5 270.6V393.8H127M10.5 263V375M288.2 261V392M128 410.3H287') +
  light('M246 11.6H15.3Q9.4 23 15.3 35.5H242' +
    'M252.9 23.3a18.7 18.7 0 1 0 37.4 0a18.7 18.7 0 1 0-37.4 0Z' +
    'M24.1 377V261.6L39 260.6H212Q247 260.6 274.2 271.3V391.9M12 263V375M128 408.6H287')

const asset = rez +
  shade('M18.9 68V172L34.6 187.7H72L81.5 197.2H132L138 203' +
    'M199 0 205.5 6.5H258.2V20.7L271.4 33.9V70L281.5 80.1V187L267 201.5' +
    'M0 185.6 22 207.6H300M0 215.9 13.9 229.8H300M44 381.6H300M129 392.5H286', .92) +
  light('M20.6 68V171.4L35 185.8H72.7L82.3 195.4H132.5L138.6 201.5' +
    'M256.5 8.1V21.5L269.8 34.8V70.5L279.8 80.5V186.5L265 201.3' +
    'M0 187.4 21.7 209.1H300M0 213.6 14.5 228.1H300M43 380H300')

const upgrade = '<g opacity=".56">' + rez + '</g>' +
  shade('M9.3 101V207M19.5 143V205M24.3 188V206M289.4 101V151M294.8 101V151M278.6 163V200' +
    'M9 209H225.5Q233.5 216 237.2 230.3H20.3Q16 217 9 209Z' +
    'M21.2 234Q27.4 250 27.4 281V375M276 235Q283 257 280.4 349M44 379.7H276M128 393.3H274') +
  light('M10.6 102V202M15.7 145V205M22.6 189V206M291.1 101V149M280.1 164V200' +
    'M11 210.5H225Q231.5 217 235.5 228.4H21.2Q17.5 218 11 210.5ZM28.9 281V375M43 378.5H255')

const identity =
  shade('M53 10.5H252M0 63.3H199L221 41.3M20.6 67V267M21 344V301H300') +
  light('M53 15H276.6L251.5 40.1H52M0 61H198L217.5 41.5H52M16.4 67V269M27.4 348V305.5H300', .84)

const frames: Record<string, string> = { ice, agenda, asset, upgrade, operation, identity }

const trash = shade('M257.6 363.1 256.3 351.8H261L261.4 349.6H274.8L275.2 351.8H280' +
  'L278.6 374.4H258.3L258.1 371.3M256.7 355.7H261M275.5 355.7H279.7M253.3 363H259M251.4 368.1H258', .72, .52) +
  light('M257.5 354.7V352.6H261.8L262 350.5H274M259.3 373.2H277.4L278.6 357.1', .61)

// These marks sit between type and rules and move with the text panel.
const divider: Record<string, string> = {
  haas_bioroid: shade('M31 259.3H95.5M51 259.3l3.4 3.4H122.9l3.3-3.3H198.5l2.2 2.2H258.8' +
    'M61 259.3l-3.4 3.4M95.7 259.3a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0' +
    'M258.7 261.6a1.4 1.4 0 1 0 2.8 0a1.4 1.4 0 1 0-2.8 0', .59, .5),
  jinteki: stroke('M78 260.5H261', '#672b13', .62, .35),
  nbn: stroke('M34 262H188', '#b37807', .68, .25),
  weyland_consortium: stroke('M109 260.8H252', '#274735', .52, .26),
  neutral_corp: shade('M47 258.6H260M46 261.6H257', .54, .23),
}

export function corpRails(c: Card, code: string): string {
  if (c.side !== 'corp' || code >= '24000' || code === '23101') return ''
  const { x, y, sx, sy } = corpRegistration(code)
  const hb = c.faction === 'haas_bioroid'
  const shift = c.type === 'identity' ? '5 70.5' : c.type === 'upgrade' ? (hb ? '6.7 -1.1' : '5 0')
    : c.type === 'agenda' ? '0 24.3' : c.type === 'operation' ? '0 7.5' : '0 0'
  const rule = c.type === 'ice' ? '' : divider[c.faction]
  const bin = c.trash === null ? '' : c.type === 'asset' ? trash : c.type === 'upgrade'
    ? '<g transform="translate(5 1.7)">' + trash + '</g>' : ''
  return `<g fill="none" transform="translate(${x} ${y}) scale(${sx} ${sy})">` + frames[c.type] +
    (rule ? `<g transform="translate(${shift})">${rule}</g>` : '') + bin + '</g>'
}
