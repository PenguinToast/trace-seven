// Migration boundary for historical, string-only transcripts. Never called
// when recording a new match or rendering a structured log.
import { cards } from '../catalog.ts'
import { cardAlias, joinMessages, msg, named, type Message } from './messages.ts'
import { namedCard, validLog, type LogPart, type LogEvent, type StructuredLog } from './logMessages.ts'
import { legacyMessage, recordedChoice } from './legacyMessages.ts'
import { gainedTypes, iceKinds, primaryIceSets } from './gameplayMessages.ts'
import vocabulary from '../data/legacyMessages.json' with { type: 'json' }

const known = new Set(vocabulary)
const gains = new Map<string, { key: string; types: Message }>()
for (const type of iceKinds) gains.set(gainedTypes('{card}', [type], true),
  { key: '{card} gains {types} this encounter', types: msg(type) })
for (const list of primaryIceSets) gains.set(gainedTypes('{card}', list, false),
  { key: '{card} gains {types}', types: joinMessages(list.map(type => msg(type)), ', ') })

const terms = {
  counter: /[+−-]?\b\d+ (?:(?:(?:virus|advancement|power|agenda|bad publicity) )?counters?|bad publicity)\b/,
  damage: /\b\d+ (?:net|meat|core) damage\b/,
  points: /\b\d+ (?:agenda )?points?\b/,
  credits: /\b\d+ (?:stealth )?credits?\b/,
  clicks: /\b\d+ clicks?\b/,
  tags: /\b\d+ tags?\b/,
  server: /\b(?:HQ|R&D|Archives|Server \d+)\b/,
}
const keys = Object.keys(terms) as (keyof typeof terms)[]
const highlights = new RegExp(keys.map((k) => '(' + terms[k].source + ')').join('|'), 'g')

function prose(parts: LogPart[], text: string) {
  let i = 0
  for (const hit of text.matchAll(highlights)) {
    if (hit.index > i) parts.push({ kind: 'text', text: text.slice(i, hit.index) })
    const kind = keys.find((_, j) => hit[j + 1])!
    const value = hit[0].replace(/^([+−-]?1 .*)s$/, '$1')
    parts.push({ kind, text: value })
    i = hit.index + hit[0].length
  }
  if (i < text.length) parts.push({ kind: 'text', text: text.slice(i) })
}

function nameOrText(parts: LogPart[], text: string) {
  const card = namedCard(text)
  if (card) parts.push(card)
  else prose(parts, text)
}

function list(parts: LogPart[], text: string) {
  // Rejoin the comma in names such as Daeg, First Net-Cat.
  const entries = text.split(/(, | \/ )/)
  for (let i = 0; i < entries.length; i += 2) {
    if (i) prose(parts, entries[i - 1])
    const compound = i + 2 < entries.length && namedCard(entries[i] + entries[i + 1] + entries[i + 2])
    if (compound) {
      parts.push(compound)
      i += 2
    } else nameOrText(parts, entries[i])
  }
}

// Restrict links to known card slots. E.g. "End the run." is an instruction,
// and a capitalized verb like "Shred" may also be a card name.
const object =
  /^((?:Corp|Runner) (?:plays|uses|scores|steals|trashes|adds|installs|rezzes|derezzes|forfeits|names|advances|swaps|saved|places \d+ advancement counters? on|spends a counter on) |Trash with |Access |Encounter |Bypassed |Trashed |Derezzed |Set aside |Removed |Mark ice for |Méliès flips to |Runner declines to pay to steal |Prevented encounter ability on |Spent \d+ credits? from |\d+ from )(.+?)( for \d+ credits?| from HQ| from the game| with ice from HQ| to the score area)?$/
const subject =
  /^(.+?)( breaks \d+ subroutines?| moves to .+| shuffles .+| shuffled .+| redirects the run to .+| requires .+| gains .+| derezzed| ends the run|’s subroutines can’t end the run this encounter| leaves the game| loses its abilities .+| replaces this subroutine .+| targets .+)$/
const lists = new Set(['Stack', 'R&D', 'Top of stack', 'Top of R&D', 'Set aside faceup'])

function segment(parts: LogPart[], text: string) {
  const prevented = /^Prevented (.+) from ending the run$/.exec(text)
  if (prevented) {
    prose(parts, 'Prevented ')
    nameOrText(parts, prevented[1])
    prose(parts, ' from ending the run')
    return
  }
  const returned = /^(.+?) returned(?: (.+?))?( to (?:HQ|R&D|the grip|the stack))$/.exec(text)
  if (returned) {
    nameOrText(parts, returned[1])
    prose(parts, returned[2] ? ' returned ' : ' returned')
    if (returned[2]) nameOrText(parts, returned[2])
    prose(parts, returned[3])
    return
  }
  const move = /^(Runner spends \d+ power counters? to move )(.+) to (.+)$/.exec(text)
  if (move && namedCard(move[2]) && namedCard(move[3])) {
    prose(parts, move[1])
    nameOrText(parts, move[2])
    prose(parts, ' to ')
    nameOrText(parts, move[3])
    return
  }
  const action = object.exec(text)
  if (action) {
    prose(parts, action[1])
    nameOrText(parts, action[2])
    if (action[3]) prose(parts, action[3])
    return
  }
  const group = /^(.+?)( reveals | hosts )(.+)$/.exec(text)
  if (group) {
    nameOrText(parts, group[1])
    prose(parts, group[2])
    list(parts, group[3])
    return
  }
  const ability = subject.exec(text)
  if (ability && namedCard(ability[1])) {
    nameOrText(parts, ability[1])
    prose(parts, ability[2])
    return
  }
  nameOrText(parts, text)
}

function classify(line: string, parts: LogPart[]): LogEvent['kind'] {
  if (/^(Corp|Runner) (wins|concedes)\b/.test(line)) return 'result'
  if (/^(Corp|Runner) (scores |steals |forfeits |adds .+ to the score area\b)/.test(line)) return 'score'
  if (/^Runner suffers /.test(line)) return 'damage'
  if (/^(Access |Successful run |Run |Runner (runs |jacks out|redirects the run))/.test(line)) return 'run'
  if (/^(?:Encounter|Bypassed) | breaks \d+ subroutine|^Corp installs ice /.test(line)) return 'ice'
  if (parts.some((p) => p.id && cards[p.id].type === 'ice')) return 'ice'
  if (/^Spent |\b(?:gains?|loses|spends|pays) \d+ (?:clicks?|(?:stealth )?credits?)\b/.test(line)) return 'economy'
  return 'other'
}

export function parseLog(raw: string): LogEvent {
  const line = raw
    .replace(/^(corp|runner)\b/, (s) => (s === 'corp' ? 'Corp' : 'Runner'))
    .replace(/^Spent (\d+) from /, 'Spent $1 credits from ')
    .replace(/^Corp places (\d+) advancement on /, 'Corp places $1 advancement counters on ')
    // Older logs used "Runner removes" even for a Corp ability or cost.
    .replace(/^Runner removes (\d+ tags?)$/, 'Runner loses $1')
  const parts: LogPart[] = []
  const segments = line.split(' · ')
  segments.forEach((chunk, i) => {
    if (i) prose(parts, ' · ')
    if (i && lists.has(segments[0])) list(parts, chunk)
    else segment(parts, chunk)
  })
  const tagChange = /^Runner takes \d+ tags?\b/.test(line) ? 'gain'
    : /^(?:Corp|Runner) (?:uses .+ · )?(?:removes|loses) \d+ tags?\b/.test(line) ? 'loss'
    : undefined
  const kind = tagChange ? 'tags' : classify(line, parts)
  const side = /^Corp\b/.test(line)
    ? 'corp'
    : /^Runner\b|^Encounter |^Bypassed /.test(line) || kind === 'run'
    ? 'runner'
    : parts[0]?.id
    ? cards[parts[0].id].side
    : undefined
  return { kind, side, parts, tagChange }
}

function legacyClause(parts: LogPart[]): Message {
  const args: NonNullable<Message['args']> = {}
  const slot = (name: string, value: Message | string) => {
    let key = name
    for (let i = 2; Object.hasOwn(args, key); i++) key = name + i
    args[key] = value
    return '{' + key + '}'
  }
  let key = ''
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i]
    if (part.kind === 'card') {
      const list = [cardAlias(part.text)]
      const separator = parts[i + 1]?.text
      if (separator === ', ' || separator === ' / ') {
        while (parts[i + 1]?.text === separator && parts[i + 2]?.kind === 'card') {
          i += 2
          list.push(cardAlias(parts[i].text))
        }
      }
      key += slot('card', joinMessages(list, separator))
    } else if (part.kind === 'text') {
      if (i === 1 && parts[0].kind === 'card' && part.text.startsWith(' targets ')) {
        const effect = parts.slice(i + 1)
        const text = part.text.slice(' targets '.length)
        if (text) effect.unshift({ kind: 'text', text })
        key += ' targets ' + slot('effect', legacyClause(effect))
        break
      }
      key += part.text.replace(/\b\d+\b/g, n => slot('n', n))
    } else {
      const sign = /^[+−-]/.exec(part.text)?.[0] ?? ''
      const text = part.text.slice(sign.length)
      const n = /\d+/.exec(text)?.[0]
      // Preserve unusual spellings verbatim. Ordinary amounts should use
      // the same numeric slots as live events for plural selection.
      const amount = Number(n)
      const message = n ? named(text.replace(n, '{n}'), {
        n: Number.isSafeInteger(amount) && String(amount) === n ? amount : n,
      }) : msg(text)
      key += sign + slot(part.kind, message)
    }
  }
  if (key === '{card}') return args.card as Message
  const gain = gains.get(key)
  if (gain) return named(gain.key, { card: args.card, types: gain.types })
  const payment = /^Spend \{(counter|credits)\} for ([+−])\{n\} strength$/.exec(key)
  if (payment) return named('Spend {credits} for {change} strength',
    { credits: payment[1] === 'counter' ? named('{counter}', { counter: args.counter }) : args.credits, change: payment[2] + args.n })
  if (Object.keys(args).some(k => k !== 'n' && k !== 'n2')) return named(key, args)
  return legacyMessage(parts.map(p => p.text).join(''))
}

export function legacyLog(raw: string): StructuredLog {
  const { kind, side, tagChange, parts } = parseLog(raw)
  const header = /^Turn (\d+) · (corp|runner)$/i.exec(raw)
  if (header && Number.isSafeInteger(+header[1])) {
    const side = header[2].toLowerCase() as 'runner' | 'corp'
    return { kind, raw, side, turn: +header[1], message: joinMessages([msg('Turn {0}', +header[1]), msg(side === 'corp' ? 'Corp' : 'Runner')]) }
  }
  const clauses: Message[] = []
  let start = 0
  for (let i = 0; i <= parts.length; i++) {
    if (i < parts.length && parts[i].text !== ' · ') continue
    if (i === start + 1 && parts[start].kind === 'text' && parts[i + 1]?.kind === 'text' &&
        (i + 2 === parts.length || parts[i + 2].text === ' · ')) {
      const pair = parts[start].text + ' · ' + parts[i + 1].text
      if (known.has(pair) || recordedChoice(pair)) {
        clauses.push(legacyMessage(pair))
        i += 2
        start = i + 1
        continue
      }
    }
    clauses.push(legacyClause(parts.slice(start, i)))
    start = i + 1
  }
  const entry = { raw, kind, ...(side && { side }), ...(tagChange && { tagChange }), message: joinMessages(clauses) }
  // Some historical spellings and custom labels cannot round-trip through
  // the templates. Preserve those lines verbatim for import and re-export.
  if (!validLog({ ...entry }, raw)) entry.message = msg('@legacy', raw)
  return entry
}
