import { gameplayFragment } from './gameplay.ts'
import { formatMessage, type Translate } from './messages.ts'

export type Catalog = Record<string, string>

// Numbered slots match complete sentences assembled by the engine.
// Named slots, including linked cards in the log, belong to the caller.
export const placeholders = (text: string) => text.match(/\{\w+\}/g)?.sort().join()
const slot = /\{(\d+)\}/g
const separator = /( · |\u3000\/\u3000|\n)/
type Pattern = { chunks: string[]; target: string; length: number }

function fill({ chunks, target }: Pattern, text: string, localize: (s: string) => string) {
  if (!text.startsWith(chunks[0]) || !text.endsWith(chunks.at(-1)!)) return
  let at = chunks[0].length
  const values: string[] = []
  for (let i = 1; i < chunks.length; i++) {
    const end = i === chunks.length - 1 ? text.length - chunks[i].length : text.indexOf(chunks[i], at + 1)
    // Some questions append an optional consequence after the final
    // punctuation. The question is still complete without the suffix.
    const optional = i === chunks.length - 1 && !chunks[i] && /[.?!]$/.test(chunks[i - 1])
    if (end < at || (end === at && !optional)) return
    // Captions such as "Install{0}" append a fee. Don't match the
    // beginning of another word such as "Installed" or "Installa".
    if (/[a-z]$/i.test(chunks[i - 1]) && /\p{Script=Latin}/u.test(text[at])) return
    const value = text.slice(at, end)
    // A surrounding source, price or option is a separate clause, never
    // part of a numbered slot in the middle of the command.
    if (separator.test(value)) return
    values.push(value)
    at = end + chunks[i].length
  }
  return target.replace(slot, (_, n) => localize(values[Number(n)]))
}

export function proseTranslator(catalog: Catalog, base: Translate, name?: (value: string) => string | undefined): Translate {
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
  // Encounter menus display the rule without its printed icon. Reuse the
  // exact rule, including any additional symbols inside the instruction.
  function printed(text: string) {
    const key = '[subroutine] ' + text
    if (!Object.hasOwn(catalog, key) || invalid.has(key)) return
    return catalog[key].replace(/^\[subroutine\]\s*/, '')
  }
  const literal: Translate = (key, values) => formatMessage(lookup(key), values)
  function argument(text: string) {
    const fragment = gameplayFragment(text, literal)
    if (fragment) return fragment
    const exact = lookup(text)
    if (exact !== text || Object.hasOwn(catalog, text)) return exact
    const server = /^Server (\d+)$/.exec(text)
    if (server && Object.hasOwn(catalog, 'Server {0}')) return formatMessage(lookup('Server {0}'), { 0: server[1] })
    if (/^ [A-Z]/.test(text)) return ' ' + part(text.slice(1))
    if (/^\d+ (?:cards?|(?:stealth )?credits?|clicks?|(?:power|advancement|virus|agenda) counters?)$/.test(text))
      return part(text)
    return name?.(text) ?? text
  }
  function part(text: string): string {
    const fragment = gameplayFragment(text, literal)
    if (fragment) return fragment
    const value = lookup(text)
    if (!text || value !== text || Object.hasOwn(catalog, text) || text.includes('{')) return value
    if (text.startsWith('↳ ')) return '↳ ' + part(text.slice(2))
    const trash = /^([+−-]?\d+₡) to trash\.$/.exec(text)
    if (trash) return lookup('Trash cost') + ' ' + trash[1]
    const resolve = /^Resolve ((?:\d+ × )?)(\d+ (?:net|core|meat) damage)$/.exec(text)
    if (resolve) return lookup('Resolve') + ' ' + resolve[1] + part(resolve[2])
    const trigger = /^Pay (\d+ credits?) to trigger (.+)\?$/.exec(text)
    if (trigger && Object.hasOwn(catalog, 'Pay {0} to trigger {1}?'))
      return formatMessage(lookup('Pay {0} to trigger {1}?'), { 0: part(trigger[1]), 1: argument(trigger[2]) })
    const rule = printed(text)
    if (rule) return rule
    const amount = /^([+−-]?)(\d+) (.+)$/.exec(text)
    if (amount) {
      const key = '{n} ' + amount[3]
      if (Object.hasOwn(catalog, key) && !invalid.has(key))
        return amount[1] + formatMessage(catalog[key], { n: amount[2] })
    }
    for (const prefix of [text[0], '']) {
      const list = patterns.get(prefix)
      if (list) for (const pattern of list) {
        const result = fill(pattern, text, argument)
        if (result) return result
      }
    }
    const count = /^([+−-]?\d+) (.+)$/.exec(text)
    if (count) return count[1] + ' ' + lookup(count[2])
    return text
  }
  function combined(text: string) {
    for (const pattern of compound) {
      const result = fill(pattern, text, value => {
        if (value === 'steal' || value === 'trash') return lookup(value === 'steal' ? 'Steal' : 'Trash')
        return name?.(value) ?? part(value)
      })
      if (result) return result
    }
  }
  function translate(text: string): string {
    if (!text) return text
    const exact = lookup(text)
    if (exact !== text || Object.hasOwn(catalog, text)) return exact
    // Rules shared by several printings are stored once per line.
    // An exact multiline entry (such as a ruling) still takes priority.
    if (text.includes('\n')) return text.split('\n').map(translate).join('\n')
    // Access hints can append an independently worded warning. Keep both
    // sentences, including their prices, before considering shorter matches.
    const split = /[.?!] (?=[A-Z])/.exec(text)
    if (split) {
      const left = text.slice(0, split.index + 1)
      const right = text.slice(split.index + 2)
      if ((Object.hasOwn(catalog, left) && Object.hasOwn(catalog, right)) || /^Trash costs /.test(right))
        return translate(left) + ' ' + translate(right)
    }
    // Try the whole prompt first, so a translation can move the cost
    // across the separator. A generic "Pay {0}" must never swallow it.
    if (!text.includes('{') && separator.test(text)) {
      const whole = combined(text)
      if (whole) return whole
      // A source card or payment can flank a compound effect. Keep the
      // effect together so its translation can reorder the two clauses.
      const clauses = text.split(' · ')
      if (clauses.length > 2) {
        const result: string[] = []
        for (let i = 0; i < clauses.length;) {
          const pair = clauses.slice(i, i + 2).join(' · ')
          const effect = i + 1 < clauses.length && (Object.hasOwn(catalog, pair) ? lookup(pair) : combined(pair))
          result.push(effect || (name?.(clauses[i]) ?? part(clauses[i])))
          i += effect ? 2 : 1
        }
        return result.join(' · ')
      }
    }
    // Preserve spaces between adjacent inline nodes and separate effects.
    return text.split(separator).map((p, i) =>
      i % 2 ? p : p.replace(/\S(?:.*\S)?/u, s => part(s))).join('')
  }
  return (text, values) => formatMessage(translate(text), values)
}
