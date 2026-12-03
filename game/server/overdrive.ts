import type { SystemPrinting } from '../heist/physical.ts'
import glyphs from './overdriveGlyphs.json' with { type: 'json' }

const inks = {
  agenda: ['#171613', '#493713', '#ce8b29', '#ffd56c', '#fff5d9'],
  hardware: ['#07191d', '#0b4145', '#189f9d', '#64ffe0', '#edffff'],
  upgrade: ['#21151f', '#65182d', '#ca4054', '#ff8667', '#ffebe8'],
}
// WebKit can rasterize a rotated pattern at different resolutions as an
// SVG image animates. Draw the footer halftone with fixed vector strokes.
const halftone = Array.from({ length: 38 }, (_, i) => 'M615 ' + (318 + 9 * i) + 'h300').join('')
const black = '#080e16', white = '#fffdf0'
const escape = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')
type Face = keyof typeof glyphs
const fonts: Record<Face, { letters: Record<string, { path: string, width: number }>, pairs: Record<string, number> }> = glyphs

// Standalone SVGs permit one embedded painting and no style or font loads.
// Use the same Barlow outlines and advances for wrapping and drawing. Each
// distinct glyph is defined just once per card. See design/overdrive.py.
function layout(text: string, face: Face, size: number, tracking = 0) {
  const { letters, pairs } = fonts[face]
  const scale = size / 1000
  let advance = 0
  const chars = face === 'body' ? text.replaceAll('fi', 'ﬁ').replaceAll('fl', 'ﬂ') : text
  const positions = Array.from(chars, (char, i) => {
    const glyph = letters[char]
    if (!glyph) throw Error('Missing Overdrive ' + face + ' glyph for ' + char)
    if (i) advance += pairs[chars[i - 1] + char] ?? 0
    const x = advance
    advance += glyph.width + tracking / scale
    return { id: face + char.charCodeAt(0), x, path: glyph.path }
  })
  return { positions, scale, width: advance * scale }
}

function lettering() {
  const definitions = new Map<string, string>()
  function line(text: string, face: Face, x: number, y: number, size: number, fill: string, tracking = 0, anchor = 0) {
    const { positions, scale, width } = layout(text, face, size, tracking)
    let row = ''
    for (const { id, x: offset, path } of positions) {
      if (!path) continue
      definitions.set(id, path)
      row += `<use href="#${id}" x="${Math.round(offset * 100) / 100}"/>`
    }
    // Outlined type loses the ink weight of browser-rendered type on dark
    // stock. Keep the light-on-dark correction below one unit at print size.
    const weight = fill === black ? .3 : Math.min(.9, size * .024)
    return `<g aria-label="${escape(text)}" transform="translate(${x - anchor * width} ${y}) scale(${scale} ${-scale})"
      fill="${fill}" stroke="${fill}" stroke-width="${weight / scale}" stroke-linejoin="round">${row}</g>`
  }
  return {
    line,
    paths: () => [...definitions].map(([id, d]) => `<path id="${id}" d="${d}"/>`).join(''),
  }
}

function wrap(text: string, size: number) {
  const width = (s: string) => layout(s, 'body', size).width
  const rows: string[] = []
  let line = ''
  for (const word of text.split(' ')) {
    const next = line ? line + ' ' + word : word
    if (line && width(next) > 509) {
      rows.push(line)
      line = word
    } else line = next
  }
  // Pull one word down to keep short final lines with their neighbour.
  if (rows.length && width(line) < 512 * .24) {
    const previous = rows[rows.length - 1]
    const split = previous.lastIndexOf(' ')
    const longer = previous.slice(split + 1) + ' ' + line
    if (split > 0 && width(longer) < 511.5) {
      rows[rows.length - 1] = previous.slice(0, split)
      line = longer
    }
  }
  rows.push(line)
  return rows
}

function rules(print: SystemPrinting, caption: string, accent: string, line: ReturnType<typeof lettering>['line']) {
  const bottom = print.card.trash == null ? 770 : 716
  const first = 497
  for (let size = 32; size >= 20; size -= .5) {
    const primary = wrap(print.rule, size)
    const reward = print.reward ? wrap(print.reward, size) : []
    const step = Math.ceil(size * 1.21)
    const room = bottom - first - (primary.length + reward.length) * step - (reward.length ? 49 : 0)
    if (room < 0) continue
    let y = first + size + (reward.length ? Math.min(room * .24, 9) : 11)
    const row = (text: string) => {
      const value = line(text, 'body', 44, y, size, '#fffefa')
      y += step
      return value
    }
    let out = primary.map(row).join('')
    if (reward.length) {
      out += `<path d="M44 ${y + 3}H67L75 ${y - 5}H82M51 ${y + 11}H72L80 ${y + 3}H88" fill="none" stroke="${accent}" stroke-width="2.4"/>
        ${line('HARDWARE', 'label', 98, y + 10, 20, accent, 2.7)}
        <path d="M212 ${y + 3}H556" stroke="${accent}" stroke-width="1.3" opacity=".52"/>`
      y += 49
      out += reward.map(row).join('')
    } else {
      y += Math.max(17, Math.min(42, (bottom - y) * .46))
      if (y < bottom + 2)
        out += `<text x="44" y="${y}" fill="#d4d5d4" font-family="Georgia,Times New Roman,serif" font-size="25" font-style="italic">${escape(caption)}</text>`
    }
    return out
  }
  throw Error('Overdrive rules do not fit ' + print.card.id)
}

export function overdrive(print: SystemPrinting, painting: string, caption: string, serial: string, motion = '') {
  const { form, card } = print
  const agenda = form === 'agenda', upgrade = card.type === 'upgrade', contract = form === 'contract'
  const [ink, deep, dim, accent, paper] = inks[agenda ? 'agenda' : upgrade ? 'upgrade' : 'hardware']
  const { line, paths } = lettering()
  const rulesBlock = rules(print, caption, accent, line)
  const title = card.title.toUpperCase()
  const tx = agenda ? 144 : 68
  const size = Math.min(104, (agenda ? 409 : 485) * 106 / layout(title, 'title', 106).width)
  const typeWidth = agenda ? 147 : upgrade ? 167 : 192
  const corner = `<path d="M0 0H172L156 38H0Z" fill="${black}"/><path d="M125 11H156L148 27H117Z" fill="url(#dash)"/>`
  const stats = `
    <g transform="translate(${agenda ? 536 : 64} 63)">
      ${upgrade ? `<path d="M-47 -25L-3 -53L47 -29V24L0 52L-47 28Z" fill="${black}" stroke="${accent}" stroke-width="4"/>
        <path d="M-38 21V-20L-3 -43L37 -23" fill="none" stroke="${dim}" stroke-width="2"/>`
        : `<circle r="48" fill="${black}" stroke="${accent}" stroke-width="4"/>
        <circle r="39" fill="none" stroke="${dim}" stroke-width="1.5"/>
        <path d="M-50 10A51 51 0 0 1 -14 -49M49 -9A50 50 0 0 1 15 49" fill="none" stroke="${paper}" stroke-width="3"/>`}
      ${line(String(agenda ? card.advancement : card.cost), 'title', -1, 21, 68, white, 0, .5)}
    </g>
    ${agenda ? `<g transform="translate(59 380)">
      <path d="M-45 -24L0 -50L46 -24V24L0 52L-45 24Z" fill="${accent}" stroke="${black}" stroke-width="4"/>
      <path d="M-35 18V-18L0 -39L36 -19V18L0 39Z" fill="none" stroke="${black}" stroke-width="1.5"/>
      ${line(String(card.points), 'title', -2, 21, 65, black, 0, .5)}
    </g>` : ''}
    ${upgrade ? `<g transform="translate(536 771)">
      <path d="M-45 -33H45L34 39H-33Z" fill="${accent}" stroke="${black}" stroke-width="4"/>
      <path d="M-47 -35H47M-15 -45H15" fill="none" stroke="${accent}" stroke-width="7"/>
      ${line(String(card.trash), 'title', 0, 23, 57, black, 0, .5)}
    </g>` : `<path transform="translate(520 805)" d="M-9 -8L0 0L-9 8M4 -8L13 0L4 8M17 -8L26 0L17 8" fill="none" stroke="${accent}" stroke-width="3"/>`}`
  const labels = `
    ${agenda ? corner : `<g transform="translate(600 0) scale(-1 1)">${corner}</g>`}
    <path transform="translate(${agenda ? 15 : 493} 18) scale(.72)" d="M0 -12H28L12 13M-2 0H25" fill="none" stroke="${accent}" stroke-width="5.2"/>
    ${line('HEIST', 'label', agenda ? 47 : 522, 26, 20, paper, 3.4)}
    ${line(title, 'title', tx - 3, 421, size, dim, -.85)}
    ${line(title, 'title', tx - 1, 419, size, black, -.85)}
    ${line(title, 'title', tx, 417, size, white, -.85)}
    <path transform="translate(${tx - 19} ${414 - size * .35})" d="M0 -12L9 0L0 12L-9 0Z" fill="${accent}"/>
    <path d="M0 445H${typeWidth + 22}L${typeWidth} 484H0Z" fill="${accent}"/>
    ${line(card.type.toUpperCase(), 'label', 42, 474, 26, black, 2.2)}
    ${line('SYSTEM', 'label', typeWidth + 32, 474, 25, accent, 2.8)}
    <path d="M${typeWidth + 139} 465H${contract ? 424 : 541}" stroke="${dim}" stroke-width="1.5" opacity=".8"/>
    ${contract ? line('CONTRACT', 'label', 555, 473, 20, accent, 2.8, 1) : '<path d="M531 456H564L555 474H522Z" fill="url(#dash)"/>'}`
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 840" width="600" height="840">
    <title>${escape(card.title)} — ${form.toUpperCase()} · Heist</title><desc>${escape(card.text)}</desc>
    <defs>
      <clipPath id="card"><rect width="600" height="840" rx="24"/></clipPath>
      <linearGradient id="shade" x2="0" y2="1">
        <stop stop-color="#050c17" stop-opacity="0"/><stop offset=".34" stop-color="#050b12" stop-opacity=".28"/>
        <stop offset=".81" stop-color="${black}" stop-opacity=".99"/><stop offset="1" stop-color="${black}"/>
      </linearGradient>
      <linearGradient id="base" x1=".09" x2=".98" y1=".14" y2="1">
        <stop stop-color="${black}"/><stop offset=".35" stop-color="${black}"/><stop offset="1" stop-color="${ink}"/>
      </linearGradient>
      <clipPath id="foil"><path d="M300 840L600 638V840Z"/></clipPath>
      <pattern id="grid" width="9" height="9" patternUnits="userSpaceOnUse" patternTransform="rotate(25)">
        <circle cx="3" cy="3" r="1.65" fill="${accent}" opacity=".33"/>
      </pattern>
      <pattern id="dash" width="14" height="14" patternUnits="userSpaceOnUse" patternTransform="skewX(-30)">
        <rect width="6" height="14" fill="${accent}"/>
      </pattern>
      <linearGradient id="ink" x1="0" y1="0" x2="1" y2=".04">
        <stop stop-color="${accent}"/><stop offset=".62" stop-color="${dim}"/><stop offset="1" stop-color="${deep}"/>
      </linearGradient>
      ${paths()}
    </defs>
    <g clip-path="url(#card)">
      <rect width="600" height="840" fill="url(#base)"/>
      <image ${motion ? 'id="painting" ' : ''}width="600" height="488" preserveAspectRatio="xMidYMid slice" href="data:image/webp;base64,${painting}"/>${motion}
      <rect y="215" width="600" height="281" fill="url(#shade)"/>
      <path d="M0 0H600V9H435L424 15H218L198 8H0Z" fill="${black}"/>
      <path d="M0 196L20 134V245L0 307ZM600 230L573 298V383L600 335Z" fill="url(#grid)"/>
      <path d="M0 268L15 223V289L0 327ZM600 267L582 315V342L600 299Z" fill="${accent}" opacity=".82"/>
      <path d="M-1 300L11 272M601 335L579 388" fill="none" stroke="${black}" stroke-width="3"/>
      ${labels}
      <g clip-path="url(#foil)">
        <path transform="rotate(25)" d="${halftone}" stroke="${accent}" stroke-dasharray=".01 8.99"
          stroke-linecap="round" stroke-width="3.3" opacity=".142"/>
      </g>
      <path d="M397 840L600 727V840Z" fill="${dim}" opacity=".09"/>
      ${rulesBlock}
      <path d="M0 802H28L44 783H112L80 840H0Z" fill="url(#ink)"/>
      <path d="M0 805H30L44 787H72L43 840H0Z" fill="${accent}"/>
      <path d="M98 839L128 784H175L145 839Z" fill="url(#dash)"/>
      <text x="184" y="816" fill="${paper}" font-family="ui-monospace,Menlo,monospace" font-size="18" letter-spacing="1.7">${serial}</text>
      <path d="M299 809H435L446 798H474" stroke="${dim}" stroke-width="1.5" fill="none"/>
      <path d="M306 803H340L336 809H302Z" fill="${dim}"/><circle cx="477" cy="798" r="3.3" fill="${accent}"/>
      ${stats}
    </g>
  </svg>`
}
