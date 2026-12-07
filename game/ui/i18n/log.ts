import { gameplayClause } from './gameplay.ts'
import type { Translate } from './messages.ts'
import { namedCard, parseLog, type LogPart } from '../table/logText.ts'

type Labels = {
  locale: string
  t: Translate
  title: (part: LogPart) => string
  caption?: (source: string, id?: string) => string
  names?: (source: string) => string
  known?: (source: string) => boolean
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
  const { t, title, names } = language
  const first = parts[0]
  if (parts.length === 1 && first.kind === 'text' && (first.text === 'corp' || first.text === 'runner'))
    return [{ kind: 'text', text: t(first.text === 'corp' ? 'Corp' : 'Runner') }]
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
      // ZATO can target any subroutine. Translate the nested instruction
      // on its own, including its damage, tags and other highlighted costs.
      if (i === 1 && parts[0].kind === 'card' && p.text.startsWith(' targets ')) {
        const effect = parts.slice(i + 1)
        const text = p.text.slice(' targets '.length)
        if (text) effect.unshift({ kind: 'text', text })
        template += ' targets ' + marker('effect', clause(effect, language))
        break
      }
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
  // A log template is an exact key. Feeding a partial match through the
  // prose formatter can translate only the first sentence of an effect.
  const translated = gameplayClause(template, t) ??
    ((slots.size === 1 && /^\{\w+\}$/.test(template)) || language.known?.(template) === false
      ? template : t(template))
  if (translated === template && /[a-z]/i.test(template.replace(/\{\w+\}/g, ''))) {
    // Replays and automatic choices also record ordinary action labels.
    // Give the formatter the whole label before trying isolated fragments.
    // Infer a target only from an exact public title in an action slot.
    if (language.caption && !slots.has('card')) {
      const source = parts.map(p => p.text).join('')
      const target = /^(?:Play|Rez|Install|Advance|Trash|Break|Score|Steal|Expend|Use) (.+?)(?: [0-9X]+₡| → .+| from (?:HQ|R&D|Archives)| for \d+ credits?)?$/.exec(source)
      const caption = language.caption(source, target ? namedCard(target[1])?.id : undefined)
      if (caption !== source) return [{ kind: 'text', text: caption }]
    }
    // Older and custom effects can have no matching sentence template.
    // Preserve the public links in them and translate known captions.
    return parts.map((p, i) => {
      if (p.kind !== 'text') return { ...p, text: p.id ? title(p) : t(p.text) }
      const caption = logCaption(parts, i, language)
      return { ...p, text: caption === p.text ? p.text.replace(/\S(?:.*\S)?/, value => t(value)) : caption }
    })
  }
  const result: LogPart[] = []
  const prose = (text: string) => result.push({ kind: 'text', text: names ? names(text) : text })
  let start = 0
  for (const hit of translated.matchAll(/\{(\w+)\}/g)) {
    const value = slots.get(hit[1])
    // Reject missing, repeated or unknown values rather than losing a cost
    // or attaching a card to the wrong action.
    if (!value) return parts
    slots.delete(hit[1])
    if (hit.index > start) prose(translated.slice(start, hit.index))
    result.push(...value)
    start = hit.index + hit[0].length
  }
  if (slots.size) return parts
  if (start < translated.length) prose(translated.slice(start))
  return result
}

export function localizedLog(parts: LogPart[], language: Labels): LogPart[] {
  if (language.locale === 'en') return parts
  const result: LogPart[] = []
  let start = 0
  for (let i = 0; i <= parts.length; i++) {
    if (i === parts.length || parts[i].text === ' · ') {
      // Automatic decisions can include the cost and effect as one label.
      // Only combine plain text. Public card links and prices keep their slots.
      if (language.caption && i === start + 1 && parts[start].kind === 'text' &&
          parts[i + 1]?.kind === 'text' && (i + 2 === parts.length || parts[i + 2].text === ' · ')) {
        const pair = parts[start].text + ' · ' + parts[i + 1].text
        if (language.known?.(pair)) {
          result.push({ kind: 'text', text: language.caption(pair) })
          i += 2
          start = i
        }
      }
      if (i > start) result.push(...clause(parts.slice(start, i), language))
      if (i < parts.length) result.push(parts[i])
      start = i + 1
    }
  }
  return result
}

// Recorded decisions include both log events and the acting seat's menu
// labels. Keep known multi-clause choices together, even after a prompt.
export function recordedCaption(source: string, language: Labels): string {
  if (language.locale === 'en') return source
  const { t, caption, known } = language
  const display = (s: string) => localizedLog(parseLog(s).parts, language).map(p => p.text).join('')
  if (source.startsWith('Resolve in order · '))
    return t('Resolve in order') + ' · ' + source.slice('Resolve in order · '.length).split(' → ').map(display).join(' → ')
  if (caption && source.includes(' · ') && known?.(source)) return caption(source)
  const clauses = source.split(' · ')
  const result: string[] = []
  // Keep ordinary events together. The first clause of a reveal identifies
  // later clauses as lists, including titles that contain their own comma.
  let start = 0
  for (let i = 0; i < clauses.length; i++) {
    const pair = clauses[i] + ' · ' + clauses[i + 1]
    const sub = /^(#\d+ (?:↳ )?)(.+)$/.exec(clauses[i])
    const choice = caption && i + 1 < clauses.length && known?.(pair)
    if (!choice && !sub) continue
    if (i > start) result.push(display(clauses.slice(start, i).join(' · ')))
    if (choice) {
      result.push(caption(pair))
      i++
    } else if (sub) result.push(sub[1] + display(sub[2]))
    start = i + 1
  }
  if (start < clauses.length) result.push(display(clauses.slice(start).join(' · ')))
  return result.join(' · ')
}
