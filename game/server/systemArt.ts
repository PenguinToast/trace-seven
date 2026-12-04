import { readFileSync, realpathSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { overdriveArt } from '../heist/overdrive.ts'
import { systemPrintings, type SystemPrinting } from '../heist/physical.ts'
import { illustration } from './overdriveMotion/index.ts'
import { overdrive } from './overdrive.ts'
import { systemIds, type System } from '../heist/systems.ts'
import type { Card } from '../catalog.ts'

// Each painting stays with its system when it changes hands. Stat placement
// follows the printed cards, while the rails identify the current form.
const captions: Record<System, string> = {
  switchboard: 'Every call goes through someone.',
  index: 'Nothing is ever truly misfiled.',
  voltage: 'The lights went out three blocks away.',
  salvage: '“They threw out the good parts.”',
  express: 'By the time they look up, it’s gone.',
  perimeter: 'Every boundary has a shift change.',
  backup: '“I always keep a second copy.”',
  probe: 'For a moment it looked right at me.',
  slipstream: '“Stay close. My light’s still green.”',
  workbench: '“I can fix it. Hold the light.”',
  haven: 'Even the rain can’t reach us here.',
  capacitor: '“One last spark. Make it count.”',
  crosslink: 'A shortcut between two skylines.',
  afterimage: '“You’ve seen me before.”',
}
const palettes = {
  agenda: { metal: '#d7aa54', dark: '#5f4a2d', shine: '#fff4c7', paper: '#f3eee3', trim: '#2d2a2b' },
  hardware: { metal: '#30bfc1', dark: '#095872', shine: '#c3fff3', paper: '#e5f4f6', trim: '#123541' },
  upgrade: { metal: '#eb7155', dark: '#81333a', shine: '#ffdbbd', paper: '#fbede5', trim: '#472436' },
}
type Palette = typeof palettes.agenda
const esc = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
const sans = 'Arial, Helvetica, sans-serif'
const serif = 'Georgia, Times New Roman, serif'

// Conservative widths for the system serif faces available in an offline
// SVG. Balance a short final line against its neighbour to avoid lone words.
function ems(text: string) {
  // The reward label is bold. Reserve the extra width before wrapping.
  let n = text.startsWith('Hardware — ') ? .6 : 0
  for (const c of text)
    n += /[ilI.,'! ]/.test(c) ? .29 : /[MW@%—]/.test(c) ? 1 : /[A-Z0-9&]/.test(c) ? .67 : .52
  return n
}
function wrap(text: string, size: number) {
  const lines: string[] = []
  let line = ''
  const fits = (s: string) => ems(s) * size <= 492
  for (const word of text.split(' ')) {
    if (line && !fits(line + ' ' + word)) {
      lines.push(line)
      line = word
    } else line = line ? line + ' ' + word : word
  }
  if (lines.length && !line.includes(' ')) {
    const last = lines.length - 1
    const split = lines[last].lastIndexOf(' ')
    const longer = lines[last].slice(split + 1) + ' ' + line
    if (split > 0 && fits(longer)) {
      lines[last] = lines[last].slice(0, split)
      line = longer
    }
  }
  lines.push(line)
  return lines
}

function rules({ card: c, system, rule, reward: boon }: SystemPrinting, { dark }: Palette) {
  // Separate the future hardware reward from the current card's ability.
  // Leave the lower right corner clear on upgrades for the trash cost.
  const bottom = c.type === 'upgrade' ? 735 : 767
  let size = 29
  const flow = () => {
    const first = wrap(rule, size)
    const reward = boon ? wrap('Hardware — ' + boon, size) : []
    const step = size + 5
    const end = 501 + (first.length + reward.length) * step + (reward.length ? 12 : 0)
    return { first, reward, step, end }
  }
  let block = flow()
  while (block.end > bottom && size > 22) {
    size--
    block = flow()
  }
  const { first, reward, step, end } = block
  let y = 501
  const row = (s: string) => {
    y += step
    const t = esc(s).replace(/^Hardware — /, '<tspan font-weight="bold" fill="#155463">Hardware — </tspan>')
    return `<text x="52" y="${y}">${t}</text>`
  }
  const primary = first.map(row).join('')
  if (reward.length) y += 12
  const divider = reward.length
    ? `<path d="M52 ${y}H545" stroke="${dark}" stroke-width="1.5" opacity=".32"/>`
    : ''
  const secondary = reward.map(row).join('')
  const flavor = !reward.length && end + 55 <= bottom
    ? `<text x="52" y="${end + 54}" font-size="25" font-style="italic" fill="${dark}">${esc(captions[system])}</text>`
    : ''
  return `<g data-print="body" font-family="${serif}" font-size="${size}" fill="#182028">${primary}${divider}${secondary}${flavor}</g>`
}

function frameDefs({ metal, dark, shine, paper, trim }: Palette) {
  return `<defs>
    <linearGradient id="metal" x1="0" x2="1" y1="0" y2=".87">
      <stop stop-color="${shine}"/><stop offset=".18" stop-color="${metal}"/>
      <stop offset=".39" stop-color="${dark}"/><stop offset=".67" stop-color="${metal}"/>
      <stop offset=".85" stop-color="${shine}"/><stop offset="1" stop-color="${dark}"/>
    </linearGradient>
    <linearGradient id="rim" x1="0" y1="0" x2="1" y2=".18">
      <stop stop-color="${trim}"/><stop offset=".32" stop-color="${metal}"/>
      <stop offset=".63" stop-color="${shine}"/><stop offset="1" stop-color="${dark}"/>
    </linearGradient>
    <linearGradient id="paper" x2=".8" y2="1">
      <stop stop-color="#fffefb"/><stop offset="1" stop-color="${paper}"/>
    </linearGradient>
    <radialGradient id="ceramic" cx=".33" cy=".22" r=".83">
      <stop stop-color="#fff"/><stop offset=".76" stop-color="${paper}"/><stop offset="1" stop-color="${shine}"/>
    </radialGradient>
    <radialGradient id="socket" cy=".22" r=".86"><stop stop-color="#394553"/><stop offset="1" stop-color="#0a111a"/></radialGradient>
    <pattern id="etch" width="8" height="8" patternUnits="userSpaceOnUse">
      <path d="M0 8L8 0" stroke="${dark}" opacity=".075"/>
    </pattern>
    <pattern id="hex" width="54" height="31.18" patternUnits="userSpaceOnUse">
      <path d="M0 15.59L9 0H27L36 15.59L27 31.18H9ZM36 15.59H54" fill="none" stroke="${shine}" stroke-width="1.5"/>
    </pattern>
    <clipPath id="card"><rect width="600" height="840" rx="24"/></clipPath>
  </defs>`
}

// Mirrored die-cut rails give each type a different silhouette at table size.
function rails(c: Card, p: Palette) {
  const { trim, dark, shine, metal } = p
  let rail: string
  if (c.type === 'agenda') {
    rail = `<path d="M0 287L18 298L18 354L47 373V423L73 442V797H0Z" fill="${dark}"/>
      <path d="M0 287L18 298L18 354L47 373V423L73 442V797H0Z" fill="url(#hex)" opacity=".28"/>
      <path d="M2 282L20 295V351L50 371V421L76 440V788" stroke="${shine}" stroke-width="3" fill="none"/>
      <path d="M7 364L28 379V419L47 432" fill="none" stroke="${metal}" stroke-width="5"/>
      <path d="M17 497V706" stroke="${metal}" stroke-width="3"/><circle cx="17" cy="710" r="5" fill="${shine}"/>`
  } else if (c.type === 'upgrade') {
    rail = `<path d="M0 262L17 280V339L34 357V398L54 418V790H0Z" fill="url(#rim)"/>
      <path d="M0 329L15 344V395L42 422V790H0Z" fill="${dark}"/>
      <path d="M3 287L12 296V342L30 360V404L49 423" fill="none" stroke="${shine}" stroke-width="3"/>
      <path d="M2 419L24 441M2 433L24 455M2 447L24 469" stroke="${shine}" stroke-width="6" opacity=".75"/>
      <path d="M14 491V687L24 698V751M21 490V636" stroke="${metal}" stroke-width="3" fill="none"/>
      <circle cx="24" cy="754" r="4" fill="${shine}"/>`
  } else {
    const vents = Array.from({ length: 7 }, (_, n) =>
      `<path d="M4 ${544 + n * 13}h20" stroke="${metal}" stroke-width="5"/>`).join('')
    rail = `<path d="M0 320H12L31 339V409L61 439V790H0Z" fill="url(#rim)"/>
      <path d="M2 334H11L24 348V412L54 442" stroke="${shine}" stroke-width="3" fill="none"/>
      <path d="M0 514H16L28 526V648L16 660H0Z" fill="${trim}" stroke="${shine}" stroke-width="2"/>
      ${vents}<circle cx="14" cy="404" r="5" fill="${trim}" stroke="${shine}" stroke-width="2"/>`
  }
  return `<g id="side">${rail}</g><use href="#side" transform="translate(600) scale(-1 1)"/>`
}

function badges(c: Card, { trim, shine, metal, dark }: Palette) {
  if (c.type === 'agenda') return `
    <g transform="translate(536 65)">
      <circle r="52" fill="${trim}" stroke="${shine}" stroke-width="2"/>
      <circle r="46" fill="url(#ceramic)" stroke="url(#metal)" stroke-width="4"/>
      <circle r="38" fill="none" stroke="${dark}" stroke-dasharray="2 6" stroke-width="3"/>
      <text y="20" fill="${trim}" font-size="57">${c.advancement}</text>
    </g>
    <g transform="translate(68 392)">
      <path d="M-47 -29L0 -54L47 -29V29L0 54L-47 29Z" fill="${trim}" stroke="${shine}" stroke-width="3"/>
      <path d="M-40 -25L0 -47L40 -25V25L0 47L-40 25Z" fill="url(#ceramic)" stroke="${metal}" stroke-width="4"/>
      <text y="21" fill="${trim}" font-size="61">${c.points}</text>
    </g>`
  if (c.type === 'hardware') return `
    <g transform="translate(65 65)">
      <circle r="54" fill="url(#metal)" stroke="${trim}" stroke-width="3"/>
      <circle r="46" fill="url(#socket)" stroke="${shine}" stroke-width="2"/>
      <path d="M-34 12A36 36 0 1 1 34 12" fill="none" stroke="${metal}" stroke-width="3"/>
      <path d="M-26 25A36 36 0 0 0 26 25" fill="none" stroke="${shine}" stroke-width="4" stroke-dasharray="4 7"/>
      <text y="19" fill="white" font-size="54">${c.cost}</text>
    </g>`
  return `
    <g transform="translate(60 65)">
      <path d="M-47 -29L0 -55L47 -29V24L0 52L-47 24Z" fill="url(#metal)" stroke="${trim}" stroke-width="3"/>
      <path d="M-39 -24L0 -46L39 -24V20L0 43L-39 20Z" fill="url(#socket)" stroke="${shine}" stroke-width="2"/>
      <text y="17" fill="white" font-size="56">${c.cost}</text>
    </g>
    <g transform="translate(543 756)">
      <path d="M-48 -25H-29M-53 -12H-31M-42 1H-28" fill="none" stroke="${trim}" stroke-width="4"/>
      <path d="M-34 -28H34L27 36H-27Z" fill="url(#ceramic)" stroke="${trim}" stroke-width="5"/>
      <path d="M-41 -32H41M-13 -42H13" stroke="${trim}" stroke-width="7"/>
      <text y="21" fill="${trim}" font-size="48">${c.trash}</text>
    </g>`
}

// Use explicit small capitals so the heading is consistent when the
// platform does not synthesize small-caps inside a standalone SVG.
function title(c: Card, { dark, trim }: Palette) {
  const agenda = c.type === 'agenda'
  const x = agenda ? 26 : 133
  const bar = agenda ? 'M0 25H500L482 77H0Z' : 'M131 25H600V77H110L99 65Z'
  const text = c.title.split(' ').map(w =>
    `<tspan font-size="43">${esc(w[0])}</tspan>${esc(w.slice(1).toUpperCase())}`).join(' ')
  return `<path d="${bar}" fill="${trim}" transform="translate(0 5)" opacity=".65"/>
    <path d="${bar}" fill="url(#paper)" stroke="${dark}" stroke-width="2"/>
    <path d="M${x} 52l8 -9 8 9 -8 9Z" fill="${trim}"/>
    <text x="${x + 26}" y="64" font-family="${serif}" font-size="33" font-weight="bold" letter-spacing="1.1" fill="#161b20">${text}</text>`
}

function serial({ system, form }: SystemPrinting) {
  return 'H' + String(systemIds.indexOf(system) + 1).padStart(2, '0') + ' / ' + form[0].toUpperCase()
}

function face(print: SystemPrinting, painting: string) {
  const { card: c, form } = print
  const agenda = form === 'agenda', rig = form === 'hardware', contract = form === 'contract'
  const p = agenda ? palettes.agenda : rig ? palettes.hardware : palettes.upgrade
  const { dark, metal, shine, trim } = p
  const stamp = serial(print)
  const panel = rig ? 'M57 446H545L565 466V795H35V468Z' : 'M35 446H545L565 466V795H35Z'
  const type = c.type.toUpperCase()
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 840" width="600" height="840">
    <title>${esc(c.title)} — ${type} · Heist</title>
    ${frameDefs(p)}
    <g clip-path="url(#card)">
      <rect width="600" height="840" fill="url(#metal)"/>
      <image x="0" y="63" width="600" height="406" preserveAspectRatio="xMidYMid slice" href="data:image/webp;base64,${painting}"/>
      <path d="M0 64V0H600V64" fill="url(#rim)"/>
      <path d="M13 12H210L219 21H351L361 12H583" fill="none" stroke="${shine}" opacity=".62" stroke-width="2"/>
      <path d="M233 13H342" stroke="${trim}" stroke-dasharray="3 5" stroke-width="6"/>
      ${rails(c, p)}
      ${title(c, p)}
      <path d="${panel}" fill="url(#paper)" stroke="${dark}" stroke-width="2"/>
      <path d="${panel}" fill="url(#etch)"/>
      <g opacity=".055" transform="translate(398 659) rotate(-13)" fill="none" stroke="${dark}">
        <circle r="95" stroke-width="6"/><circle r="82" stroke-dasharray="5 8" stroke-width="4"/>
        <path d="M-46 -43H40L-17 55M-30 -3H45" stroke-width="19"/>
      </g>
      <g font-family="${sans}">
        <text x="52" y="484" font-size="26" fill="${trim}" font-weight="bold" letter-spacing=".8">${type}<tspan font-weight="normal"> · System</tspan></text>
        ${contract ? `<text x="542" y="483" text-anchor="end" font-size="19" font-weight="bold" letter-spacing="1.5" fill="${dark}">CONTRACT</text>` : ''}
        <path d="M52 498H545" stroke="${metal}" stroke-width="3"/>
        <path d="M52 498H151L159 502H211" fill="none" stroke="${dark}" stroke-width="4"/>
        ${rules(print, p)}
        <path d="M0 784H518L555 807H600V840H0Z" fill="${trim}"/>
        <path d="M0 784H518L555 807H600" fill="none" stroke="${shine}" stroke-width="3"/>
        <g text-anchor="middle" font-weight="bold">${badges(c, p)}</g>
        <path d="M36 800H61L47 824M34 811H60" fill="none" stroke="${shine}" stroke-width="5"/>
        <text x="77" y="821" font-size="22" letter-spacing="3.3" fill="${shine}" font-weight="bold">HEIST</text>
        <text x="514" y="820" font-size="19" font-weight="bold" letter-spacing="2" fill="${shine}" text-anchor="end">${stamp}</text>
      </g>
      <rect x="2" y="2" width="596" height="836" rx="23" fill="none" stroke="${trim}" stroke-width="4"/>
    </g>
  </svg>`
}

// All paths and text are sourced from the fixed scenario catalog. These
// files never depend on a player, a deck import, or a URL from the request.
export const systemArt = new Map<string, string>()
for (const id of systemIds) {
  const path = fileURLToPath(new URL('../public/heist-art/' + id + '.webp', import.meta.url))
  if (realpathSync(path) !== path) throw Error('Unexpected symlink in system art: ' + id)
  const painting = readFileSync(path).toString('base64')
  const motion = illustration(id)
  for (const print of systemPrintings) {
    if (print.system !== id) continue
    systemArt.set(print.card.art, face(print, painting))
    systemArt.set(overdriveArt(print.card.id), overdrive(print, painting, captions[id], serial(print)))
    systemArt.set(overdriveArt(print.card.id, true), overdrive(print, painting, captions[id], serial(print), motion))
  }
}
