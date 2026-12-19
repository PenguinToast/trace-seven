import { run } from 'node:test'
import { relative, resolve } from 'node:path'
import { readdir, readFile } from 'node:fs/promises'

// Database tests run in the integration image. Share the actual build
// entry points with the packaging check.
export const rulesSuite = files => files.filter(f =>
  f.startsWith('tests/') && f.endsWith('.test.ts') && !f.startsWith('tests/server/')).sort()
export const rulesAudit = './tests/auditGameplay.ts'

// Record assertions that actually ran. A comment, skipped case, renamed
// test, or unknown source row must never silently earn coverage.
export async function rulingChecks(rows, historical = []) {
  const historicalRows = new Set(historical.map(row => String(row.source_row)))
  const historicalCases = {}
  const valid = new Set(rows.map((row) => String(row.source_row)))
  const files = (await readdir('tests', { recursive: true })).map((f) => 'tests/' + f.replaceAll('\\', '/'))
  const cases = {}
  const exceptions = {}
  // An import failure exits the worker before it registers any tests. Node
  // sends the cause on stderr and reports only the exit code in test:fail.
  const stderr = new Map()
  for await (const { type, data } of run({ files: rulesSuite(files), concurrency: 4, execArgv: [...process.execArgv, '--import', rulesAudit] })) {
    if (type === 'test:stderr') {
      const file = resolve(data.file)
      stderr.set(file, ((stderr.get(file) ?? '') + data.message).slice(-32_768))
    }
    if (type === 'test:fail') {
      const output = stderr.get(resolve(data.file ?? data.name))
      if (output) process.stderr.write(output)
      console.error(data.name, data.details.error)
      throw new Error('Rules check failed')
    }
    if (type !== 'test:pass' || !data.name.startsWith('NRDB ')) continue
    const match = /^NRDB ([\d, ]+) · (.+)$/.exec(data.name)
    if (!match || data.skip || data.todo) throw new Error('Invalid ruling test · ' + data.name)
    const [, ids, label] = match
    for (const id of ids.match(/\d+/g)) {
      if (!valid.has(id) && !historicalRows.has(id)) throw new Error('Invalid ruling reference ' + id)
      const reference = { file: relative(process.cwd(), data.file), line: data.line, label }
      const destination = valid.has(id) ? cases : historicalCases
      ;(destination[id] ??= []).push(reference)
    }
  }
  for (const file of files.filter((name) => /^tests\/rulings\/remaining-.*\.json$/.test(name))) {
    const entries = JSON.parse(await readFile(file, 'utf8'))
    for (const [id, reason] of Object.entries(entries)) {
      if (!valid.has(id) || cases[id] || exceptions[id] || typeof reason !== 'string' || !reason.trim())
        throw new Error('Invalid ruling exception ' + id)
      exceptions[id] = reason
    }
  }
  const missing = [...valid].filter((id) => !cases[id] && !exceptions[id])
  if (missing.length) throw new Error('Rulings without assertions or reasons · ' + missing.join(', '))
  return { cases, historicalCases, exceptions, missing }
}
