/** E626. Dry-run a second cycle without changing any queued registration.
 * Every new pair differs by one physical copy on only one side. All titles,
 * identities and deck sizes stay fixed. No play, scores or learner inputs.
 */
import { createHash } from 'node:crypto'
import { cards, validate, type Deck } from '../../../catalog.ts'
import { matchups } from '../decks.ts'

const key = (d: Deck) => JSON.stringify([d.identity, Object.entries(d.cards).sort()])
type Pair = [Deck, Deck]
const pairKey = ([corp, runner]: Pair) => key(corp) + '/' + key(runner)

// Require both titles to remain in the list. Keep faction, card type,
// agenda point distribution and breaker counts before validating the list.
function alternatives(deck: Deck, blocked: Set<string>) {
  const options: Deck[] = []
  for (const [id, count] of Object.entries(deck.cards)) {
    if (count < 2) continue
    const from = cards[id]
    for (const [other, n] of Object.entries(deck.cards)) {
      const to = cards[other]
      if (id === other || n >= to.copies || from.faction !== to.faction || from.type !== to.type ||
          from.points !== to.points || from.subtypes.includes('icebreaker') !== to.subtypes.includes('icebreaker')) continue
      const candidate = { ...deck, cards: { ...deck.cards, [id]: count - 1, [other]: n + 1 } }
      if (!blocked.has(key(candidate)) && !validate(candidate).length) options.push(candidate)
    }
  }
  return options
}

function assign(lists: Map<string, Deck>, reserved: Set<string>) {
  const blocked = new Set([...reserved, ...lists.keys()])
  const options = new Map([...lists].map(([id, d]) => [id, alternatives(d, blocked)]))
  // Stable maximum matching. A viable deck may need to give up its first
  // choice to leave a unique replacement for another list.
  const owner = new Map<string, string>(), replacement = new Map<string, Deck>()
  function add(id: string, seen: Set<string>): boolean {
    for (const deck of options.get(id)!) {
      const k = key(deck)
      if (seen.has(k)) continue
      seen.add(k)
      const old = owner.get(k)
      if (!old || add(old, seen)) {
        owner.set(k, id)
        replacement.set(id, deck)
        return true
      }
    }
    return false
  }
  for (const id of lists.keys()) add(id, new Set())
  return replacement
}

export function standardRotation() {
  const first = matchups('standard')
  const reserved = new Set([...matchups('swiss'), ...matchups('dev')].flat().map(key))
  const lists = ([0, 1] as const).map(side => new Map(first.map(p => [key(p[side]), p[side]])))
  const cycle = Math.min(...lists.map(x => x.size))
  const [corp, runner] = lists.map(m => assign(m, reserved))
  function pairs(round: number): Pair[] {
    if (!Number.isInteger(round) || round < 0 || round >= 2 * cycle) throw Error('Expected the first two cycles')
    return matchups('standard', round).map(([c, r]): Pair => {
      if (round < cycle) return [c, r]
      const c2 = corp.get(key(c)), r2 = runner.get(key(r))
      // Alternate which seat changes when both have an eligible list.
      if (c2 && (!r2 || round % 2 === 0)) return [c2, r]
      return [c, r2 ?? r]
    })
  }
  return { pairs, cycle, lists: lists.map(m => m.size), assigned: [corp.size, runner.size] }
}

export function checkRotation(rounds: number) {
  const { pairs, cycle, lists, assigned } = standardRotation()
  const before = new Set<string>(), after = new Set<string>()
  const hash = createHash('sha256')
  const changed = [0, 0]
  let games = 0
  for (let i = 0; i < rounds; i++) {
    const stock = matchups('standard', i)
    const row = pairs(i)
    for (const [j, pair] of row.entries()) {
      const a = stock[j], original = pairKey(a), alternate = pairKey(pair)
      if (!before.has(original) && alternate !== original) throw Error('Changed an unplayed pair')
      if (alternate !== original && after.has(alternate)) throw Error('Replacement collides')
      before.add(original)
      after.add(alternate)
      games++
      if (alternate === original) continue
      let swaps = 0
      for (const side of [0, 1]) {
        const source = a[side], target = pair[side]
        if (source === target) continue
        const diff = Object.entries(source.cards).map(([k, n]) => target.cards[k] - n).filter(n => n !== 0)
        if (target.identity !== source.identity || target.side !== source.side || target.format !== 'standard' ||
            Object.keys(target.cards).length !== Object.keys(source.cards).length ||
            diff.length !== 2 || !diff.includes(-1) || !diff.includes(1)) throw Error('Invalid one-copy change')
        changed[side]++
        swaps++
      }
      if (swaps !== 1) throw Error('Expected one changed seat')
    }
    hash.update(JSON.stringify(row))
  }
  return { rounds, cycle, games, lists, assigned, changed, original: before.size, revised: after.size,
    residual: games - after.size, sha256: hash.digest('hex') }
}

if (import.meta.main) console.log(JSON.stringify(checkRotation(240)))
