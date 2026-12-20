import { printedGlyphs } from '../ui/printedGlyphs.ts'

// Coordinates on the original 300 × 419 NetrunnerDB scans. A mask reaches
// into shaped corners without covering a badge, frame or illustration.
export type PrintField = {
  box: [number, number, number, number]
  mask?: string
  size: number
  align?: 'left' | 'center' | 'right'
  rotate?: -90 | 90
  middle?: boolean
  smallCaps?: boolean
  reversed?: boolean // White text on dark title strips.
}
export type PrintFrame = {
  title: PrintField
  subtitle?: PrintField
  type: PrintField
  rules: PrintField
  credit?: PrintField & { name: string }
}

export function xml(text: string) {
  return text.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')
}

const icons: Record<string, keyof typeof printedGlyphs> = {
  '[credit]': 'credits', '[click]': 'click', '[trash]': 'trash', '[mu]': 'memory',
  '[link]': 'link', '[interrupt]': 'interrupt', '[recurring-credit]': 'recurringCredit',
  '[subroutine]': 'branch',
}
const symbol = Object.keys(icons).map(s => '\\' + s.slice(0, -1) + '\\]').join('|')
const splitSymbols = new RegExp('(' + symbol + '|</?(?:em|strong)>)', 'g')
const emphasis = /^<\/?(?:em|strong)>$/
const round = (n: number) => Math.round(n * 1000) / 1000

// Preserve a symbol's proportions independently of the text runs around it.
// Using paths avoids dependence on an installed font inside an SVG image.
function glyph(icon: keyof typeof printedGlyphs) {
  const filled = icon === 'credits' || icon === 'memory'
  const coin = icon === 'recurringCredit'
    ? '<path fill="currentColor" transform="translate(2 4) scale(.83)" d="' + printedGlyphs.credits + '"/>' : ''
  const paint = filled ? 'fill="currentColor" fill-rule="evenodd"'
    : 'fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"'
  return '<g id="sym-' + icon + '">' + coin + '<path ' + paint + ' d="' + printedGlyphs[icon] + '"/></g>'
}

const widths = new Map<string, number>()
function advance(ch: string) {
  let w = widths.get(ch)
  if (w !== undefined) return w
  w = /\p{M}/u.test(ch) ? 0
    : ch.codePointAt(0)! >= 0x2e80 ? 1
    : ch === '\u202f' ? .2
    : /[ ilI.,’'!|:;]/.test(ch) ? .28
    : /[fjt()\[\]r“”\-]/.test(ch) ? .35
    : /[mwMW@ЖШЩЮжшщю◆♦]/.test(ch) ? .84
    : /[\p{Lu}]/u.test(ch) ? .66 : .5
  widths.set(ch, w)
  return w
}
export function measure(s: string, scale: number) {
  let width = 0
  for (const run of s.split(splitSymbols)) {
    if (emphasis.test(run)) continue
    // The credit mark only occupies the middle half of its square.
    if (Object.hasOwn(icons, run)) width += run === '[credit]' ? .64 : 1
    else for (const ch of run) width += advance(ch) * scale
  }
  return width
}

type Line = { value: string; width: number; gap: number; ratio: number; boldUntil: number }
// Keep punctuation with its neighbour, and an amount with its symbol.
const words = /[「『（《【]*[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}ー][」』）》】、，。！？：；…]*|(?:[^\s\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}ー「『（《【]|\u202f)+|\s+|./gu
const leading = 1.17

// Historical translations have plain text, without the printed emphasis.
// Distinguish the main card type from its subtypes, and the short leading
// cost from its effect. Leave ordinary prose and quoted text alone.
function boldPrefix(name: string, text: string) {
  const colon = text.search(/[:：]/)
  if (name === 'type') return colon < 0 ? text.length : colon + 1
  if (name !== 'rules' || colon < 1) return 0
  const cost = text.slice(0, colon)
  if (/[.?!。？！"“”「」]/.test(cost) || cost.replace(splitSymbols, '*').length > 38) return 0
  return /\[(?:credit|click|trash|interrupt)\]|→/.test(cost) ? colon + 1 : 0
}

function typeset(text: string, field: PrintField, name: string, used: Set<keyof typeof printedGlyphs>, flavor?: string) {
  if (!text && !flavor) return ''
  if (name === 'rules') {
    for (const tag of text.match(/\[[a-z][a-z-]+[\]}]/gi) ?? [])
      if (!Object.hasOwn(icons, tag)) throw Error('Unknown printed symbol ' + tag)
  }
  const [x, y, w, h] = field.box
  const width = field.rotate ? h : w
  const height = field.rotate ? w : h
  const rules = name === 'rules'
  const scale = rules ? 1 : field.smallCaps ? 1.14 : 1.06
  const paragraphs = [text, flavor ?? ''].flatMap((part, i) =>
    // Keep the narrow nonbreaking spaces inside French quotations in captions.
    part.split('\n').map(s => s.trim().replace(i ? /[^\S\u202f]+/g : /\s+/g, ' ')).filter(Boolean).map((s, j) => ({
      ratio: i ? .86 : 1,
      gap: i && !j ? .48 : .18,
      boldUntil: i ? 0 : boldPrefix(name, s),
      tokens: (s.match(words) ?? []).map(token => ({ token, width: measure(token, scale) })),
    })))
  function wrap(size: number) {
    const lines: Line[] = []
    for (const { tokens, ratio, boldUntil, gap: paragraphGap } of paragraphs) {
      let line: Line = { value: '', width: 0, gap: lines.length ? paragraphGap : 0, ratio, boldUntil }
      let space = ''
      for (const word of tokens) {
        if (!word.token.trim()) { space = ' '; continue }
        let gap = space && line.value ? advance(' ') * scale : 0
        if (line.value && (line.width + gap + word.width) * size * ratio > width) {
          lines.push(line)
          line = { value: '', width: 0, gap: 0, ratio,
            boldUntil: Math.max(0, line.boldUntil - line.value.length - space.length) }
          gap = 0
        }
        line.value += (gap ? space : '') + word.token
        line.width += gap + word.width
        space = ''
      }
      if (line.value) lines.push(line)
    }
    return lines
  }
  const depth = (lines: Line[]) => lines.reduce((n, l) => n + l.gap + leading * l.ratio, 0)
  let size = Math.min(field.size, height / leading)
  // Condense a long heading slightly to keep a single readable line.
  // For substantially longer names, wrapping gives larger letters.
  const desired = rules ? size : width / Math.max(...text.split('\n').map(s => measure(s, scale)))
  const single = !rules && desired >= .62 * size
  if (single) size = Math.min(size, desired / .88)
  let lines = wrap(single ? 0 : size)
  if (depth(lines) * size > height) {
    let low = Math.min(2, size), high = size
    for (let i = 0; i < 9; i++) {
      const mid = (low + high) / 2
      if (depth(wrap(mid)) * mid <= height) low = mid
      else high = mid
    }
    size = low
    lines = wrap(size)
  }
  if (!size || !lines.length || depth(lines) * size > height + .001) throw Error('Unfittable ' + name + ': ' + text)
  const family = rules || field.smallCaps || name === 'credit' ? "Georgia,'Times New Roman',serif" : "Arial,sans-serif"
  const weight = rules || field.smallCaps || name === 'type' ? 400 : 700
  let out = '<g transform="translate(' + (x+w/2) + ' ' + (y+h/2) + ') rotate(' + (field.rotate ?? 0) +
    ')" font-family="' + family + '" font-weight="' + weight + '" font-size="' + round(size) +
    '" font-variant="' + (field.smallCaps ? 'small-caps' : 'normal') + '" fill="currentColor"' +
    (field.smallCaps ? ' stroke="currentColor" stroke-width=".014em" paint-order="stroke"' : '') + '>'
  const spareHeight = height - depth(lines) * size
  let top = -height / 2 + (rules && !field.middle ? Math.min(2, spareHeight / 2) : spareHeight / 2)
  let italic = false, strong = false
  for (const line of lines) {
    top += size * line.gap
    const lineSize = size * line.ratio
    const baseline = top + .89 * lineSize
    const units = Math.min(lineSize, width / line.width)
    const spare = width - units * line.width
    let left = -width / 2 + (field.align === 'center' ? spare / 2 : field.align === 'right' ? spare : 0)
    let bold = line.boldUntil
    const runs = [line.value.slice(0, bold), line.value.slice(bold)].flatMap(part => part.split(splitSymbols))
    for (const run of runs) {
      if (!run) continue
      if (emphasis.test(run)) {
        if (run.endsWith('em>')) italic = run === '<em>'
        else strong = run === '<strong>'
        bold -= run.length
        continue
      }
      const span = measure(run, scale) * units
      if (Object.hasOwn(icons, run)) {
        const icon = icons[run]
        used.add(icon)
        const side = .94 * units
        out += '<use href="#sym-' + icon + '" transform="translate(' + round(left + (span - side) / 2) + ' ' +
          round(baseline - side * .84) + ') scale(' + round(side / 24) + ')"/>'
      } else {
        const style = line.ratio < 1 ? ' font-style="italic" font-size="' + round(lineSize) + '"' : italic ? ' font-style="italic"' : ''
        out += '<text' + (bold > 0 || strong ? ' font-weight="700"' : '') + style + ' x="' + round(left) + '" y="' + round(baseline) + '" textLength="' + round(span) +
          '" lengthAdjust="spacingAndGlyphs" xml:space="preserve">' + xml(run) + '</text>'
      }
      bold -= run.length
      left += span
    }
    top += lineSize * leading
  }
  return out + '</g>'
}

// Use the registered, ink-free plate in scan coordinates. Clip once to
// the union of the changed fields. Untouched English text, illustration,
// frame edges and corner badges belong to the underlying scan.
export function overprint(fields: [string, PrintField, string, string?][], paper?: string, detail = '') {
  const symbols = new Set<keyof typeof printedGlyphs>()
  const cutouts: string[] = [], ink: string[] = []
  for (const [name, field, value, flavor] of fields) {
    const [x, y, w, h] = field.box
    const mask = field.mask ?? ('M' + x + ' ' + y + 'h' + w + 'v' + h + 'h-' + w + 'Z')
    cutouts.push('<path d="' + mask + '"/>')
    ink.push('<g data-field="' + name + '" color="' + (field.reversed ? '#fff' : '#171412') + '">' +
      typeset(value, field, name, symbols, flavor) + '</g>')
  }
  if (!paper) return '<defs>' + Array.from(symbols, glyph).join('') + '</defs>' + ink.join('')
  return '<defs>' + Array.from(symbols, glyph).join('') +
    '<clipPath id="paper">' + cutouts.join('') + '</clipPath></defs>' +
    '<image width="300" height="419" clip-path="url(#paper)" href="data:image/webp;base64,' +
    paper + '"/>' + detail + ink.join('')
}
