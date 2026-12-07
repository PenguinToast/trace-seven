import { namedCard, type LogPart, type StructuredLog } from '../../engine/logMessages.ts'
import type { Message } from '../../engine/messages.ts'
import type { Language } from './translator.ts'

const emphasis = new Set<LogPart['kind']>(['server', 'credits', 'clicks', 'counter', 'tags', 'damage', 'points'])

// Translate the template before placing its slots. A card title, number or
// player-provided literal can never become a template or another card link.
export function displayLog(entry: StructuredLog, language: { translate: Language['translate']; title: (part: LogPart) => string },
  systems?: ReadonlyMap<string, string>): LogPart[] {
  const parts: LogPart[] = []
  const prose = (text: string) => { if (text) parts.push({ kind: 'text', text }) }
  function append(message: Message) {
    const { key, args } = message
    if (!args || key === '@legacy') return prose(language.translate(message))
    if (key === '@card') {
      const text = String(args[0])
      const system = systems?.get(text)
      const part: LogPart | undefined = system ? { kind: 'card', id: system, text } : namedCard(text)
      if (part) parts.push({ ...part, text: language.title(part) })
      else prose(language.translate({ key: text }))
      return
    }
    if (key === '@join') {
      for (let i = 0; Object.hasOwn(args, i); i++) {
        if (i) prose(String(args.separator))
        append(args[i] as Message)
      }
      return
    }
    let template = language.translate({ key })
    // A corrupt or stale language pack must not drop a price or repeat a link.
    const slots = new Set(Object.keys(args))
    for (const hit of template.matchAll(/\{(\w+)\}/g)) {
      if (!slots.delete(hit[1])) { template = key; break }
    }
    if (slots.size) template = key
    let start = 0
    for (const hit of template.matchAll(/\{(\w+)\}/g)) {
      prose(template.slice(start, hit.index))
      const slot = args[hit[1]]
      const kind = hit[1].replace(/\d+$/, '') as LogPart['kind']
      if (typeof slot === 'object' && slot.key === '{counter}') append(slot)
      else if (emphasis.has(kind)) parts.push({ kind, text: typeof slot === 'object' ? language.translate(slot) : String(slot) })
      else if (typeof slot === 'object') append(slot)
      else prose(String(slot))
      start = hit.index + hit[0].length
    }
    prose(template.slice(start))
  }
  append(entry.message)
  return parts
}
