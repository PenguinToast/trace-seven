import { cards } from '../../catalog.ts'
import type { Side } from '../../types.ts'

export type LogPart = {
  kind: 'text' | 'card' | 'damage' | 'points' | 'credits' | 'clicks' | 'tags' | 'counter' | 'server'
  text: string
  id?: string
  face?: number
}
export type LogEvent = {
  kind: 'damage' | 'score' | 'tags' | 'run' | 'ice' | 'economy' | 'result' | 'other'
  tagChange?: 'gain' | 'loss'
  side?: Side
  parts: LogPart[]
}

// Use only the name printed in this seat's log. Looking at the board now
// would reveal facedown cards or link an old event to the wrong copy.
const names = new Map<string, LogPart>()
for (const card of Object.values(cards)) {
  names.set(card.title, { kind: 'card', text: card.title, id: card.id })
  card.faces.forEach(({ title }, i) =>
    names.set(title, { kind: 'card', text: title, id: card.id, face: i + 1 }),
  )
}

export const namedCard = (name: string) => names.get(name)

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
  const card = names.get(text)
  if (card) parts.push(card)
  else prose(parts, text)
}

function list(parts: LogPart[], text: string) {
  // Rejoin the comma in names such as Daeg, First Net-Cat.
  const entries = text.split(/(, | \/ )/)
  for (let i = 0; i < entries.length; i += 2) {
    if (i) prose(parts, entries[i - 1])
    const compound = i + 2 < entries.length && names.get(entries[i] + entries[i + 1] + entries[i + 2])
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
  if (move && names.has(move[2]) && names.has(move[3])) {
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
  if (ability && names.has(ability[1])) {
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
