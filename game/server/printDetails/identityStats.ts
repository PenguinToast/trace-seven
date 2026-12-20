import type { Card } from '../../catalog.ts'
import { corpRegistration } from './corpRegistration.ts'
import { runnerRegistration } from './runnerRegistration.ts'
import { costPath, scannedDesign } from './costInk.ts'

// The two nameplates use the same embossed digits and two-tier metal inset.
// Coordinates are relative to the deck size on the 750 × 1050 frame.
function rule(path: string, color: string, width: number, opacity: number) {
  return `<path d="${path}" stroke="${color}" stroke-width="${width}" opacity="${opacity}" fill="none"/>`
}

const silver = '<linearGradient id="idStats" x2="0" y2="1">' +
  '<stop stop-color="#fffffe"/><stop offset=".42" stop-color="#f6f4f0"/>' +
  '<stop offset=".46" stop-color="#d0cbcb"/><stop offset=".49" stop-color="#17151c"/>' +
  '<stop offset=".55" stop-color="#15151b"/><stop offset=".57" stop-color="#696878"/>' +
  '<stop offset=".96" stop-color="#dbdbe0"/><stop offset="1" stop-color="#eeeef0"/>' +
  '</linearGradient>'

const inset = (opaque: boolean) => `<path fill="url(#idStats)" fill-opacity="${opaque ? '1' : '.96'}" stroke="#181920" stroke-opacity=".85" ` +
  'stroke-width="2.9" d="M-42-28H35L44-19V82H-21L-42 61Z"/>' +
  rule('M-39 23V-25H34L41-18V22M-19 79H41V35', '#fff', 1.2, .74)

// Keep the faction tint and the reflections on the sloped rim.
const runnerRim =
  rule('M-49-36H39L55-20V92H-24L-49 67Z', '#17151a', 2.6, .73) +
  rule('M-46-32H37L50-19V88H-23L-46 65Z', '#fff', 1.75, .62)
const corpRim =
  rule('M-68-49H-53L-42-40H41L55-26V77L63 85V109', '#17141a', 2.3, .8) +
  rule('M-68-46H-54L-43-37H40L52-25M47-19V77L59 89', '#fff', 1.7, .6)

function digits(value: number, scale: number) {
  const text = String(value)
  return [...text].map((digit, i) => {
    const center = (i - (text.length - 1) / 2) * 33
    return `<path transform="translate(${center} 0) scale(${scale})" d="${costPath(digit)}"/>`
  }).join('')
}

function embossed(id: string, glyph: string, offset: number) {
  return `<defs><g id="${id}">${glyph}</g></defs>` +
    `<use href="#${id}" transform="translate(${offset} ${offset})" fill="#14141c" stroke="#14141c" stroke-width="1.8"/>` +
    `<use href="#${id}" fill="#fffdfa" stroke="#22222a" stroke-width="1.7" paint-order="stroke fill"/>`
}

const links = 'M111 60.8H102.8V34.4H130V60.8H123M136 47.8H144V74.5H117V47.8H124'

function linkPlate(c: Card) {
  const apex = c.faction === 'apex'
  // The link changes on Shaper and Criminal IDs. Use the surrounding
  // enamel's colors inside the rim so neither digit shows through the other.
  const shaper = c.faction === 'shaper'
  const plate = c.link === scannedDesign(c).link ? '' :
    '<radialGradient id="linkPlate" cy=".28" r=".8">' +
    `<stop stop-color="${shaper ? '#769244' : '#277898'}"/>` +
    `<stop offset="1" stop-color="${shaper ? '#22331e' : '#0e2e42'}"/></radialGradient>` +
    '<path fill="url(#linkPlate)" d="M29 120V49L54 24H156V86L122 120Z"/>'
  const trim = rule('M23 131H126L167 90V18', '#120f17', 3, apex ? .45 : .8) +
    rule('M24 126H124L162 88V18H52L23 47V124', '#fff', 1.7, apex ? .9 : .57) +
    rule('M29 120V49L54 24H156V86L122 120Z', '#121019', 2.6, .85)
  return plate + trim +
    '<g transform="translate(3 3)">' + rule(links, '#100f17', 5.2, .92) + '</g>' +
    rule(links, '#121019', 5.9, .75) + rule(links, '#fff', 3.4, 1) +
    `<g transform="translate(${c.link === 1 ? 66 : 68.5} 87)">` +
    embossed('idLink', digits(c.link, 1.48), 3.6) + '</g>'
}

export function identityStats(c: Card, code: string) {
  // Biotech's departments and SYNC's reverse inherit the front's values
  // in the catalog but have no printed inset. NSG used different frames.
  if (c.type !== 'identity' || code >= '26000' || code.includes('/')) return ''
  if (c.limit == null) throw Error('Missing printed influence limit: ' + code)
  const runner = c.side === 'runner'
  const { x, y, sx, sy } = runner ? runnerRegistration(c, code) : corpRegistration(code)
  return `<g transform="translate(${x} ${y}) scale(${sx * .4} ${sy * 419 / 1050})" fill-rule="evenodd" stroke-linejoin="round">` +
    (runner ? linkPlate(c) : '') +
    `<g transform="translate(${runner ? '675 943' : '65 942'})">` +
    silver + (runner ? runnerRim : corpRim) + inset(c.designer === 'reboot') +
    '<g transform="translate(1 0)" fill="#17151a">' + digits(c.minSize, .87) + '</g>' +
    '<g transform="translate(0 56)">' + embossed('idInfluence', digits(c.limit, .87), 2.7) + '</g></g></g>'
}
