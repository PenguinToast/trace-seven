import { readFileSync } from 'node:fs'
import { cards, type Card } from '../catalog.ts'
import { historicalPrint } from '../historicalPrints.ts'
import { common } from '../ui/i18n/common.ts'
import { translated } from '../ui/i18n/messages.ts'
import { checkoutMediaPath } from './mediaManifest.ts'

const byCode = new Map(Object.values(cards).map(c => [c.code, c]))
type Locale = typeof translated[number]
const packs = new Map<Locale, Record<string, string>>()
const accents: Record<string, string> = {
  anarch: '#ff9855', criminal: '#70c9ff', shaper: '#78e4a1', haas_bioroid: '#c0a6ff',
  jinteki: '#ff787f', nbn: '#ffd25e', weyland_consortium: '#94d686',
}
const escape = (s: string) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
const width = (s: string) => Array.from(s).reduce((n, c) =>
  n + (/[il.,:’'! ]/.test(c) ? .31 : /[mwMW@]|[^\u0000-\u04ff]/u.test(c) ? 1 : .61), 0)

// Preserve ability boundaries. Spaces separate words, CJK characters can
// wrap individually. SVG textLength also bounds lines on fallback fonts.
function panel(value: string, y: number, height: number, max: number, bold = false) {
  if (!value) return ''
  for (let size = max; size >= 5; size -= .5) {
    const lines: string[] = []
    for (const part of value.split('\n')) {
      let line = ''
      for (const token of part.match(/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]|[^\s\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}]+|\s+/gu) ?? []) {
        if (line.trim() && width(line + token) * size > 268) {
          lines.push(line.trim())
          line = ''
        }
        line += token
      }
      if (line.trim()) lines.push(line.trim())
    }
    // Prefer a single-line title to a stranded trailing word or character
    // when a modest reduction in type size is enough.
    if (bold && lines.length > 1 && size > max * .8 && width(value) * max * .8 <= 268) continue
    if (lines.length * size * 1.25 > height) continue
    const baseline = y + (height - lines.length * size * 1.25) / 2 + size
    return lines.map((s, i) => `<text x="16" y="${baseline + i * size * 1.25}" font-size="${size}" font-weight="${bold ? 700 : 500}" textLength="${Math.min(267, width(s) * size)}" lengthAdjust="spacingAndGlyphs">${escape(s)}</text>`).join('')
  }
  throw Error('Historical rules exceed panel')
}

// FFG frames put the illustration in different places. The lower half
// of ice contains the picture. Programs carry a cost and memory badge.
function windowFor(c: Card) {
  switch (c.type) {
    case 'ice': return '56 224 208 180'
    case 'program': return '33 69 232 103'
    case 'identity': return c.side === 'runner' ? '26 63 242 122' : '26 72 242 203'
    case 'agenda': return '49 56 195 139'
    case 'asset': case 'upgrade': return '61 18 191 171'
    case 'hardware': case 'resource': return '38 69 215 106'
    default: return '32 75 236 140'
  }
}

export function historicalArt(path: string) {
  const match = /^\/historical\/([\w-]+)\/(\d{5}(?:\/\d+)?)\.svg$/.exec(path)
  if (!match) return
  const locale = match[1] === 'en' ? 'en' : translated.find(l => l === match[1]), code = match[2]
  if (!locale || historicalPrint(locale, code) !== path) return
  const [base, reverse] = code.split('/')
  const design = byCode.get(base)!
  const c = reverse ? { ...design, ...design.faces[Number(reverse) - 1] } : design
  if (locale !== 'en' && !packs.has(locale)) packs.set(locale, JSON.parse(readFileSync(new URL('../data/languages/' + locale + '.json', import.meta.url), 'utf8')))
  const pack = locale === 'en' ? undefined : packs.get(locale)!
  const label = (s: string) => locale === 'en' ? s[0].toUpperCase() + s.slice(1) : common[s]?.[translated.indexOf(locale)] ?? pack![s] ?? pack![s[0].toUpperCase() + s.slice(1)] ?? s
  const field = (s: 'title' | 'text') => !pack ? c[s] : pack['local/' + code + '/' + s] ?? pack['print/' + code + '/' + s]
  const title = field('title')
  const rules = field('text') ?? (c.text ? undefined : '')
  if (!title || rules === undefined) throw Error('Missing historical face: ' + locale + ' ' + code)
  const glyphs: Record<string, string> = {
    credit: '₡', 'recurring-credit': '↻₡', subroutine: '↳', click: '◷',
    mu: label('MU'), link: label('Link'), trash: label('Trash'), interrupt: '↯',
  }
  const text = rules.replace(/\[([a-z-]+)\]/g, (key, s) => glyphs[s] ?? key)
  const stats = [
    c.type === 'identity' ? [c.minSize, c.limit ?? '∞'].join(' / ') : '',
    c.type === 'identity' && c.side === 'runner' ? label('Link') + ' ' + c.link : '',
    c.type === 'agenda' ? [c.advancement ?? 'X', c.points ?? 'X'].join(' / ') : '',
    !['identity', 'agenda'].includes(c.type) ? (c.cost ?? 'X') + '₡' : '',
    c.memory != null ? c.memory + ' ' + label('MU') : '',
    c.strength != null ? label('Strength') + ' ' + c.strength : '',
    c.trash != null ? label('Trash') + ' ' + c.trash + '₡' : '',
    c.influence ? '●'.repeat(c.influence) : '',
  ].filter(Boolean).join('  ·  ')
  const accent = accents[c.faction] ?? '#c6d3dd'
  const image = readFileSync(checkoutMediaPath(c.art)).toString('base64')
  const mime = c.art.endsWith('jpg') ? 'jpeg' : c.art.split('.').pop()
  const ice = c.type === 'ice'
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 418" width="600" height="836" xml:lang="${locale}">
<rect width="300" height="418" rx="12" fill="#141f32"/>
<svg x="8" y="${ice ? 252 : 81}" width="284" height="143" viewBox="${windowFor(c)}" preserveAspectRatio="xMidYMid slice" overflow="hidden">
<image width="300" height="418" href="data:image/${mime};base64,${image}"/></svg>
<path d="M8 55h284v25H8z" fill="${accent}"/>
<rect x="8" y="${ice ? 81 : 225}" width="284" height="170" fill="#f1f3f4"/>
<g font-family="Arial,sans-serif" fill="white">
${panel((c.unique ? '◆ ' : '') + title, 5, 48, 20, true)}
<g fill="#141f32">${panel(stats,55,25,15,true)}
${panel([c.type,...c.subtypes].map(label).join(' · '),ice ? 84 : 228,25,13,true)}
${panel(text,ice ? 112 : 256,132,16)}</g>
${panel([code, c.faction.replaceAll('_',' ').toUpperCase(), c.artist, '© FFG'].filter(Boolean).join('  ·  '),395,21,9)}
</g></svg>`
}
