import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, brotliDecompressSync, constants } from 'node:zlib'
import { applyUninterrupted, complete, coverage, inputId, inventory, observe, openBoundary, position } from './continuation.mjs'
import contracts from '../../engine/restore/progressContracts.json' with { type: 'json' }

// Start at the captured Match.apply boundary and play without any further
// saves. Freeze the actual input identities and uninterrupted outcomes.
// The test will then force a cold handoff after every single decision.
function forks(item) {
  const { game } = openBoundary(item)
  const paths = [], answers = []
  for (const first of new Set([0, game.menu().length - 1])) {
    const { game: g } = openBoundary(item)
    const inputs = [], outcomes = []
    for (let n = 0; n < 60; n++) {
      const pass = g.project(g.actingSeat).actions.findIndex(o => o.kind === 'continue')
      const index = n ? Math.max(0, pass) : first
      inputs.push(inputId(g, index))
      applyUninterrupted(g, g.wireKey(index))
      outcomes.push(position(g))
      if (complete(g)) break
    }
    assert.ok(complete(g), 'No return to the action phase')
    paths.push(inputs)
    answers.push(outcomes)
  }
  delete item.boundary
  item.paths = paths
  return answers
}

// Prefer a full uninterrupted history over a prepared match, then a
// standalone rules decision, then an isolated settlement probe.
const tier = item => item.line ? 0 : item.boundary ? 1 : item.settlement ? 3 : 2
const dir = process.argv[2]
const needed = new Set([...Object.keys(contracts.cards),
  ...Object.keys(contracts.mechanics).filter(m => m !== 'phase-analysis').map(m => '@' + m),
  ...Object.keys(contracts.selections)])
const rows = []
// Append a new card batch without resampling a historical position or
// replacing any of its independent, reviewed expected answers.
const append = process.argv.includes('--append')
const samples = append ? JSON.parse(brotliDecompressSync(readFileSync(new URL('positions.br', import.meta.url)))) : []
const manifest = append ? JSON.parse(readFileSync(new URL('cases.json', import.meta.url))) : []
if (append) {
  const previous = inventory(manifest)
  for (const key of Object.keys(previous.decisions)) needed.delete(key)
  for (const key of Object.keys(previous.mechanics)) needed.delete('@' + key)
  for (const key of Object.keys(previous.abilities)) needed.delete(key)
}
for (const f of readdirSync(dir).filter(f => f.endsWith('.jsonl')).sort()) {
  for (const line of readFileSync(join(dir, f), 'utf8').trim().split('\n').filter(Boolean))
    rows.push({ item: JSON.parse(line), source: f.slice(0, -6), size: line.length })
}
rows.sort((a, b) => tier(a.item) - tier(b.item) || a.size - b.size)
const errors = {}
for (const { item, source } of rows) {
  let ids
  try {
    if (item.boundary?.every(k => !needed.has(k))) continue
    ids = coverage(item)
    const keys = ids.map(id => id.replace(/^settle:/, ''))
    if (!item.line && keys.every(id => !needed.has(id))) continue
    const reference = item.boundary && forks(item)
    const expected = observe(item, ids)
    if (reference) assert.deepEqual(expected.answers, reference, 'A cold successor changed the outcome: '+source+' '+ids.join(', '))
    if (item.line) {
      assert.deepEqual(expected.answers, item.after, 'Cold saves diverged from uninterrupted ' + item.line)
      delete item.after
    }
    samples.push(item)
    manifest.push({ ids, source, expected })
    for (const key of expected.covered ?? keys) needed.delete(key)
  } catch (e) {
    if (item.line || item.paths) throw e
    errors[ids?.join(' ') ?? source] = e.message
  }
}
console.log(samples.length, 'positions,', samples.filter(s => !!s.settlement).length, 'settlements, missing', needed.size)
console.log([...needed].join(' '))
writeFileSync(join(dir, 'errors.json'), JSON.stringify(errors, null, 2))
if (needed.size) process.exitCode = 1
else {
  const report = inventory(manifest)
  for (const [name, group] of Object.entries(report)) {
    const counts = {}
    for (const level of Object.values(group)) counts[level] = 1 + (counts[level] ?? 0)
    console.log(name, counts)
  }
  writeFileSync(join(dir, 'coverage.json'), JSON.stringify(report, null, 2) + '\n')
  const data = brotliCompressSync(JSON.stringify(samples), { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } })
  writeFileSync(join(dir, 'positions.br'), data)
  writeFileSync(join(dir, 'cases.json'), '[\n' + manifest.map(x => '  ' + JSON.stringify(x)).join(',\n') + '\n]\n')
}
