import { formatMessage, type Translate } from './messages.ts'

export type Catalog = Record<string, string>

// Numbered slots match complete sentences assembled by the engine.
// Named slots, including linked cards in the log, belong to the caller.
const placeholders = (text: string) => text.match(/\{\w+\}/g)?.sort().join()
const slot = /\{(\d+)\}/g
const separator = /( · |\u3000\/\u3000|\n)/
type Pattern = { chunks: string[]; target: string; length: number }

function fill({ chunks, target }: Pattern, text: string, localize: (s: string) => string) {
  if (!text.startsWith(chunks[0]) || !text.endsWith(chunks.at(-1)!)) return
  let at = chunks[0].length
  const values: string[] = []
  for (let i = 1; i < chunks.length; i++) {
    const end = i === chunks.length - 1 ? text.length - chunks[i].length : text.indexOf(chunks[i], at + 1)
    if (end <= at) return
    // Captions such as "Install{0}" append a fee. Don't match the
    // beginning of another word such as "Installed" or "Installa".
    if (/[a-z]$/i.test(chunks[i - 1]) && /\p{Script=Latin}/u.test(text[at])) return
    values.push(text.slice(at, end))
    at = end + chunks[i].length
  }
  return target.replace(slot, (_, n) => localize(values[Number(n)]))
}

export function proseTranslator(catalog: Catalog, base: Translate): Translate {
  const invalid = new Set<string>()
  const patterns = new Map<string, Pattern[]>()
  const compound: Pattern[] = []
  for (const [key, target] of Object.entries(catalog)) {
    // Check exact lookups too. A lost or duplicated slot can change a cost.
    if (placeholders(key) !== placeholders(target)) {
      invalid.add(key)
      continue
    }
    if (!key.includes('{0}')) continue
    const ids = key.match(slot)!
    if (ids.some((id, i) => id !== '{' + i + '}')) continue
    const chunks = key.split(/\{\d+\}/)
    if (chunks.slice(1, -1).includes('')) continue
    const pattern = { chunks, target, length: chunks.join('').length }
    if (separator.test(key)) {
      compound.push(pattern)
      continue
    }
    const prefix = chunks[0][0] ?? ''
    if (!patterns.has(prefix)) patterns.set(prefix, [])
    patterns.get(prefix)!.push(pattern)
  }
  // Prefer specific prompts such as "Draw {0} cards" over "Draw {0}".
  for (const list of [...patterns.values(), compound]) list.sort((a, b) => b.length - a.length)
  function lookup(text: string): string {
    const value = base(text)
    return value !== text || !Object.hasOwn(catalog, text) || invalid.has(text) ? value : catalog[text]
  }
  function part(text: string): string {
    const value = lookup(text)
    if (!text || value !== text || Object.hasOwn(catalog, text) || text.includes('{')) return value
    for (const prefix of [text[0], '']) {
      const list = patterns.get(prefix)
      if (list) for (const pattern of list) {
        const result = fill(pattern, text, lookup)
        if (result) return result
      }
    }
    const count = /^([+−-]?\d+) (.+)$/.exec(text)
    if (count) return count[1] + ' ' + lookup(count[2])
    return text
  }
  function translate(text: string): string {
    if (!text) return text
    const exact = lookup(text)
    if (exact !== text || Object.hasOwn(catalog, text)) return exact
    // Rules shared by several printings are stored once per line.
    // An exact multiline entry (such as a ruling) still takes priority.
    if (text.includes('\n')) return text.split('\n').map(translate).join('\n')
    // Try the whole prompt first, so a translation can move the cost
    // across the separator. A generic "Pay {0}" must never swallow it.
    if (!text.includes('{') && separator.test(text)) {
      for (const pattern of compound) {
        const result = fill(pattern, text, part)
        if (result) return result
      }
    }
    // Preserve spaces between adjacent inline nodes and separate effects.
    return text.split(separator).map((p, i) =>
      i % 2 ? p : p.replace(/\S(?:.*\S)?/u, s => part(s))).join('')
  }
  return (text, values) => formatMessage(translate(text), values)
}
