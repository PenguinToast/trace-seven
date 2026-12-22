/** E1243. Resolve, play and independently replay an exact literal schedule. */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { openEngine, replay } from './catalog_oracle.ts'
import { play } from './catalog_batch.ts'
import { registration } from './expanded_catalog.ts'

if (import.meta.main) {
  const [game, mode, source, tape, ...extra] = process.argv.slice(2)
  const engine = await openEngine(game)
  const raw = JSON.parse(readFileSync(source, 'utf8'))
  assert.ok(Array.isArray(raw) && raw.length > 0 && raw.length <= 256)
  const pairs = raw.map(row => registration(row, engine.catalog, engine.lists, engine.ext.map))
  const seeds = pairs.map(p => p.seed)
  const prefix = /^([!-~][ -~]*)\/0$/.exec(seeds[0])?.[1]
  assert.ok(prefix && seeds.every((s, i) => s === prefix + '/' + i), 'Unexpected schedule seeds')
  if (mode === '--resolve' && !tape) console.log(JSON.stringify(pairs))
  else {
    assert.deepEqual(JSON.parse(JSON.stringify(pairs)), raw, 'Unresolved registration')
    if (mode === '--play' && !tape) await play(engine, pairs)
    else if (mode === '--audit' && tape && !extra.length) {
      console.log(JSON.stringify(await replay(engine, pairs.map(p => [p.corp, p.runner]),
        { auditPath: tape, expectedSeeds: seeds })))
    } else throw Error('Expected GAME MODE SOURCE [TAPE]')
  }
}
