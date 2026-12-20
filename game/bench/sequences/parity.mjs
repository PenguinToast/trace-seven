// Without arguments, summarize the archived pairs. To replay them, supply
// the two game directories (old then updated) and optionally one seed.
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gunzipSync } from 'node:zlib'

function read(name) {
  const bytes = readFileSync(new URL(name + '.jsonl.gz', import.meta.url))
  return gunzipSync(bytes).toString().trim().split('\n').map(line => JSON.parse(line))
}

async function loadGame(folder) {
  const { decide } = await import(resolve(folder, 'ai.ts'))
  const { skirmish } = await import(resolve(folder, 'bench/skirmish.ts'))
  return { decide, skirmish }
}

function expires(face) {
  return face?.strengthSources?.some(s => s.until === 'run') || face?.hosted?.some(expires)
}

function replay(deal, engine, corp, runner) {
  const flags = {}, keys = [], digest = createHash('sha256')
  const result = engine.skirmish(deal.seed, deal, { corp: corp.decide, runner: runner.decide },
    'hard', false, { observe(_match, view, pick) {
      const { side, run } = view
      const present = ['noAccess', 'noSpend', 'noSteal'].filter(k => run?.[k])
      if (run && (view.rig.some(expires) || view.servers.some(s => s.ice.some(expires)) ||
          expires(run.temporaryIce))) present.push('until')
      for (const flag of present) {
        const key = side + ' ' + flag
        flags[key] = (flags[key] ?? 0) + 1
      }
      const { action, score, itinerary, sequence } = pick
      // Compare both seats, including plans that choose the same first action.
      digest.update(JSON.stringify([side, action.key, score, itinerary, itinerary && sequence]))
      keys.push(side + ' ' + action.key)
    } })
  return { keys, result: { ...result, traceDigest: digest.digest('hex'), flags } }
}

const [base, candidate, seed] = process.argv.slice(2)
assert.equal(Boolean(base), Boolean(candidate), 'Supply both game directories or neither')
const fixed = base && await loadGame(base)
const updated = candidate && await loadGame(candidate)
const deals = new Map(read('deals').map(deal => [deal.seed, deal]))
const archived = read('parity')
assert.equal(new Set(archived.map(row => row.seed)).size, 240)
assert.equal(archived.length, 240)
const rows = seed ? archived.filter(row => row.seed === seed) : archived
assert(rows.length, 'Seed is outside the parity panel')
for (const row of rows) {
  const deal = deals.get(row.seed)
  assert(deal, row.seed)
  if (!fixed) continue
  const b = replay(deal, fixed, fixed, updated)
  const f = replay(deal, updated, updated, updated)
  assert.deepEqual(b.result, { ...row.benchmark, flags: {} }, row.seed)
  assert.deepEqual(f.result, row.deployment, row.seed)
  const different = b.keys.findIndex((key, i) => key !== f.keys[i])
  const first = different < 0 && b.keys.length !== f.keys.length ? b.keys.length : different
  assert.equal(first, row.first?.index ?? -1, row.seed)
  if (row.first) {
    assert.deepEqual(replay(deal, updated, fixed, updated).result, row.rulesOnly, row.seed)
    assert.deepEqual(replay(deal, fixed, updated, updated).result, row.corpOnly, row.seed)
  }
}
console.log(fixed ? 'Verified replay' : 'Archived results')
for (const cohort of ['reboot', 'nrdb']) {
  const games = rows.filter(row => row.cohort === cohort)
  if (!games.length) continue
  const count = test => games.filter(test).length
  console.log(cohort, {
    pairs: games.length,
    withNewSignals: count(row => Object.keys(row.deployment.flags).length),
    changedTraces: count(row => row.benchmark.traceDigest !== row.deployment.traceDigest),
    changedActions: count(row => row.first),
    changedWinners: count(row => row.benchmark.winner !== row.deployment.winner),
  })
}
