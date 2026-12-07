import { run } from 'node:test'
import { relative } from 'node:path'
import { readdir, readFile } from 'node:fs/promises'

// Record assertions that actually ran. A comment, skipped case, renamed
// test, or unknown source row must never silently earn coverage.
export async function rulingChecks(rows) {
  const valid = new Set(rows.map((row) => String(row.source_row)))
  const files = (await readdir('tests', { recursive: true })).map((f) => 'tests/' + f.replaceAll('\\', '/'))
  const cases = {}
  const exceptions = {}
  // Database integration tests run in npm test. Building the card catalog
  // needs only the in-process rules suites.
  const suite = files.filter((f) => f.endsWith('.test.ts') && !f.startsWith('tests/server/')).sort()
  for await (const { type, data } of run({ files: suite, concurrency: 4, execArgv: [...process.execArgv, '--import', './tests/auditGameplay.ts'] })) {
    if (type === 'test:fail') {
      console.error(data.name, data.details.error)
      throw new Error('Rules check failed')
    }
    if (type !== 'test:pass' || !data.name.startsWith('NRDB ')) continue
    const match = /^NRDB ([\d, ]+) · (.+)$/.exec(data.name)
    if (!match || data.skip || data.todo) throw new Error('Invalid ruling test · ' + data.name)
    const [, ids, label] = match
    for (const id of ids.match(/\d+/g)) {
      if (!valid.has(id)) throw new Error('Invalid ruling reference ' + id)
      const reference = { file: relative(process.cwd(), data.file), line: data.line, label }
      ;(cases[id] ??= []).push(reference)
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
  return { cases, exceptions, missing }
}
