/** Exercise the expanded print table on legal, reproducible registrations.
 * This is an input-coverage workload. The decks are not strength tests. */
import { createHash } from 'node:crypto'
import { realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import type { Deck, Card } from '../../../catalog.ts'
import { expanded, registration } from './expanded_catalog.ts'

type Catalog = Parameters<typeof expanded>[0] & {
  cardLegality(c: Card, format: string): string
  copyLimit(i: Card, c: Card, format: string): number
  factionLocked(i: Card, c: Card): boolean
  outOfFaction(i: Card, c: Card): boolean
  identityDeckRules: Record<string, { factionAgendas?: number }>
  deckStats(deck: Deck): { required: number; limit: number | null; influence: number; size: number; points: number }
}

const reboot = 'history:reboot-new_normal:'
const digest = (v: unknown) => createHash('sha256').update(JSON.stringify(v)).digest('hex')
const prints = (d: Deck) => [d.identity, ...Object.keys(d.cards)]

// One deck per eligible identity. Start with unseen designs and fill
// the remaining slots in stable shuffled order. Let the current catalog
// decide agenda requirements, influence, copy caps and final legality.
function build(c: Catalog, identity: Card, format: string, cards: Card[], used: Set<string>, target?: Card) {
  const side = identity.side
  const d: Deck = { side, format, identity: identity.id, name: 'Coverage ' + identity.code, cards: Object.create(null) }
  const order = new Map(cards.map(x => [x, digest([identity.id, x.id])]))
  const legal = cards.filter(x => x.side === side && x.type !== 'identity' && !c.factionLocked(identity, x))
  const cost = (x: Card) => x === target ? -1 : 4 * Number(used.has(x.id)) +
    (c.outOfFaction(identity, x) ? x.faction.startsWith('neutral_') ? 1 : 2 : 0)
  legal.sort((x, y) => cost(x) - cost(y) || (order.get(x)! < order.get(y)! ? -1 : 1))
  const { required, limit } = c.deckStats(d)
  const factionCap = c.identityDeckRules[identity.id]?.factionAgendas
  const factions = new Map<string, number>()
  let points = 0, size = 0
  for (const agendas of [true, false]) {
    const pool = legal.filter(x => (x.type === 'agenda') === agendas)
    const done = () => agendas ? points >= required : size >= identity.minSize
    while (!done()) {
      const before = size
      for (const x of pool) {
        const n = d.cards[x.id] ?? 0
        if (n >= c.copyLimit(identity, x, format) || points + (x.points ?? 0) > required + 1) continue
        const count = factions.get(x.faction) ?? 0
        if (agendas && factionCap && !x.faction.startsWith('neutral_') && count >= factionCap) continue
        d.cards[x.id] = n + 1
        if (limit !== null && c.deckStats(d).influence > limit) {
          if (n) d.cards[x.id] = n
          else delete d.cards[x.id]
          continue
        }
        if (agendas) factions.set(x.faction, count + 1)
        points += x.points ?? 0
        size++
        if (done()) break
      }
      if (size === before) throw Error('Could not complete ' + identity.id)
    }
  }
  const issues = c.validate(d)
  if (issues.length) throw Error(identity.id + ': ' + issues.join(', '))
  return d
}

export async function coverage(game: string) {
  const root = realpathSync(game)
  const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
  const catalog: Catalog = await load('catalog.ts')
  const lists: Parameters<typeof registration>[2] = await load('lists.ts')
  const ext = expanded(catalog)
  const cards = ext.ids.map(id => catalog.cards[id])
  const used = new Set<string>()
  const pairs: ReturnType<typeof registration>[] = []
  function add(corp: Deck, runner: Deck) {
    const pair = registration({ corp, runner, seed: 'cover-e1227/' + pairs.length }, catalog, lists, ext.map)
    for (const id of [...prints(pair.corp), ...prints(pair.runner)]) used.add(id)
    pairs.push(pair)
  }
  for (const f of ['starter', 'boosted']) add(catalog.decks[f+'-corp'], catalog.decks[f+'-runner'])
  for (const format of ['unlimited', reboot]) {
    const isNew = (x: Card) => catalog.rebootIds.has(x.id) === (format === reboot)
    const eligible = cards.filter(x => catalog.cardLegality(x, format) === 'legal')
    const ids = eligible.filter(x => isNew(x) && x.type === 'identity')
    const decks: Record<Deck['side'], Deck[]> = { corp: [], runner: [] }
    const schedule = (d: Deck) => {
      decks[d.side].push(d)
      for (const id of prints(d)) used.add(id)
    }
    for (const id of ids) schedule(build(catalog, id, format, eligible, used))
    for (const card of eligible) {
      if (!isNew(card) || used.has(card.id)) continue
      const id = ids.find(x => x.side === card.side && !catalog.factionLocked(x, card) &&
        (!catalog.outOfFaction(x, card) || card.faction.startsWith('neutral_')))
      if (!id) throw Error('No host identity for ' + card.id)
      const d = build(catalog, id, format, eligible, used, card)
      if (!d.cards[card.id]) throw Error('Missing target ' + card.id)
      schedule(d)
    }
    const { corp, runner } = decks
    for (let i = 0; i < Math.max(corp.length, runner.length); i++) add(corp[i % corp.length], runner[i % runner.length])
  }
  const registered = new Set(pairs.flatMap(p => [...prints(p.corp), ...prints(p.runner)]))
  const omitted = cards.filter(x => !registered.has(x.id))
  if (omitted.some(x => x.formats.length)) throw Error('Missed eligible design')
  const summary = { pairs: pairs.length, registered: registered.size,
    identities: cards.filter(x => x.type === 'identity' && registered.has(x.id)).length,
    omitted: omitted.map(x => x.id), hash: digest(pairs) }
  return { root, pairs, summary, ext }
}

if (import.meta.main) {
  const [game, flag, ...rest] = process.argv.slice(2)
  if (!game || flag && flag !== '--pairs' || rest.length) throw Error('Expected MAIN_GAME [--pairs]')
  const { pairs, summary } = await coverage(game)
  console.log(JSON.stringify(flag ? { pairs, summary } : summary))
}
