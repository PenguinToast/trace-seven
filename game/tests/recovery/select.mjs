import assert from 'node:assert/strict'
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { brotliCompressSync, constants } from 'node:zlib'
import { coverage, observe } from './continuation.mjs'
import contracts from '../../server/progressContracts.json' with { type: 'json' }

// Prefer a real nested decision over an isolated settlement. When several
// rulings reach the same choice, prefer the smallest complete example.
const dir = process.argv[2]
const needed = new Set([...Object.keys(contracts.cards),
  ...Object.keys(contracts.mechanics).filter(m => m !== 'phase-analysis').map(m => '@' + m),
  ...Object.keys(contracts.selections)])
const rows = []
const samples = []
const manifest = []
for (const f of readdirSync(dir).filter(f => f.endsWith('.jsonl')).sort()) {
  for (const line of readFileSync(join(dir, f), 'utf8').trim().split('\n').filter(Boolean))
    rows.push({ item: JSON.parse(line), source: f.slice(0, -6), size: line.length })
}
rows.sort((a, b) => +!!a.item.settlement - +!!b.item.settlement || a.size - b.size)
const errors = {}
for (const { item, source } of rows) {
  let ids
  try {
    ids = coverage(item)
    const keys = ids.map(id => id.replace(/^settle:/, ''))
    if (!item.line && keys.every(id => !needed.has(id))) continue
    const expected = observe(item)
    if (item.line) {
      assert.deepEqual(expected.answers, item.after, 'Cold saves diverged from uninterrupted ' + item.line)
      delete item.after
    }
    samples.push(item)
    manifest.push({ ids, source, expected })
    if (!item.line) keys.forEach(k => needed.delete(k))
  } catch (e) {
    if (item.line) throw e
    errors[ids?.join(' ') ?? source] = e.message
  }
}
console.log(samples.length, 'positions,', samples.filter(s => !!s.settlement).length, 'settlements, missing', needed.size)
console.log([...needed].join(' '))
writeFileSync(join(dir, 'errors.json'), JSON.stringify(errors, null, 2))
if (needed.size) process.exitCode = 1
else {
  const data = brotliCompressSync(JSON.stringify(samples), { params: { [constants.BROTLI_PARAM_QUALITY]: 6 } })
  writeFileSync(join(dir, 'positions.br'), data)
  writeFileSync(join(dir, 'cases.json'), '[\n' + manifest.map(x => '  ' + JSON.stringify(x)).join(',\n') + '\n]\n')
}
