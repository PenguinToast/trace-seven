import type { Card } from '../../catalog.ts'
import { line } from './creditDial.ts'

// System Update and Magnum Opus use 300 × 420 frames. The measurements
// refer to those sheets before reprintLines fits them to the common viewBox.
const rim: Record<string, string> = {
  anarch: '#904422', criminal: '#123e62', shaper: '#316236', neutral_runner: '#24242b',
  haas_bioroid: '#38103d', jinteki: '#68171c', nbn: '#91600b', weyland_consortium: '#12301e',
  neutral_corp: '#292831',
}
const shine = (d: string, opacity = .53) => line('#fff', opacity, .57, d)
const seam = (d: string) => line('#17141a', .58, .68, d)
const group = (transform: string, content: string) => `<g transform="${transform}">${content}</g>`

// These small faction marks repeat between the type line and rules. The
// identity trims have shorter tails. Some, like the Anarch one, are scaled.
function divider(c: Card, code: string) {
  const { faction: f, type } = c
  if (type === 'ice') return ''
  const event = type === 'event', program = type === 'program', identity = type === 'identity'
  let x = 0, y = 0, scale = 1, d: string
  switch (f) {
    case 'anarch': {
      const stripe = (left: number, h: number) => `M${left.toFixed(2)} 255.4h3.5l${(h * .61).toFixed(2)} -${h.toFixed(2)}h-3.5Z`
      // The right-hand hatch meets the program seal. Stop at its edge.
      const hatch = Array.from({ length: program ? 18 : identity ? 20 : 21 }, (_, i) => stripe(146 + 5.76 * i, 1.3 + i * .15)).join('')
      d = '<path fill="#d36029" opacity=".68" d="M41 255.1L43.8 250.6H247L41 255.1ZM97 255.4H143L144 254Z' +
        stripe(29, 4.7) + stripe(34.9, 4.7) + hatch + '"/>'
      y = program ? 2.35 : event ? 21.95 : 0
      if (identity) [x, y, scale] = [3.84, 48.23, .786]
      if (code === '28001') [x, y, scale] = [4.85, 25.9, .959]
      break
    }
    case 'criminal':
      d = line('#305d8e', .81, 1.36, 'M30.45 251.45H33.5V254.65H30.45ZM36.25 251.45H122.4M124.45 251.45H126.3M36.25 254.65H' + (program ? 257 : identity ? 211 : code === '28002' ? 258 : 269))
      y = event ? 21.29 : 0
      if (identity) [x, y] = [29.4, 47.9]
      if (code === '28002') [x, y] = [-1.5, 3.66]
      break
    case 'shaper':
      d = line('#7ead63', .57, 1, 'M31.7 251.5a1.7 1.7 0 1 0 .01 0H53M56 251.5H97M100 251.5H140M31.7 254.8H74M77 254.8H117M120 254.8H161') +
        '<path fill="#86b76c" opacity=".42" d="M164 254.2L' + (identity ? 211 : 239) + ' 254.8L164 255.4Z"/>'
      y = program ? 2.31 : event ? 22 : 0
      if (identity) [x, y] = [27.9, 48.1]
      if (event) [x, scale] = [11, 1.091]
      break
    case 'haas_bioroid':
      d = line('#714d73', .77, .92, 'M41 251.7L43 253.5H78L81.6 250.5H142.4L145.5 253.5H' + (identity ? 241.6 : 260) + 'M122 250.5L125 253.5H145.5' +
        'M54 252V253.5M59 252V253.5M86.4 250.5V252M114.6 250.5V252M119.6 250.5V252') +
        [40, 54, 59, 86.4, 114.6, 119.6, identity ? 242.9 : 261.4].map((cx, i) =>
          `<circle cx="${cx}" cy="${i < 3 ? 250.7 : 253.4}" r="1.3" stroke="#714d73" stroke-width=".83" opacity=".8"/>`).join('')
      if (type === 'agenda') y = -1.25
      if (identity) [x, y] = [10.4, 58.9]
      break
    case 'jinteki':
      d = '<path fill="#8b2021" opacity=".67" d="M76.5 252.45H' + (identity ? 235.5 : 261.5) + 'l-2.1 1.15H78Z"/>' +
        line('#771b1c', .69, .88, 'M38.1 252.5Q38.5 254.1 40 254.6' +
          [43, 49.7, 56.4, 63.1, 69.8].map((l, i) =>
            `M${l} 250.9c1.8 .45 1.55 ${3.2 - .24 * i} 3.15 ${3.5 - .22 * i}`).join(''))
      if (identity) [x, y] = [10.6, 55.1]
      if (code === '28003') [x, y, scale] = [.6, -6.72, 1.012]
      break
    case 'nbn':
      d = '<linearGradient id="divider"><stop stop-color="#e4af32"/><stop offset="1" stop-color="#e4af32" stop-opacity="0"/></linearGradient>' +
        '<path fill="url(#divider)" opacity=".8" d="M36.8 249.3H259V253H36.8Z"/>'
      if (identity) [x, y, scale] = [1, 59, .895]
      break
    case 'weyland_consortium':
      d = '<path fill="#354d3c" opacity=".68" d="M37 251.1L43 249.6H149L151 250.6H260L257 251.7H39Z"/>'
      if (type === 'agenda') y = .35
      if (identity) [x, y, scale] = [1.3, 56.3, .921]
      break
    default:
      d = `<path fill="#605e61" opacity=".72" d="M29.4 250.8H31.8V255.4H29.4ZM34 250.8H122.7L125.2 252.9H${c.side === 'runner' ? 257 : 249}V255.4H34Z"/>`
      if (event) [x, y] = [.6, 21.8]
      if (type === 'hardware') [x, y] = [1.1, 1.4]
      if (c.side === 'corp') [x, y] = [9.2, -1]
      if (code === '28006') [x, y] = [-.4, -2.7]
  }
  return group(`translate(${150 + x} ${253 + y}) scale(${scale}) translate(-150 -253)`, d)
}

function runner(c: Card, older: boolean) {
  const edge = (d: string, w = .88) => line(rim[c.faction], .83, w, d)
  switch (c.type) {
    case 'identity': {
      // Portraits overlap the octagon. Outline only the exposed trim.
      const side = edge('M29.3 376V346L33 342V294L29.3 290V269H69M35.6 376V274.7H47.5L49 273H60L61.8 275H91.6', .55)
      return seam('M74 13H242M74 39.3H246M79.6 40.5L92.6 53H222.7L233 42.8') +
        shine('M74 14H241M83 41H231M93 52.2H222.2') + side + group('translate(300) scale(-1 1)', side)
    }
    case 'event': {
      const bar = edge('M0 8.1H275.2Q290.4 8.1 290.4 21.7V27.4Q290.4 40 276 40H70M14 40H0', .67) +
        edge('M0 10.6H275.8Q288.2 10.6 288.2 21.5V27Q288.2 38 276 38H70M14 38H0', .58)
      const curve = edge('M0 261Q15.4 238.6 45.6 238.6H250Q282 238.6 300 216.8', .58)
      return older ? group('translate(0 -2.45) scale(1.005 1.006)', bar) + group('translate(0 4.2)', curve) : bar + curve
    }
    case 'resource':
      return group(older ? 'translate(0 -2.35)' : 'translate(0)',
        edge('M300 12.8H69.5Q79 21 82.3 33.8H300')) +
        group(older ? 'translate(0 2.7)' : 'translate(0)', edge('M0 225.6Q150 197.8 300 225.6', .56))
    case 'program':
      return edge('M0 16.8H26M57 16.8H220Q284 16.8 294.2 41.3H70M14 41.3H0M17 373V235.3Q17 225.8 26.6 225.8H253M283 272V301.7') +
        shine('M18 370V235.5Q18 226.8 26.6 226.8H249', .37) +
        line('#656264', .38, .6, 'M0 380.3Q11.8 373.6 25.1 373.6C53 373.6 74.2 394.2 60.1 420')
    case 'hardware':
      return edge('M300 18.6H86.8L75.7 29.4L86.8 40.2H300M17.4 391V233L26 224.4H273.2L282.2 233V301.8', .74)
    default: return ''
  }
}

// Nested octagrams share the same registration as the printed rez numeral.
// The screened facets are dark over dark art and bright on the title rails.
function rezStar(c: Card, code: string) {
  const x = c.type === 'upgrade' ? 31.1 : 31.6
  const y = code === '28004' ? 28.5 : code === '28005' || c.type === 'upgrade' ? 29.5 : 30.5
  const quarter = 'M0-21.45L6.28-15.17H15.17V-6.28L21.45 0'
  const ray = 'M0-21.45V-28M6.28-15.17L8.2-19.8M15.17-15.17L19.8-19.8M15.17-6.28L19.8-8.2'
  const facet = shine(quarter, .86) + shine(ray, .66) + group('scale(1.305)', shine(quarter, .49))
  return `<g transform="translate(${x} ${y})" style="mix-blend-mode:overlay">` +
    [0, 90, 180, 270].map(a => group(`rotate(${a})`, facet)).join('') + '</g>'
}

function corp(c: Card, code: string, older: boolean) {
  const nbn = c.faction === 'nbn', neutral = c.faction === 'neutral_corp'
  const edge = (d: string, w = .89) => line(rim[c.faction], .84, w, d)
  switch (c.type) {
    case 'identity': {
      const weyland = c.faction === 'weyland_consortium'
      return seam(nbn || weyland ? 'M49 8.3H280L250.9 34.1H49' : 'M49 7.6H243.7L217 34.2H49') +
        seam(weyland ? 'M8 39.2L17.5 50H170L183 36' : 'M10 39.1L18.8 49.4H178L191 36.4') +
        seam('M0 299L10.5 288.4H14M53 288.4H58.5L66.4 280.7H232L240 288.4H245M284 288.4H289L300 299.6') +
        shine('M53 289.5H59L66.8 281.8H231.6L239.6 289.5H245')
    }
    case 'ice': {
      const left = older ? 6.9 : 7.7, right = older ? 280.1 : 278.2
      const paper = older ? 'M44 58V212H275V39.6H61' : 'M43.4 58V212.3H273.3V40.5H61'
      return rezStar(c, code) + shine(`M56 ${older ? 5.3 : 7.3}H300M59 ${older ? 32.5 : 34}H300M${left + .3} 54V359M${left + 27.3} 58V370`) +
        edge(paper, .57) + seam(`M${right} 35V312.5M${left - .5} 52V359M${left + 28.15} 58V370`) +
        shine(`M${right + .8} 35V312.5`, .35) +
        group(older ? 'translate(-.7 .7)' : 'translate(0)', line('#585760', .61, .61, 'M0 360.4A44 44 0 0 1 41.1 420'))
    }
    case 'agenda': {
      const title = edge('M0 13.6H238.7Q231.6 23.3 230.3 37H0') +
        shine('M0 14.6H236.7M0 36H229.3') + seam('M132.4 12V9.6H147V12M156 12V5H205.5V12M214.4 12V2.6H262.6V8')
      // Leave breaks in the circular art boundary for the two badges.
      return group(older ? 'translate(0 -1.2)' : 'translate(0)', title) +
        seam('M13.5 38A144.3 144.3 0 0 0 23.7 157M69 204Q84 214 98.3 219.2M202 219.2A144.3 144.3 0 0 0 290 51') +
        group(nbn ? 'translate(-1.35 1)' : 'translate(0)', edge('M19.4 321V225.5H280.5V400M0 229.3H12.8V321M287.1 375V257.6a2.65 2.65 0 0 1 5.3 0V375ZM294.3 244.8a4.6 4.6 0 1 0-9.2 0a4.6 4.6 0 1 0 9.2 0', .64))
    }
    case 'asset':
      return rezStar(c, code) + edge('M300 14.3H71.6L93.2 36H300M0 197.3H11.6L33.7 219.4H300M0 225.4H300', .78)
    case 'operation': {
      const top = nbn || neutral || c.faction === 'weyland_consortium' ? 217.6 : 219.1
      return edge('M300 14.9H67.6Q75 25.4 76.6 39.7H300') +
        edge(`M10.2 390V${top}H288.8V420M17.6 321V${top + 7.4}H281.7V420`, .73)
    }
    case 'upgrade': {
      const top = older ? 220 : c.faction === 'jinteki' ? 227.7 : nbn ? 225 : 226.6
      const left = nbn || older ? 25 : 25.7, right = older ? 276 : 274.3
      return rezStar(c, code) + edge('M300 17.3H88L69.5 42H300') +
        edge(`M${left} 322V${top}H${right}V362`, .68) +
        shine(`M${left + .85} 322V${top + .85}H${right - 1}`, .32)
    }
    default: return ''
  }
}

export function reprintTrim(c: Card, code: string) {
  const older = code.startsWith('28')
  const frame = c.side === 'runner' ? runner(c, older) : corp(c, code, older)
  return '<g fill="none" stroke-linejoin="round">' + frame + divider(c, code) + '</g>'
}
