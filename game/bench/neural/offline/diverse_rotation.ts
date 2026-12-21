/** E985. Generate only the requested indexed slice, or use --check without
 * writing a table. Reserve all of E978 even when a study uses only a prefix.
 * bun bench/neural/offline/diverse_rotation.ts --start 1832 --count 240
 */
import { createHash } from 'node:crypto'
import { parseArgs } from 'node:util'
import { cards, type Deck } from '../../../catalog.ts'
import { matchups, variedPasses } from '../decks.ts'
import { eligibility } from './after_rotation.ts'

const first = 1832
const physical = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
const titles = (d: Deck) => JSON.stringify([d.identity, Object.keys(d.cards).sort()])
const stock = (round: number) => [...matchups('standard', round), ...matchups('varied', round)]
type List = { deck: Deck; id: number }
type Choices = { base: List; variants: List[]; cursor: number; grow: () => List | undefined }
type Pair = [List, List]

// Through E978 the ordinary schedule uses stock or one copy transfer
// from stock. One transfer has L1 distance two and never removes a title.
// Keep two complete transfers and require distance >=4 from *every*
// compatible source, even across formats, ignoring names and key order.
function* variants(d: Deck, sources: Deck[], eligible: (d: Deck) => boolean) {
  const moves: [string, string][] = [], entries = Object.entries(d.cards)
  for (const [from, n] of entries) if (n > 1) {
    for (const [to, m] of entries) {
      const a = cards[from], b = cards[to]
      if (from !== to && m < b.copies && a.faction === b.faction && a.type === b.type &&
          a.points === b.points && a.subtypes.includes('icebreaker') === b.subtypes.includes('icebreaker'))
        moves.push([from, to])
    }
  }
  // Spread changes across the list rather than always drawing the first
  // donor. A fixed per-list order keeps slices reproducible.
  const rank = createHash('sha256').update(physical(d)).digest().readUInt32LE()
  const seen = new Set<string>()
  for (let gap = 1; gap < moves.length; gap++) for (let i = 0; i + gap < moves.length; i++) {
    const [a, b] = moves[(i + rank) % moves.length], [c, e] = moves[(i + gap + rank) % moves.length]
    if (a === e || b === c) continue
    const counts = { ...d.cards }
    counts[a]--
    counts[b]++
    counts[c]--
    counts[e]++
    if (!counts[a] || counts[b] > cards[b].copies) continue
    if (sources.some(base => {
      let distance = 0
      for (const id in counts) if ((distance += Math.abs(counts[id] - base.cards[id])) >= 4) return false
      return true
    })) continue
    const candidate = { ...d, cards: counts }, key = physical(candidate)
    if (seen.has(key) || !eligible(candidate)) continue
    seen.add(key)
    yield candidate
  }
}

export function diverseRotation(start: number, count: number, checkOnly = false) {
  if (!Number.isSafeInteger(start) || !Number.isSafeInteger(count) || start < first || count < 1 ||
      !Number.isSafeInteger(start + count)) throw Error('Expected a slice starting at round 1832 or later')
  if (variedPasses !== 3 || matchups('standard').length !== 161 || matchups('varied').length !== 271)
    throw Error('Changed standard or varied schedule')
  const valid = eligibility(), groups = new Map<string, Deck[]>(), originals = new Set<string>()
  for (const deck of [...stock(0), ...stock(1), ...stock(2), ...matchups('all')].flat()) {
    if (originals.has(physical(deck))) continue
    originals.add(physical(deck))
    const k = titles(deck), group = groups.get(k) ?? []
    group.push(deck)
    groups.set(k, group)
  }
  const ids = new Map<string, number>(), options = new Map<Deck, Choices>()
  function identify(deck: Deck): List {
    const k = physical(deck), id = ids.get(k) ?? ids.size
    ids.set(k, id)
    return { deck, id }
  }
  const lessons = matchups('starter').map(pair => pair.map(identify))
  if (lessons.length !== 2 || lessons.flat().some(v => !valid(v.deck))) throw Error('Changed lesson decks')
  for (let pass = 0; pass < 3; pass++) {
    const exposure = new Set(stock(pass).flat().flatMap(d => [d.identity, ...Object.keys(d.cards)]))
    if (exposure.size !== 613 || Object.keys(cards).some(id => !exposure.has(id))) throw Error('Incomplete title coverage')
  }
  function choices(deck: Deck) {
    const hit = options.get(deck)
    if (hit) return hit
    if (!originals.has(physical(deck)) || !valid(deck)) throw Error('Invalid stock list ' + deck.name)
    const candidates = variants(deck, groups.get(titles(deck))!, valid)
    const current: List[] = []
    const grow = () => {
      const next = candidates.next()
      if (next.done) return
      const list = identify(next.value)
      current.push(list)
      return list
    }
    const item = { base: identify(deck), variants: current, cursor: 0, grow }
    // Reuse a small menu of variants across opponents. Expand on
    // demand when a singleton exhausts another list's available menu.
    for (let i = 0; i < 12; i++) if (!grow()) break
    options.set(deck, item)
    return item
  }

  const used = new Map<number, Set<number>>()
  const available = (c: List, r: List) => !used.get(c.id)?.has(r.id)
  function find(c: Choices, r: Choices, preferRunner: boolean): Pair | undefined {
    for (const runner of [preferRunner, !preferRunner]) {
      const side = runner ? r : c
      for (let i = 0; i < side.variants.length; i++) {
        const v = side.variants[side.cursor++ % side.variants.length]
        const pair: Pair = runner ? [c.base, v] : [v, r.base]
        if (available(...pair)) return pair
      }
    }
    for (const runner of [preferRunner, !preferRunner]) {
      const side = runner ? r : c
      for (let v = side.grow(); v; v = side.grow()) {
        const pair: Pair = runner ? [c.base, v] : [v, r.base]
        if (available(...pair)) return pair
      }
    }
    for (const a of c.variants) for (const b of r.variants) if (available(a, b)) return [a, b]
  }

  const decks: Deck[] = [], index = new Map<List, number>(), registrations: [number, number][][] = []
  const lookup = (v: List) => {
    if (!index.has(v)) index.set(v, decks.push(v.deck) - 1)
    return index.get(v)!
  }
  let swaps = 0, corp = 0, runner = 0, both = 0
  const digest = createHash('sha256')
  for (let round = first; round < start + count; round++) {
    const source = stock(round)
    if (source.length !== 432) throw Error('Changed schedule length')
    const rows: Pair[] = [], output: [number, number][] = []
    function put(i: number, pair: Pair) {
      const [a, b] = pair
      const opponents = used.get(a.id) ?? new Set<number>()
      opponents.add(b.id)
      used.set(a.id, opponents)
      rows[i] = pair
    }
    for (let i = 0; i < 430; i++) {
      const from = i < 161 ? 0 : 161, end = i < 161 ? 161 : 430
      const [c, r] = source[i]
      const prefer = (i + round) % 2 === 1
      const direct = find(choices(c), choices(r), prefer)
      if (direct) {
        put(i, direct)
        continue
      }
      // Singleton lists have no spare copies. Exchange their opponents
      // within the format and keep both registrations fresh.
      for (let n = 0; n < end - from; n++) {
        const j = from + (n + i + round) % (end - from)
        if (j === i) continue
        const [other, rival] = source[j]
        const a = find(choices(c), choices(rival), prefer)
        if (!a) continue
        const b = find(choices(other), choices(r), !prefer)
        if (!b || (a[0].id === b[0].id && a[1].id === b[1].id)) continue
        if (j < i) used.get(rows[j][0].id)!.delete(rows[j][1].id)
        source[i] = [c, rival]
        source[j] = [other, r]
        put(i, a)
        if (j < i) put(j, b)
        if (round >= start) swaps++
        break
      }
      if (!rows[i]) throw Error('Exhausted at ' + round + '/' + i)
    }
    if (round < start) continue
    for (const [i, [a, b]] of rows.entries()) {
      const changedCorp = a.deck !== source[i][0], changedRunner = b.deck !== source[i][1]
      if (!changedCorp && !changedRunner) throw Error('No new list')
      if (changedCorp && changedRunner) both++
      else if (changedCorp) corp++
      else runner++
      output.push([lookup(a), lookup(b)])
    }
    for (const [a, b] of lessons) output.push([lookup(a), lookup(b)])
    if (!checkOnly) registrations.push(output)
    digest.update(JSON.stringify(output))
  }
  const distinct = [...used.values()].reduce((n, group) => n + group.size, 0)
  if (distinct !== (start + count - first) * 430) throw Error('Duplicate physical pair')
  const counts = { start, count, originals: originals.size, decks: decks.length, distinct, swaps, corp, runner, both,
    deckHash: createHash('sha256').update(JSON.stringify(decks)).digest('hex'), pairHash: digest.digest('hex') }
  return { decks, registrations, counts }
}

if (import.meta.main) {
  const { values } = parseArgs({ options: {
    start: { type: 'string' }, count: { type: 'string' }, check: { type: 'boolean' },
  } })
  const { decks, registrations, counts } = diverseRotation(Number(values.start), Number(values.count), values.check)
  console.error(JSON.stringify(counts))
  if (!values.check) process.stdout.write(JSON.stringify({ decks, registrations }) + '\n')
}
