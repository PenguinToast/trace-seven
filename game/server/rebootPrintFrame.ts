import type { Card } from '../catalog.ts'
import { overprint, xml } from './printFrame.ts'
import { rebootScene } from './rebootScene.ts'

const accents: Record<string, string> = {
  anarch: '#ff6745', criminal: '#5ad6fe', shaper: '#82eb8b', haas_bioroid: '#b99aff',
  jinteki: '#ff5169', nbn: '#ffd249', weyland_consortium: '#58dab9',
  mako: '#eb94c3', adam: '#ffca75', apex: '#fb8761', sunny_lebeau: '#b6bef9',
}

// Crops from the original scans supplied with the checkout. Keep the
// illustration, never the old numbers, lettering or frame of a variant.
const crops: Record<string, string> = {
  ice: '62 239 196 116', resource: '48 54 202 119', event: '47 62 221 131',
  operation: '38 79 227 134', agenda: '23 83 217 128', identity: '38 66 230 136',
  program: '64 49 201 119', asset: '71 36 209 124', upgrade: '65 52 202 119', hardware: '65 51 212 125',
}
function illustration(c: Card, accent: string, scan?: string) {
  if (!scan) return rebootScene(c, accent)
  const crop = c.id === 'reboot_cerebral_overwriter' ? '64 71 198 117' : crops[c.type]
  if (!crop) throw Error('Missing Reboot illustration crop ' + c.id)
  return '<svg width="284" height="168" viewBox="' + crop + '" preserveAspectRatio="xMidYMid slice">' +
    '<image width="300" height="419" preserveAspectRatio="none" href="' + scan + '"/></svg>'
}

type Fields = Parameters<typeof overprint>[0]
type Labels = { title: string; type: string; prose: string; faction: string }
// This is a separate edition. Every face, including every badge and
// influence pip, is drawn from its own card record in the active language.
export function rebootFace(c: Card, code: string, locale: string, large: boolean, labels: Labels, scan?: string) {
  const accent = accents[c.collaboration?.[0] ?? c.faction] ?? '#b5d4df'
  const fields: Fields = []
  const add = (name: string, value: string, box: [number, number, number, number], size: number,
    align: 'center' | 'left' | 'right' = 'left', reversed = true) => {
    if (value) fields.push([name, { box, size, reversed, align, middle: true }, value])
  }
  const dark = '#0b1724'
  const parts = [
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 419" width="' + (large ? 750 : 300) +
    '" height="' + (large ? 1050 : 419) + '" xml:lang="' + locale + '" lang="' + locale + '">' +
    '<title>' + xml(labels.title) + '</title>',
    '<defs><linearGradient id="foil" x2="1" y2=".6"><stop stop-color="' + accent +
    '"/><stop offset=".62" stop-color="#ecf7ff"/><stop offset="1" stop-color="' + (accents[c.collaboration?.[1] ?? ''] ?? accent) + '"/></linearGradient>' +
    '<linearGradient id="stock" x2=".3" y2="1"><stop stop-color="#fffefa"/><stop offset="1" stop-color="#e3eaf0"/></linearGradient></defs>',
    '<rect width="300" height="419" rx="11" fill="' + dark + '"/>' +
    '<rect x="4.5" y="4.5" width="291" height="410" rx="8" fill="none" stroke="' + accent + '" stroke-opacity=".6"/>',
    '<svg x="8" y="50" width="284" height="168" overflow="hidden">' + illustration(c, accent, scan) + '</svg>',
    '<path fill="url(#foil)" d="M8 48h255l4-4h25v7H8ZM8 215h223l4-4h57v7H8Z"/>' +
    '<path fill="url(#stock)" d="M10 243H290V373L277 386H23L10 373Z"/>' +
    '<path d="M10 258v-15H290v15M18 382l5 5h254l5-5" fill="none" stroke="url(#foil)" stroke-width="2"/>',
  ]
  function badge(value: number | string, name: string, x: number, y: number, angular = false) {
    parts.push('<g transform="translate(' + x + ' ' + y + ')" fill="' + dark + '" stroke="url(#foil)" stroke-width="2">' +
      (angular ? '<path d="M-21-17H11L21-7V17H-11L-21 7Z"/>' : '<circle r="20"/><circle r="16.5" stroke-opacity=".35" stroke-width=".7"/>') + '</g>')
    add(name, String(value), [x - 17, y - 16, 34, 32], 23, 'center')
  }
  const identity = c.type === 'identity', agenda = c.type === 'agenda'
  const left = !identity && !agenda ? 59 : 15
  const right = agenda ? 238 : 286
  const title = labels.title.replace(/ \(Reboot\)$/, '')
  const unique = c.unique && !identity ? '◆ ' : ''
  add('title', unique + title, [left, 7, right - left, 36], 17.5)
  add('type', labels.type, [15, 219, 270, 22], 12)
  const strength = c.type === 'ice' || c.strength !== null
  add('rules', labels.prose, [20, 249, 260, strength || c.trash !== null ? 113 : 129], 15, 'left', false)
  if (agenda) {
    badge(c.advancement ?? 'X', 'advancement', 268, 29, true)
    badge(c.points ?? 'X', 'points', 268, 72)
  } else if (!identity) badge(c.cost ?? 'X', 'cost', 32, 29)
  if (strength) badge(c.strength ?? 'X', 'strength', 32, 384, true)
  if (c.trash !== null) {
    parts.push('<path fill="' + dark + '" stroke="url(#foil)" stroke-width="2" d="M241 368h48v30h-38l-10-10Z"/>')
    add('trash', '[trash] ' + c.trash, [243, 369, 43, 26], 17, 'center')
  }
  if (c.memory !== null || identity && c.side === 'runner') {
    parts.push('<path fill="' + dark + '" d="M8 51h49v14l-8 8H8Z"/>')
    add('capacity', identity ? c.link + '[link]' : c.memory + '[mu]', [12, 51, 38, 21], 15, 'center')
  }
  if (identity && !code.includes('/')) {
    parts.push('<path fill="' + dark + '" d="M217 190h75v25h-86v-14Z"/>')
    add('deckbuilding', c.minSize + ' / ' + (c.limit ?? '∞'), [215, 191, 72, 23], 17, 'center')
  }
  if (c.influence !== null && !identity) {
    for (let i = 0; i < Math.max(5, c.influence); i++)
      parts.push('<circle cx="' + (229 - (Math.max(5, c.influence) - 1 - i) * 9) + '" cy="395" r="3" stroke="' + accent +
        '" fill="' + (i < c.influence ? accent : 'none') + '"/>')
  }
  add('faction', labels.faction, [59, 388, c.collaboration ? 143 : 112, 13], 10.5)
  add('edition', 'REBOOT  /  ' + code, [59, 400, 85, 12], 8)
  add('credit', c.artist, [145, 400, 92, 12], 8, 'right')
  parts.push(overprint(fields), '</svg>')
  return parts.join('')
}
