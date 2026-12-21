/** E1170. Load a separate current Match with the frozen compact-9 card prefix.
 * Run via Bun with MAIN_GAME --catalog or MAIN_GAME --play PAIR.json.
 * Keep validation and match rules on the current engine. The neural catalog
 * includes banned and historical designs even when a list cannot use them.
 */
import { createHash } from 'node:crypto'
import { mkdtempSync, readFileSync, realpathSync, rmdirSync, unlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { resolve } from 'node:path'
import { createInterface } from 'node:readline'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { cards as frozen, type Card, type Deck } from '../../../catalog.ts'
import type { Side, View } from '../../../types.ts'
import vocabulary from '../../rust/compact_titles.json' with { type: 'json' }
import { checkVisible, trainingMap } from './catalog_preflight.ts'

type Catalog = typeof import('../../../catalog.ts') & { historicalIds: Set<string>; rebootIds: Set<string> }
type Lists = typeof import('../../../lists.ts')
const research = realpathSync(fileURLToPath(new URL('../../../', import.meta.url)))
const pinned = '7bec59072bbf5dcb0e49ee43bb26e60fc86a53d0c2b44e507b3ffcd6dc57135c'
const pairs = {
  standard: { corp: 'spar-hb', runner: 'spar-anarch', seed: 'e1170-standard' },
  historical: { corp: 'nrdb7c54fc80-5de7-4372-8f15-cd94d3035123', runner: 'nrdb7a533a74-68c0-4d74-8a53-0e424123e7c0',
    seed: 'e1170-historical' },
  reboot: { corp: 'reboot-precon-15', runner: 'reboot-precon-4', seed: 'e1170-reboot' },
}

function design(c: Card) {
  const { id, code, side, title, type, faction, subtypes, faces, text, unique, cost, strength,
    trash, advancement, points, memory, link, influence } = c
  return { id, code, side, title, type, faction, subtypes, faces, text, unique, cost, strength,
    trash, advancement, points, memory, link, influence }
}

// The print order, not the current registry's insertion order, defines every
// registration, including the opponent's and the original checkpoint's.
export function physicalMap(ids: readonly string[]) {
  const lookup = new Map(ids.map((id, i) => [id, i + 1]))
  if (lookup.size !== ids.length || ids.length > 32767) throw Error('Invalid physical print table')
  const index = (id: string) => {
    const n = lookup.get(id)
    if (!n) throw Error('Unknown or replay-only print')
    return n
  }
  function registration(d: Deck) {
    return { identity: index(d.identity), cards: Object.keys(d.cards).sort().map(id => [index(id), d.cards[id]]) }
  }
  return { index, registration, prints: ids.length, aliases: 0, overflow: 0 }
}

export function expanded(catalog: Catalog) {
  const primary = Object.keys(frozen).sort()
  const base = trainingMap(primary, catalog.cards)
  const added = Object.keys(catalog.cards).filter(id => !Object.hasOwn(frozen, id)).sort()
  const ids = primary.concat(added)
  const map = physicalMap(ids)
  if (ids.length !== base.prints ||
      createHash('sha256').update(JSON.stringify(ids)).digest('hex') !== pinned)
    throw Error('Changed extended vocabulary. Preserve every existing card number before updating.')
  const codes = new Set<string>()
  const cards = ids.map(id => {
    const card = catalog.cards[id]
    if (!card || card.id !== id || card.replayOnly || !card.code || codes.has(card.code)) throw Error('Invalid print ' + id)
    codes.add(card.code)
    if (Object.hasOwn(frozen, id)) {
      if (map.index(id) !== base.index(id) || !isDeepStrictEqual(design(frozen[id]), design(card))) throw Error('Changed print ' + id)
      return design(frozen[id])
    }
    if (catalog.historicalIds.has(id) === catalog.rebootIds.has(id)) throw Error('Unclassified design ' + id)
    return design(card)
  })
  const historical = added.filter(id => catalog.historicalIds.has(id))
  const reboot = added.filter(id => catalog.rebootIds.has(id))
  return { ids, map, doc: { cards, historical, reboot, pairs } }
}

type Expansion = ReturnType<typeof expanded>
function record(x: unknown): x is Record<string, unknown> {
  return !!x && typeof x === 'object' && !Array.isArray(x)
}

export function registration(pair: unknown, catalog: Pick<Catalog, 'validate'>, lists: Lists,
  map: ReturnType<typeof physicalMap>) {
  if (!record(pair) || Object.keys(pair).length !== 3 || !Object.hasOwn(pair, 'corp') ||
      !Object.hasOwn(pair, 'runner') || typeof pair.seed !== 'string' || !pair.seed.trim()) throw Error('Invalid pair')
  function deck(side: Side, input: unknown): Deck {
    if (typeof input === 'string') {
      if (!Object.hasOwn(lists.library, input)) throw Error('Unknown deck')
      input = lists.library[input]
    }
    const fields = ['name', 'format', 'identity', 'side', 'cards', 'plan']
    if (!record(input) || Object.keys(input).some(key => !fields.includes(key)) ||
        input.side !== side || typeof input.name !== 'string' || /[\p{Cc}\p{Cs}\p{Bidi_Control}]/u.test(input.name) ||
        typeof input.format !== 'string' || typeof input.identity !== 'string' || !record(input.cards) ||
        input.plan !== undefined && typeof input.plan !== 'string') throw Error('Invalid deck shape')
    const cards: Deck['cards'] = Object.create(null)
    for (const [id, count] of Object.entries(input.cards)) {
      if (typeof count !== 'number' || !Number.isSafeInteger(count) || count < 1 || count > 99)
        throw Error('Invalid card count')
      cards[id] = count
    }
    // Drop coaching text. Resolve every print before the engine checks legality,
    // even when a replay-only alias would be accepted by an older edition.
    const d = { name: input.name, side, identity: input.identity, format: input.format, cards }
    map.registration(d)
    if (catalog.validate(d).length) throw Error('Illegal deck')
    return d
  }
  const corp = deck('corp', pair.corp), runner = deck('runner', pair.runner)
  if (!lists.canPair(corp, runner)) throw Error('Incompatible deck pair')
  return { corp, runner, seed: pair.seed }
}

// Build private copies of just the compact encoders. Their normal imports
// and all running training, reference and control processes stay intact.
export async function encoder(ext: Expansion): Promise<typeof import('../../rust/tensor.ts')> {
  const temp = mkdtempSync(resolve(tmpdir(), 'trace7-e1170-'))
  const files: string[] = []
  function write(name: string, data: string) {
    const path = resolve(temp, name)
    writeFileSync(path, data, { flag: 'wx' })
    files.push(path)
  }
  function replace(text: string, from: string, to: string) {
    if (text.split(from).length !== 2) throw Error('Unrecognized compact encoder ' + from)
    return text.replace(from, () => to)
  }
  const modulePath = (name: string) => JSON.stringify(pathToFileURL(resolve(research, name)).href)
  try {
    const titles: Record<string, string> = { ...vocabulary }
    for (const c of ext.doc.cards) if (!Object.hasOwn(frozen, c.id)) titles[c.id] = c.title
    write('compact_titles.json', JSON.stringify(titles))
    write('designs.json', JSON.stringify(ext.doc.cards))
    write('prints.ts', "import rows from './designs.json' with { type: 'json' }\n" +
      'export const order = rows.map(c => c.id)\nexport const cards = Object.fromEntries(rows.map(c => [c.id,c]))\n')
    for (const file of ['neural/encode', 'neural/encode2', 'rust/tensor', 'rust/live', 'rust/captions', 'rust/corp_text']) {
      let source = readFileSync(resolve(research, 'bench/' + file + '.ts'), 'utf8')
      if (['neural/encode', 'neural/encode2', 'rust/tensor', 'rust/captions'].includes(file)) {
        source = replace(source, "import { cards } from '../../catalog.ts'", "import { cards, order } from './prints.ts'")
        if (file !== 'rust/captions') source = replace(source, 'Object.keys(cards).sort()', 'order')
      }
      if (file === 'neural/encode') source = replace(source, "'../../ai/revealed.ts'", modulePath('ai/revealed.ts'))
      if (file === 'rust/tensor') {
        source = replace(source, "'../../engine/eventWindow.ts'", modulePath('engine/eventWindow.ts'))
        source = replace(source, "'../neural/encode2.ts'", "'./encode2.ts'")
      }
      write(file.split('/')[1] + '.ts', source)
    }
    return await import(pathToFileURL(resolve(temp, 'tensor.ts')).href)
  } finally {
    for (const p of files) unlinkSync(p)
    rmdirSync(temp)
  }
}

export const profile = { forced_passes: true, live_ice: true, subroutines: true, captions: true,
  run_history: true, access_links: true, current_links: true }

/** The current Corp install menu uses a host address in the destination
 * field. Resolve it exclusively against revealed root cards. A hosted
 * install and a normal install at the same site must have different
 * targets. The physical handle is only a lookup key, never a feature.
 * Keep the original action keys and order for Match.apply. */
export function visibleInstalls(v: View): View {
  if (v.side !== 'corp' || !v.actions.some(a => a.server?.startsWith('host/'))) return v
  const actions = v.actions.map(a => {
    if (!a.server?.startsWith('host/')) return a
    const sites = v.servers.flatMap(s => s.root
      .filter(f => f.rezzed && f.id && 'host/' + f.uid === a.server)
      .map(f => ({ server: s.id, target: f.uid })))
    if (sites.length !== 1 || a.target && a.target !== sites[0].target ||
        a.kind !== 'play' && !(a.kind === 'choice' && a.pickPurpose === 'install'))
      throw Error('Unresolved visible install destination')
    return { ...a, ...sites[0] }
  })
  return { ...v, actions }
}

export function checkFrame(packed: Int16Array, side: Side, choices: number) {
  const [board, menu, pick, reward, seat] = packed
  if (board < 1 || menu < 1 || menu !== choices || pick !== -1 || reward !== 0 || seat !== Number(side === 'runner') ||
      packed.length !== 52 + 33 * board + 36 * menu || !packed.subarray(-board).every(n => n === -1))
    throw Error('Unmasked or malformed compact frame')
}

async function play(Engine: typeof import('../../../engine.ts').Match, seed: string, decks: Record<Side, Deck>, ext: Expansion) {
  const { policyObservation, RunHistory, words, POLICY_LIMIT } = await encoder(ext)
  const { corp, runner } = decks
  const timing = { corp: { manualWindows: true }, runner: { manualWindows: true } }
  const game = new Engine(seed, corp, runner, undefined, undefined, false,
    corp.format === runner.format ? corp.format : undefined, timing, 'headless')
  const history = new RunHistory()
  const previous: Partial<Record<Side, number[]>> = {}
  const input = createInterface({ input: process.stdin, crlfDelay: Infinity, terminal: false })
  const replies = input[Symbol.asyncIterator]()
  let steps = 0, passes = 0
  try {
    while (!game.winner) {
      if (steps >= POLICY_LIMIT) throw Error('Incomplete match')
      const side = game.actingSeat, v = visibleInstalls(game.project(side))
      if (v.side !== side || !v.actions.length) throw Error('Invalid acting seat')
      if (v.actions.length === 1 && v.actions[0].kind === 'continue') {
        game.apply(side, v.actions[0].key)
        passes++
        steps++
        continue
      }
      checkVisible(v, ext.map)
      const other = side === 'corp' ? runner : corp
      const row = policyObservation(v, other.cards, previous[side], profile, history)
      const packed = words(row)
      checkFrame(packed, side, v.actions.length)
      process.stdout.write(JSON.stringify({ side, row: Array.from(packed) }) + '\n')
      const answer = await replies.next()
      if (answer.done || !/^(0|[1-9]\d*)$/.test(answer.value)) throw Error('Invalid reply')
      const choice = Number(answer.value)
      if (!Number.isSafeInteger(choice) || choice >= v.actions.length) throw Error('Choice outside legal menu')
      previous[side] = (row.historyActions ?? row.actions)[choice]
      game.apply(side, v.actions[choice].key)
      steps++
    }
    if (game.winner !== 'corp' && game.winner !== 'runner') throw Error('Invalid terminal')
    console.log(JSON.stringify({ winner: game.winner, steps, passes }))
  } finally {
    input.close()
    process.stdin.pause()
  }
}

if (import.meta.main) {
  const [game, mode, path, ...extra] = process.argv.slice(2)
  const root = realpathSync(game)
  if (root === research || extra.length) throw Error('Expected a separate current engine')
  const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
  const catalog: Catalog = await load('catalog.ts'), lists: Lists = await load('lists.ts')
  const ext = expanded(catalog)
  if (mode === '--catalog' && !path) {
    for (const [kind, pair] of Object.entries(pairs)) {
      const { corp, runner } = registration(pair, catalog, lists, ext.map)
      for (const d of [corp, runner]) {
        const seen = [d.identity, ...Object.keys(d.cards)]
        if (kind === 'historical' && !seen.some(id => catalog.historicalIds.has(id)) ||
            kind === 'reboot' && !seen.some(id => catalog.rebootIds.has(id)) ||
            kind === 'standard' && d.format !== 'standard') throw Error('Invalid preset ' + kind)
      }
    }
    console.log(JSON.stringify(ext.doc))
  } else if (mode === '--play' && path) {
    const pair = registration(JSON.parse(readFileSync(path, 'utf8')), catalog, lists, ext.map)
    const { Match }: typeof import('../../../engine.ts') = await load('engine.ts')
    await play(Match, pair.seed, pair, ext)
  } else throw Error('Expected --catalog or --play PAIR.json')
}
