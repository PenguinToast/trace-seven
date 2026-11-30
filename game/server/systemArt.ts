import { readFileSync } from 'node:fs'
import { heistCards } from '../heist/physical.ts'
import { systemIds, type System } from '../heist/systems.ts'
import type { Card } from '../catalog.ts'

// Each system keeps its painting when it changes hands. Set the type, stats
// and rules from the catalog so the printed card cannot drift from its text.
const captions: Record<System, string> = {
  switchboard: 'Every call goes through someone.',
  index: 'Nothing is ever truly misfiled.',
  voltage: 'The lights went out three blocks away.',
  salvage: '“They threw out the good parts.”',
  express: 'By the time they look up, it’s gone.',
  perimeter: 'Every boundary has a shift change.',
  backup: '“I always keep a second copy.”',
  probe: 'For a moment it looked right at me.',
}
const schemes = {
  agenda: { rim: '#c48c3c', ink: '#503618', edge: '#ffdc92', plate: '#fbf4df', trim: '#393733' },
  hardware: { rim: '#268997', ink: '#164755', edge: '#8ceadc', plate: '#eaf9f6', trim: '#153846' },
  upgrade: { rim: '#b15543', ink: '#552722', edge: '#ffaf8c', plate: '#fdf0e4', trim: '#462832' },
}
const esc = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
const sans = 'Arial, Helvetica, sans-serif'
const serif = 'Georgia, Times New Roman, serif'

// Conservative text widths for an offline SVG. Browser fonts may differ.
// Fit the long Ghost Probe agenda without making short cards use small type.
function linesFor(s: string, size: number) {
  const width = (s: string) => [...s].reduce((n, c) =>
    n + (/[ilI.,'! ]/.test(c) ? 0.29 : /[MW@%]/.test(c) ? 0.94 : /[A-Z0-9]/.test(c) ? 0.68 : 0.52), 0)
  const lines: string[] = []
  for (const para of s.split('\n')) {
    let line = ''
    for (const word of para.split(' ')) {
      const next = line ? line + ' ' + word : word
      if (line && width(next) * size > 483) {
        lines.push(line)
        line = word
      } else line = next
    }
    if (line) lines.push(line)
  }
  return lines
}

function face(c: Card, id: System, painting: string) {
  const agenda = c.type === 'agenda', runner = c.side === 'runner'
  const { rim, ink, edge, plate, trim } = agenda ? schemes.agenda : runner ? schemes.hardware : schemes.upgrade
  const variant = agenda ? 'A' : runner ? 'H' : c.id.includes('_contract_') ? 'C' : 'U'
  const stamp = 'H' + String(systemIds.indexOf(id) + 1).padStart(2, '0') + ' / ' + variant
  const first = agenda ? 36 : 124
  const head = agenda ? 'M11 24H472L502 50L478 76H11Z' : 'M123 24H589V76H123L100 50Z'
  const cut = runner ? 'M40 439H576V758L548 786H24V458Z' : 'M24 440H552L576 464V786H47L24 763Z'
  const upgrade = c.type === 'upgrade'
  const type = c.type.toUpperCase()
  let size = 30
  let lines = linesFor(c.text, size)
  while (lines.length * (size + 4) > 240 && size > 23) lines = linesFor(c.text, --size)
  const dy = size + 4, firstY = 510 + size
  const body = lines.map((line, i) =>
    `<text x="53" y="${firstY + i * dy}">${esc(line).replace(/^Hardware — /, '<tspan font-weight="bold">Hardware — </tspan>')}</text>`).join('')
  const flavorY = firstY + lines.length * dy + 13
  const flavor = flavorY < 761
    ? `<text x="53" y="${flavorY}" font-size="25" font-style="italic" fill="${ink}">${esc(captions[id])}</text>`
    : ''
  const score = agenda ? `
    <g transform="translate(537 59)">
      <circle r="49" fill="${trim}" stroke="${edge}" stroke-width="3"/>
      <circle r="41" fill="${plate}" stroke="${ink}" stroke-width="2"/>
      <text y="19" font-size="58" font-weight="bold" fill="${ink}">${c.advancement}</text>
    </g>
    <g transform="translate(75 397)">
      <path d="M-45 -26L0 -49L45 -26V28L0 52L-45 28Z" fill="${plate}" stroke="${trim}" stroke-width="6"/>
      <path d="M-36 -19L0 -39L36 -19V21L0 41L-36 21Z" fill="none" stroke="${rim}" stroke-width="3"/>
      <text y="21" font-size="59" font-weight="bold" fill="${ink}">${c.points}</text>
    </g>` : `
    <g transform="translate(61 60)">
      <circle r="49" fill="${trim}" stroke="${edge}" stroke-width="3"/>
      <circle r="40" fill="#17232d" stroke="${rim}" stroke-width="4"/>
      <path d="M-25 -27A37 37 0 0 1 25 -27M-25 27A37 37 0 0 0 25 27" stroke="${edge}" fill="none" stroke-width="3"/>
      <text y="19" font-size="55" font-weight="bold" fill="white">${c.cost}</text>
    </g>`
  const trash = upgrade ? `
    <g transform="translate(548 756)">
      <path d="M-37 -31H37L30 35H-30Z" fill="${plate}" stroke="${trim}" stroke-width="5"/>
      <path d="M-46 -34H46M-14 -44H14" stroke="${trim}" stroke-width="8"/>
      <text y="21" font-size="48" font-weight="bold" fill="${ink}">${c.trash}</text>
    </g>` : ''
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 600 840" width="600" height="840">
  <title>${esc(c.title)} — ${type} · Heist</title>
  <defs>
    <linearGradient id="rail" x2="0.9" y2="1">
      <stop stop-color="${trim}"/><stop offset=".35" stop-color="${rim}"/>
      <stop offset=".62" stop-color="${edge}"/><stop offset="1" stop-color="${trim}"/>
    </linearGradient>
    <linearGradient id="paper" x2="0.6" y2="1">
      <stop stop-color="#fffef9"/><stop offset="1" stop-color="${plate}"/>
    </linearGradient>
    <pattern id="hatch" width="9" height="9" patternUnits="userSpaceOnUse">
      <path d="M-1 1L1 -1M0 9L9 0M8 10L10 8" stroke="${ink}" stroke-width=".7" fill="none"/>
    </pattern>
    <clipPath id="shell"><rect width="600" height="840" rx="27"/></clipPath>
  </defs>
  <g clip-path="url(#shell)">
    <rect width="600" height="840" fill="${trim}"/>
    <rect x="6" y="6" width="588" height="828" rx="22" fill="url(#rail)"/>
    <rect x="14" y="11" width="572" height="817" rx="17" fill="${trim}"/>
    <image x="14" y="63" width="572" height="405" preserveAspectRatio="xMidYMid slice" href="data:image/webp;base64,${painting}"/>
    <path d="M8 352H23V423L54 453H20V774H8ZM592 327H577V410L554 433H578V766H592Z" fill="url(#rail)"/>
    <path d="M10 13H378M408 13H572M10 783H19M580 783H591" stroke="${edge}" stroke-width="3"/>
    <path d="${head}" fill="${plate}" stroke="${ink}" stroke-width="3"/>
    <path d="M${first} 50l8 -9 8 9 -8 9Z" fill="${ink}"/>
    <text x="${first + 26}" y="63" font-family="${serif}" font-size="38" font-weight="bold" fill="#17181c">${esc(c.title)}</text>
    <path d="${cut}" fill="url(#paper)" stroke="${rim}" stroke-width="4"/>
    <path d="${cut}" fill="url(#hatch)" opacity=".055"/>
    <g font-family="${sans}">
      <text x="53" y="482" font-size="26" font-weight="bold" letter-spacing=".7" fill="${ink}">${type} · SYSTEM</text>
      <path d="M53 494H532" stroke="${rim}" stroke-width="3"/>
      <path d="M53 494H160" stroke="${trim}" stroke-width="5"/>
      <g text-anchor="middle">${score}${trash}</g>
      <g font-family="${serif}" font-size="${size}" fill="#17191d">${body}${flavor}</g>
      <path d="M33 810l12 -12 12 12 -12 12Z M57 810h14" fill="none" stroke="${edge}" stroke-width="3.4"/>
      <text x="83" y="818" font-size="21" letter-spacing="3" font-weight="bold" fill="${edge}">HEIST</text>
      <text x="574" y="817" text-anchor="end" font-size="19" letter-spacing="2" fill="${plate}">${stamp}</text>
    </g>
  </g></svg>`
}

// All paths and text are sourced from the fixed scenario catalog. These
// files never depend on a player, a deck import, or a URL from the request.
export const systemArt = new Map<string, string>()
for (const id of systemIds) {
  const painting = readFileSync(new URL('../public/heist-art/' + id + '.webp', import.meta.url)).toString('base64')
  for (const card of heistCards) {
    if (card.id.endsWith('_' + id)) systemArt.set(card.art, face(card, id, painting))
  }
}
