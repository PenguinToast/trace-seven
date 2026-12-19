// Prepare once, then play shards independently. Stdout is JSON Lines.
// See AI.md for the archive download, criteria and paired comparisons.
import { createHash } from 'node:crypto'
import { closeSync, mkdirSync, openSync, readFileSync, readdirSync, writeFileSync, writeSync } from 'node:fs'
import { join } from 'node:path'
import { cards, type Deck, validate } from '../catalog.ts'
import { strategyTags } from './strategyTags.ts'
import { loadPilot, skirmish } from './skirmish.ts'
import { firstDifference } from './firstDifference.ts'
import { SequenceEvidence } from './sequenceEvidence.ts'

type List = Deck & { id: string; date: string }
type Game = { seed: string; corp: List; runner: List }
const hash = (text: string) => createHash('sha256').update(text).digest('hex')
function* lines<T>(file: string) {
  for (const line of readFileSync(file, 'utf8').split('\n'))
    if (line) yield JSON.parse(line) as T
}

// Publish the reason for every exclusion. No discretionary scoring of
// which decks are competitive, no removal of cards, no name-based merging.
function prepare(file: string, out: string, shards: number) {
  if (!Number.isSafeInteger(shards) || shards < 1 || shards > 256) throw Error('Expected 1–256 shards')
  mkdirSync(out, { recursive: true })
  const index = openSync(join(out, 'index.jsonl'), 'w')
  const write = (fd: number, record: object) => writeSync(fd, JSON.stringify(record) + '\n')
  const pool: Record<Deck['side'], List[]> = { corp: [], runner: [] }
  const seen = new Map<string, string>(), ids = new Set<string>()
  const stats = { published: 0, excluded: 0, duplicate: 0, corp: 0, runner: 0, pairs: 0 }
  for (const list of lines<List>(file)) {
    const { id, identity, name, date, side } = list
    if (!id || ids.has(id)) throw Error('Missing or repeated publication ID ' + id)
    ids.add(id)
    stats.published++
    list.name = id // Long titles are not a deckbuilding error.
    list.format = 'unlimited'
    const meta = { id, identity, name, date, side }
    if (list.cards[identity] === 1) delete list.cards[identity]
    const unknown = [identity, ...Object.keys(list.cards)].filter(k => !Object.hasOwn(cards, k))
    const errors = unknown.length ? ['Unknown ' + unknown.join(', ')] : validate(list)
    if (errors.length) {
      write(index, { ...meta, errors })
      stats.excluded++
      continue
    }
    list.cards = Object.fromEntries(Object.entries(list.cards).sort(([a], [b]) => a < b ? -1 : 1))
    const key = hash(JSON.stringify([identity, list.cards]))
    const equivalent = seen.get(key)
    if (equivalent) {
      write(index, { ...meta, equivalent })
      stats.duplicate++
    } else {
      write(index, { ...meta, key, tags: strategyTags(list) })
      seen.set(key, id)
      pool[side].push(list)
      stats[side]++
    }
  }
  closeSync(index)
  if (!pool.corp.length || !pool.runner.length) throw Error('Empty pool')
  // Separate chronological blocks reduce cross-era mismatches. Shuffle
  // within each block using public UUIDs. Reuse only the smaller pool.
  for (const decks of Object.values(pool)) {
    for (let i = 0; i < decks.length; i += 256)
      decks.splice(i, 256, ...decks.slice(i, i + 256).sort((a, b) => a.id < b.id ? -1 : 1))
  }
  const files = Array.from({ length: shards }, (_, i) => openSync(join(out, 'pairs-' + i + '.jsonl'), 'w'))
  stats.pairs = Math.max(stats.corp, stats.runner)
  for (let n = 0; n < stats.pairs; n++) {
    const corp = pool.corp[n % stats.corp], runner = pool.runner[n % stats.runner]
    const seed = 'nrdb-' + hash(corp.id + runner.id).slice(0, 20)
    write(files[n % shards], { seed, corp, runner })
  }
  for (const fd of files) closeSync(fd)
  writeFileSync(join(out, 'summary.json'), JSON.stringify(stats))
  console.log(stats)
}

// Sample without consulting game results. Keep the rare-package supplement
// separate so it doesn't overrepresent small groups in the overall estimate.
function sample(dir: string) {
  const tags = new Map<string, string[]>()
  for (const row of lines<{ id: string; tags?: string[] }>(join(dir, 'index.jsonl')))
    if (row.tags) tags.set(row.id, row.tags)
  const files = readdirSync(dir).filter(name => /^pairs-\d+\.jsonl$/.test(name)).sort()
  const groups = new Map<string, string[]>()
  const primary = new Set<string>(), extra = new Set<string>(), all = new Set<string>()
  for (const file of files) for (const game of lines<Game>(join(dir, file))) {
    const { seed } = game
    if (all.has(seed)) throw Error('Repeated deal: ' + seed)
    all.add(seed)
    if (parseInt(seed.slice(5, 7), 16) < 8) primary.add(seed)
    for (const d of [game.corp, game.runner]) {
      for (const label of ['id/' + d.identity, ...tags.get(d.id)!]) {
        const bucket = groups.get(label) ?? []
        bucket.push(seed)
        groups.set(label, bucket)
      }
    }
  }
  if (all.size !== JSON.parse(readFileSync(join(dir, 'summary.json'), 'utf8')).pairs)
    throw Error('Incomplete pool')
  for (const [group, seeds] of groups)
    for (const seed of seeds.sort().slice(0, group.startsWith('id/') ? 8 : 32))
      if (!primary.has(seed)) extra.add(seed)

  const first = openSync(join(dir, 'sample.jsonl'), 'w')
  const second = openSync(join(dir, 'additional.jsonl'), 'w')
  for (const file of files) for (const g of lines<Game>(join(dir, file))) {
    const fd = primary.has(g.seed) ? first : extra.has(g.seed) ? second : undefined
    if (fd !== undefined) writeSync(fd, JSON.stringify(g) + '\n')
  }
  closeSync(first)
  closeSync(second)
  console.log({ sample: primary.size, additional: extra.size })
}

async function play(file: string) {
  const { CORP_PILOT, RUNNER_PILOT, TRACE, RESUME } = process.env
  const pilots = { corp: await loadPilot(CORP_PILOT), runner: await loadPilot(RUNNER_PILOT) }
  const alternate = process.env.SWAP_FIRST_CORP
  const fork = alternate ? await firstDifference(pilots.corp, CORP_PILOT, alternate) : undefined
  const done = RESUME && new Set([...lines<{ seed: string }>(RESUME)].map(r => r.seed))
  let found = false
  for (const game of lines<Game>(file)) {
    const { seed, corp, runner } = game
    if (TRACE && TRACE !== seed || done && done.has(seed)) continue
    found = true
    const ids = { seed, corp: corp.id, runner: runner.id }
    try {
      const evidence = process.env.SEQUENCES === '1' ? new SequenceEvidence() : undefined
      const branch = fork?.()
      const outcome = skirmish(seed, game, branch ? { ...pilots, corp: branch.corp } : pilots, 'hard', !!TRACE, evidence)
      console.log(JSON.stringify({ ...ids, ...outcome, ...branch?.evidence, evidence }))
    } catch (e) {
      console.error(seed, e)
      console.log(JSON.stringify({ ...ids, error: String(e) }))
      process.exitCode = 1
    }
  }
  if (TRACE && !found) throw Error('No such deal in ' + file)
}

const [action, file, out, shards] = process.argv.slice(2)
if (action === 'prepare' && file && out) prepare(file, out, Number(shards ?? '1'))
else if (action === 'sample' && file) sample(file)
else if (action === 'play' && file) await play(file)
else throw Error('Expected prepare decks.jsonl OUT [shards], sample OUT or play pairs-N.jsonl')
