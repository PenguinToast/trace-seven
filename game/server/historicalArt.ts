import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { cards, type Card, factions, rebootIds } from '../catalog.ts'
import corrected from '../data/historicalOverprints.json' with { type: 'json' }
import hd from '../data/historicalHD.json' with { type: 'json' }
import plates from '../data/historicalPaper.json' with { type: 'json' }
import reprintPlates from '../data/reprintPaper.json' with { type: 'json' }
import sources from '../data/reprintSources.json' with { type: 'json' }
import captions from '../data/historicalCaptions.json' with { type: 'json' }
import copyCaptions from '../data/copyCaptions.json' with { type: 'json' }
import { historicalPrint } from '../historicalPrints.ts'
import { emphasis } from './printDetails/printedText.ts'
import { common } from '../ui/i18n/common.ts'
import { cardLanguage } from '../ui/i18n/cards.ts'
import { translated } from '../ui/i18n/messages.ts'
import { checkoutMediaPath, printedPath } from './mediaManifest.ts'
import { corpFrame } from './corpPrintFrame.ts'
import { runnerFrame } from './runnerPrintFrame.ts'
import { frameGrade } from './frameColor.ts'
import { reprintEmblem } from './reprintEmblem.ts'
import { reprintLines, reprintCredits } from './printDetails/reprintLines.ts'
import { printDetails, frameLines, paperDetails } from './printDetails/index.ts'
import { scanFits } from './printDetails/scanFit.ts'
import { reprintFrame } from './reprintFrame.ts'
import { rebootFace } from './rebootPrintFrame.ts'
import { baseDesign } from '../reboot.ts'
import { localizedCatalog } from '../data/localizedCatalog.ts'
import { formatFields } from '../ui/i18n/formatFields.ts'
import { overprint, xml } from './printFrame.ts'

const reversePrints = new Map([...rebootIds].filter(id => !cards[id].formats.length)
  .map(id => [cards[id].title, cards[id]]))
const byCode = new Map(Object.values(cards).map(c => [c.code, c]))
type Caption = Partial<Record<Locale | 'en', string>>
const reprints: Record<string, { id: string; art: string; large?: string; stockCaption?: boolean; flavor?: Caption }> = sources
type Locale = typeof translated[number]
const packs = new Map<Locale, Record<string, string>>()
const corrections: Record<string, string[]> = corrected
const flavor: Record<string, Caption> = { ...captions, ...copyCaptions }
const papers = new Map<string, string>()
for (const [codes, webp] of [...plates, ...reprintPlates]) {
  for (const code of codes.split(' ')) {
    if (papers.has(code)) throw Error('Multiple historical paper plates: ' + code)
    papers.set(code, webp)
  }
}
const printNames: Record<string, string> = {
  caissa: 'Caïssa', 'consumer grade': 'Consumer-grade', 'g mod': 'G-mod', next: 'NEXT', 'off site': 'Off-site',
}
const capitalize = (s: string) => s.replace(/\b\w/g, letter => letter.toUpperCase())
function printLabels(locale: Locale | 'en', code: string, c: Card) {
  if (locale !== 'en' && !packs.has(locale))
    packs.set(locale, localizedCatalog(locale))
  const pack = locale === 'en' ? undefined : packs.get(locale)!
  const label = (s: string) => {
    if (locale === 'en') return /^(ai|ap|ice)$/.test(s) ? s.toUpperCase() : printNames[s] ?? capitalize(s)
    const value = (common[s] ?? formatFields[s])?.[translated.indexOf(locale)] ?? pack![s] ?? pack![capitalize(s)]
    if (!value) throw Error('Missing printed type: ' + locale + ' ' + s)
    return value
  }
  // Reprinted designs can have a modern stock face. Use the inspector's
  // current translations and errata, regardless of the pictured edition.
  const localized = pack && reprints[code] && cardLanguage(locale,
    key => pack[key] ?? key.split('\n').map(line => pack[line] ?? line).join('\n'))
  function field(s: 'title' | 'text') {
    if (!pack) return c[s]
    if (localized) return s === 'title' ? localized.printedTitle(c) : localized.printedText(c)
    return pack['local/' + code + '/' + s] ?? pack['print/' + code + '/' + s]
  }
  const title = field('title')
  let rules = field('text') ?? ''
  if (locale === 'en') {
    const face = reprints[code] ? '0' : code.split('/')[1] ?? '0'
    const spans = emphasis[c.id + '/' + face] ?? []
    for (let i = spans.length - 1; i >= 0; i--) {
      const [start, length, tag] = spans[i]
      rules = rules.slice(0, start) + '<' + tag + '>' + rules.slice(start, start + length)
        + '</' + tag + '>' + rules.slice(start + length)
    }
  }
  if (!title?.trim() || c.text && !rules.trim()) throw Error('Missing historical face: ' + locale + ' ' + code)
  const prose = rules.replace(/\[([a-z-]+)\]/g, (key, s: string) => {
    const name = factions[s.replaceAll('-', '_')]
    return name ? pack?.[name] ?? name : key
  })
  // Biotech's three departments have a different subtype from its front.
  const subtypes = (code.startsWith('08012/') || code.startsWith('78012/')) ? ['department'] : c.subtypes
  const type = label(c.type).toLocaleUpperCase(locale) + (subtypes.length ? ': ' + subtypes.map(label).join(' – ') : '')
  const faction = (c.collaboration ?? [c.faction]).map(id => {
    const name = factions[id] ?? (id.startsWith('neutral') ? 'Neutral' : capitalize(id.replaceAll('_', ' ')))
    return locale === 'en' ? name : (common[name] ?? formatFields[name])?.[translated.indexOf(locale)] ?? pack![name] ?? name
  }).join(' + ')
  return { title, type, prose, faction }
}

// Media export visits the languages of each face consecutively. Keep only
// the current scan, without retaining a second in-memory copy of the library.
const enlarged: Record<string, { source: string; hd: string; small?: string }> = hd
let last: { path: string; image: string } | undefined
export function historicalSource(art: string, code: string, large: boolean) {
  const key = code.replace('/', '-')
  const ref = enlarged[key]
  const published = reprints[code]?.large
  if (code.startsWith('32') && (!ref?.small || !published?.endsWith('/' + ref.hd + '.webp')))
    throw Error('Incorrect booster source: ' + code)
  const restored = large ? !published : !!ref?.small
  const path = restored ? '/historical-hd/' + key + (large ? '.webp' : '-small.webp')
    : large && published ? published : art
  if (restored && (!ref || !art.endsWith('/' + ref.source + '.jpg')))
    throw Error('Incorrect historical enlargement: ' + code)
  const sha = restored ? (large ? ref.hd : ref.small) : printedPath.exec(path)?.[2]
  if (!sha) throw Error('Missing historical scan digest: ' + code)
  return { path: checkoutMediaPath(path), sha }
}

export function gradedFile(code: string, large: boolean) {
  return resolve(import.meta.dirname, '../.print-cache/grade', code.replace('/', '-') + (large ? '.hd' : '.small') + '.webp')
}

function scan(c: Card, art: string, code: string, large: boolean) {
  // Prepared scans and their original sources were verified at media staging.
  const { path, sha } = frameGrade(c, code)
    ? { path: gradedFile(code, large), sha: undefined } : historicalSource(art, code, large)
  if (last?.path !== path) {
    const bytes = readFileSync(path)
    if (sha && createHash('sha256').update(bytes).digest('hex') !== sha)
      throw Error('Incorrect historical scan: ' + code)
    const mime = path.endsWith('.webp') ? 'webp' : 'jpeg'
    last = { path, image: 'data:image/' + mime + ';base64,' + bytes.toString('base64') }
  }
  return last.image
}

export function historicalArt(path: string) {
  const large = path.startsWith('/historical/hd/')
  const match = /^\/historical\/(?:hd\/)?([\w-]+)\/(\d{5}(?:\/\d+)?)\.svg$/.exec(path)
  if (!match) return
  const locale = match[1] === 'en' ? 'en' : translated.find(l => l === match[1]), code = match[2]
  if (!locale || historicalPrint(locale, code, large) !== path) return
  const [base, reverse] = code.split('/')
  const reprint = reprints[code]
  const design = reprint ? cards[reprint.id] : byCode.get(base)!
  const c = !reprint && reverse ? { ...design, ...design.faces[Number(reverse) - 1] } : design
  if (rebootIds.has(design.id)) {
    const source = cards[baseDesign(design.id)]
    const from = reverse ? source.faces[Number(reverse) - 1] : source
    const sourceCode = source.code + (reverse ? '/' + reverse : '')
    const art = source !== design && from ? scan(source, from.art, sourceCode, large) : undefined
    const printed = reverse ? reversePrints.get(c.title) ?? c : c
    return rebootFace(printed, code, locale, large, printLabels(locale, code, printed), art)
  }
  // A missing miniature would change the faction color when zoom opens.
  if (!reprint && c.side === 'runner' && c.type === 'identity' && !enlarged[code.replace('/', '-')]?.small)
    throw Error('Missing graded portrait: ' + code)
  const frame = reprint ? reprintFrame(c, code) : c.side === 'runner' ? runnerFrame(c, code) : corpFrame(c, code)
  const { title, type, prose } = printLabels(locale, code, c)
  const paint: Parameters<typeof overprint>[0] = []
  const changes = new Set(corrections[code])
  if (large || locale !== 'en' || reprint) {
    if (large || title !== c.title || reprint) changes.add('title')
    changes.add('type')
    changes.add('rules')
  }
  if (changes.delete('title')) {
    const split = frame.subtitle ? title.search(/[:：—]/) : -1
    const diamond = c.unique && c.type !== 'identity' ? '◆ ' : ''
    paint.push(['title', frame.title, diamond + (split < 0 ? title : title.slice(0, split).trim())])
    if (frame.subtitle) paint.push(['subtitle', frame.subtitle, split < 0 ? '' : title.slice(split + 1).trim()])
  }
  if (changes.delete('type')) paint.push(['type', frame.type, type])
  const caption = reprint?.stockCaption ? flavor[design.code] : reprint?.flavor ?? flavor[code]
  if (caption && !caption[locale]?.trim()) throw Error('Missing flavor text: ' + locale + ' ' + code)
  if (changes.delete('rules')) paint.push(['rules', frame.rules, prose, caption?.[locale]])
  if (frame.credit) paint.push(['credit', frame.credit, frame.credit.name])
  if (changes.size) throw Error('Missing overprint region: ' + code + ' ' + [...changes].join(', '))
  const paper = papers.get(code)
  if (!paper) throw Error('Missing historical paper plate: ' + code)
  // The same measured correction aligns the scan and its paper samples.
  // Avoid rotating the new lettering, tracks and frame strokes with the scan.
  const dimensions = large ? 'width="750" height="1050"' : 'width="300" height="419"'
  const image = '<image width="300" height="419" preserveAspectRatio="none" href="' +
    scan(c, reprint?.art ?? c.art, code, large) + '"/>'
  const fit = scanFits.get(code)
  return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="' + (fit?.viewBox ?? '0 0 300 419') + '" preserveAspectRatio="none" ' +
    dimensions + ' xml:lang="' +
    locale + '" lang="' + locale + '"><title>' + xml(title) + '</title>' +
    (code < '26000'
      ? '<g id="plate"' + (fit ? ' transform="' + fit.transform + '"' : '') + '>' + image + '</g>'
      : image) + frameLines(c, code, large) +
    (large && (code.startsWith('31') || code.startsWith('28'))
      ? reprintEmblem(c, code) + reprintLines(c, code) : '') +
    (paint.length ? overprint(paint, paper, large ? paperDetails(c, code) : '') : '') +
    (code < '26000' ? printDetails(c, code) : reprintCredits(c, code)) + '</svg>'
}
