import type { Translate } from './messages.ts'
import type { LogPart } from '../table/logText.ts'

type Labels = {
  locale: string
  t: Translate
  title: (part: LogPart) => string
}

const verbs: Record<string, string> = {
  plays: 'Play', uses: 'Use', scores: 'Score', steals: 'Steal',
  installs: 'Install', rezzes: 'Rez', advances: 'Advance', runs: 'Run',
}

// The log parser has already identified public card and server slots.
// Leave unrecognized sentences intact, including facedown installations.
export function logCaption(parts: LogPart[], index: number, { locale, t, title }: Labels) {
  const part = parts[index]
  if (locale === 'en') return part.text
  if (part.kind === 'card' && part.id) return title(part)
  if (part.kind !== 'text') return part.text
  const action = /^(Corp|Runner) (.+)$/.exec(part.text)
  if (!action) return part.text
  const [, side, move] = action
  const prefix = t(side) + ' · '
  if (move === 'keeps their hand') return prefix + t('Keep hand')
  if (move === 'takes a mulligan') return prefix + t('Redraw hand')
  const draw = /^draws (\d+) cards?$/.exec(move)
  if (draw) return prefix + t('Draw') + ' ' + draw[1]
  const target = parts[index + 1]
  const verb = move.trimEnd()
  if ((target?.kind === 'card' || target?.kind === 'server') && Object.hasOwn(verbs, verb))
    return prefix + t(verbs[verb]) + ' '
  return part.text
}

// Translate complete clauses so the translator can move the subject, target
// and price independently. Only the projected log supplies card references.
// The translated words are never reparsed as card names or game state.
function clause(parts: LogPart[], language: Labels): LogPart[] {
  const { t, title } = language
  const slots = new Map<string, LogPart[]>()
  const marker = (name: string, value: LogPart[]) => {
    let key = name
    for (let i = 2; slots.has(key); i++) key = name + i
    slots.set(key, value)
    return '{' + key + '}'
  }
  let template = ''
  for (let i = 0; i < parts.length; i++) {
    const p = parts[i]
    if (p.kind === 'text') {
      template += p.text.replace(/\b\d+\b/g, text => marker('n', [{ kind: 'text', text }]))
    } else if (p.kind === 'card') {
      // A reveal can list any number of cards. Keep the list and each
      // individual link intact under one placeholder.
      const list = [{ ...p, text: title(p) }]
      while (parts[i + 1]?.text === ', ' && parts[i + 2]?.kind === 'card') {
        list.push(parts[++i])
        const card = parts[++i]
        list.push({ ...card, text: title(card) })
      }
      template += marker('card', list)
    } else {
      const value = p.text.replace(/^[+−-]/, '')
      const n = /\d+/.exec(value)?.[0]
      const text = n ? t(value.replace(n, '{n}'), { n }) : t(value)
      template += marker(p.kind, [{ ...p, text: p.text.slice(0, p.text.length - value.length) + text }])
    }
  }
  const translated = slots.size === 1 && /^\{\w+\}$/.test(template) ? template : t(template)
  if (translated === template && /[a-z]/i.test(template.replace(/\{\w+\}/g, ''))) {
    // Older and custom effects can have no matching sentence template.
    // Preserve the public links in them and translate known captions.
    return parts.map((p, i) => {
      if (p.kind !== 'text') return { ...p, text: p.id ? title(p) : t(p.text) }
      const caption = logCaption(parts, i, language)
      return { ...p, text: caption === p.text ? p.text.replace(/\S(?:.*\S)?/, value => t(value)) : caption }
    })
  }
  const result: LogPart[] = []
  let start = 0
  for (const hit of translated.matchAll(/\{(\w+)\}/g)) {
    const value = slots.get(hit[1])
    // Reject missing, repeated or unknown values rather than losing a cost
    // or attaching a card to the wrong action.
    if (!value) return parts
    slots.delete(hit[1])
    if (hit.index > start) result.push({ kind: 'text', text: translated.slice(start, hit.index) })
    result.push(...value)
    start = hit.index + hit[0].length
  }
  if (slots.size) return parts
  if (start < translated.length) result.push({ kind: 'text', text: translated.slice(start) })
  return result
}

export function localizedLog(parts: LogPart[], language: Labels): LogPart[] {
  if (language.locale === 'en') return parts
  const result: LogPart[] = []
  let start = 0
  for (let i = 0; i <= parts.length; i++) {
    if (i === parts.length || parts[i].text === ' · ') {
      if (i > start) result.push(...clause(parts.slice(start, i), language))
      if (i < parts.length) result.push(parts[i])
      start = i + 1
    }
  }
  return result
}
