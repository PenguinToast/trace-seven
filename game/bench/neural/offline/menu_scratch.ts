/** E1123. Replay choices from fresh Scratch games against the independent
 * current engine. Inputs are from menu_scratch.py. No policy runs in TS.
 */
import { createHash } from 'node:crypto'
import { readFileSync, realpathSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { isDeepStrictEqual } from 'node:util'
import { cards, validate, type Deck } from '../../../catalog.ts'
import { Match } from '../../../engine.ts'
import { canPair } from '../../../lists.ts'
import { currentTape, readMap, trainingMap } from './catalog_preflight.ts'

const [dir, dealsPath, tracePath] = process.argv.slice(2)
const root = realpathSync(dir)
const load = (file: string) => import(pathToFileURL(resolve(root, file)).href)
const candidate: typeof import('../../../catalog.ts') = await load('catalog.ts')
const other: typeof import('../../../lists.ts') = await load('lists.ts')
const { Match: Engine }: typeof import('../../../engine.ts') = await load('engine.ts')
if (Engine === Match || candidate.cards === cards) throw Error('Engine roots aliased')
const map = readMap(root, candidate.cards), base = trainingMap(Object.keys(cards), cards)
const hash = (raw: Buffer) => createHash('sha256').update(raw).digest('hex')
const deals = readFileSync(dealsPath), tape = readFileSync(tracePath)
const cfg: { games: number, pairs: [Deck, Deck][], seed: string } = JSON.parse(deals.toString())
const trace: { choices: number[][], checked: unknown[] } = JSON.parse(tape.toString())
const games = cfg.games
if (games !== 432 || [cfg.pairs, trace.choices, trace.checked].some(a => !Array.isArray(a) || a.length !== games))
  throw Error('Incomplete Scratch course')
const modern = { games, steps: 0, rows: 0, passes: 0 }, mismatches: ReturnType<typeof currentTape>['checked'][] = []
const exposed = new Set<string>(), formats: Record<string, number> = {}
for (let i = 0; i < games; i++) {
  const pair = cfg.pairs[i], [corp, runner] = pair
  if (corp.side !== 'corp' || runner.side !== 'runner' || !canPair(corp, runner) || !other.canPair(corp, runner))
    throw Error('Invalid pair ' + i)
  const fmt = corp.format
  if (!fmt || fmt !== runner.format) throw Error('Inconsistent format ' + i)
  formats[fmt] = (formats[fmt] ?? 0) + 1
  for (const d of pair) {
    if (!isDeepStrictEqual(map.registration(d), base.registration(d)) || validate(d).length || candidate.validate(d).length)
      throw Error('Changed registration ' + i)
    exposed.add(d.identity)
    for (const id of Object.keys(d.cards)) exposed.add(id)
  }
  const picks = trace.choices[i]
  if (!Array.isArray(picks)) throw Error('Missing actions ' + i)
  const { checked } = currentTape(Engine, pair, cfg.seed + '/' + i, map, i, picks)
  if (!isDeepStrictEqual(checked, trace.checked[i])) mismatches.push(checked)
  modern.steps += checked.steps
  modern.passes += checked.passes
  modern.rows += picks.length
}
if (exposed.size !== 613) throw Error('Incomplete registration coverage')
console.log(JSON.stringify({ deals: hash(deals), tape: hash(tape), games, mismatches, modern, formats, exposed: exposed.size }))
