import { parseArgs } from 'node:util'
import { once } from 'node:events'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { folder, inventory, maps, mapFiles as paths, mappedSuites } from './inventory.mjs'
import { review } from './review.mjs'
import { cargoResults } from './native.mjs'
import { bySuite } from './summary.mjs'

const { values, positionals } = parseArgs({ allowPositionals: true, options: {
  json: { type: 'boolean' }, list: { type: 'boolean' }, check: { type: 'boolean' },
  observed: { type: 'boolean' }, prepare: { type: 'boolean' },
  pin: { type: 'string' }, 'verify-maps': { type: 'boolean' },
  'cargo-log': { type: 'string' }, 'by-suite': { type: 'boolean' },
} })
const select = (file, ts) => !positionals.length || positionals.some(p =>
  p.endsWith('.ts') ? p === file : p.includes(':') ? ts ? ts === p : p.startsWith(file + ':')
    : file.startsWith(p.replace(/\/$/, '') + '/'))
if (values.pin && !paths.includes(values.pin)) throw Error('--pin needs a filename from rust/coverage/maps/')
const observed = values.observed || values.check || new Set([...mappedSuites()].filter(file =>
  values['verify-maps'] || existsSync(folder + 'runs/' + file + '.json')))
const { scenarios, problems } = inventory({ ...values, select, observed })
// A selector can match several generated titles, but only at one
// registration. Keep the original row objects for duplicate detection.
const registrations = Map.groupBy(scenarios, row => row.ts)
const passed = new Map()
const result = values['cargo-log'] && cargoResults(readFileSync(values['cargo-log'], 'utf8'))
if (!scenarios.length) problems.push('no TypeScript scenarios selected')
for (const file of paths) {
  const path = maps + file
  let entries
  try {
    entries = JSON.parse(readFileSync(path))
    if (!Array.isArray(entries)) throw Error('expected an array of mappings')
  } catch (e) {
    problems.push(file + ': ' + e.message)
    continue
  }
  let edited = false, invalid = false
  for (const [index, entry] of entries.entries()) {
    const origin = file + '#' + (index + 1)
    try {
      if (!select(entry.ts.split(':')[0], entry.ts)) continue
      if (result) for (const test of entry.rust ?? []) {
        const match = result(test, entry.lane)
        if (!match) throw Error(origin + ' no unambiguous result for ' + test)
        if (match.result !== 'ok') throw Error(origin + ' ' + match.result + ' ' + match.name)
        passed.set(test, match.name)
      }
      const digest = review(registrations.get(entry.ts) ?? [], entry, origin)
      if (!entry.digest) {
        if (values.pin === file) {
          entry.digest = digest
          edited = true
        } else if (values.check || values['verify-maps']) problems.push(origin + ' missing source digest')
      }
    } catch (e) {
      problems.push(e.message)
      invalid = true
    }
  }
  if (edited && !invalid) writeFileSync(path, JSON.stringify(entries, null, 2) + '\n')
}

const counts = { scenarios: scenarios.length, assertions: 0, native: 0, migration: 0, frontend: 0,
  obsolete: 0, incorrect: 0, unresolved: 0, open: 0 }
for (const row of scenarios) {
  counts.assertions += row.assertions.length
  let open = false
  for (const target of row.assertions.length ? row.assertions : [row]) {
    target.status = !row.title || (row.unresolved && !target.mapping) ? 'unresolved'
      : target.change ? 'migration' : target.rust ? 'native' : target.reason?.kind ?? 'open'
    counts[target.status]++
    if (result && target.rust) target.passed = target.rust.map(t => passed.get(t))
    if (!target.mapping) open = true
  }
  if (open) row.open = true
}
const suites = values['by-suite'] ? bySuite(scenarios) : undefined
if (values.json) {
  // Stream to support exhaustive generated matrices with bounded memory.
  const report = JSON.stringify({ counts, problems, suites })
  process.stdout.write(report.slice(0, -1) + ',"scenarios":[\n')
  for (const [index, row] of scenarios.entries()) {
    if (!process.stdout.write((index ? ',\n' : '') + JSON.stringify(row))) await once(process.stdout, 'drain')
  }
  process.stdout.write('\n]}\n')
} else {
  let shown = 0
  for (const row of scenarios) {
    if (!values.list && (suites || !row.open || shown++ >= 5)) continue
    console.log(row.ts, row.title ?? row.expression, JSON.stringify(row.params), row.unresolved ?? '')
    for (const a of row.assertions) if (values.list || !a.mapping)
      console.log('  ', a.at, a.kind, a.status, a.rust?.join(', ') ?? a.reason?.detail ?? '', a.change ?? '')
    if (!row.assertions.length) console.log('  ', row.status, row.rust ?? row.reason?.detail ?? '')
  }
  for (const problem of problems) console.error(problem)
  if (suites) console.table(suites)
  console.log(counts)
}
if (problems.length || (values.check && (counts.open || counts.unresolved))) process.exitCode = 1
