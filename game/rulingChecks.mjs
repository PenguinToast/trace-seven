import { run } from 'node:test'
import assert from 'node:assert/strict'
import { relative, resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises'

// Media and server tests need the built game. Share the earlier browser
// build's entry points with the packaging check.
export const rulesSuite = files => files.filter(f =>
  f.startsWith('tests/') && f.endsWith('.test.ts') && !/^tests\/(media|server)\//.test(f)).sort()
export const rulesAudit = './tests/auditGameplay.ts'
// UI tests and the Heist name collision check read actual translations.
// Other workers record their gameplay keys before dictionaries are available.
export const beforeTranslations = file => !file.startsWith('tests/ui/') && file !== 'tests/heist/systemNames.test.ts'
const inventory = async () => (await readdir('tests', { recursive: true })).map(f => 'tests/' + f.replaceAll('\\', '/'))

async function assertions(files, audit) {
  assert.ok(files.length, 'No ruling suite files')
  const passed = []
  // An import failure exits the worker before it registers any tests. Node
  // sends the cause on stderr and reports only the exit code in test:fail.
  const stderr = new Map()
  for await (const { type, data } of run({ files, concurrency: 4, execArgv: [...process.execArgv, '--import', audit] })) {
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
    passed.push({ ids, file: relative(process.cwd(), data.file), line: data.line, label })
  }
  return passed
}

// Only the isolated BuildKit stage creates this file. Each test runs in
// its own process. A missing or duplicate worker result fails the build.
async function recordGameplay() {
  const files = rulesSuite(await inventory()).filter(beforeTranslations)
  await mkdir('.gameplay')
  const passed = await assertions(files, rulesAudit + '?record')
  const keys = new Set()
  for (const file of files) {
    const messages = JSON.parse(await readFile('.gameplay/' + encodeURIComponent(file), 'utf8'))
    for (const key of messages) keys.add(key)
  }
  assert.ok(keys.size, 'No translated gameplay messages observed')
  await writeFile('.gameplay/verified.json', JSON.stringify({ files, passed, keys: [...keys].sort() }), { flag: 'wx' })
  console.log('Recorded', files.length, 'test files and', keys.size, 'gameplay keys')
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) await recordGameplay()

// Record assertions that actually ran. A comment, skipped case, renamed
// test, or unknown source row must never silently earn coverage.
export async function rulingChecks(rows) {
  const valid = new Set(rows.map((row) => String(row.source_row)))
  const files = await inventory()
  const suite = rulesSuite(files)
  const cases = {}
  const exceptions = {}
  let passed
  if (process.env.TRACE7_STAGED_MEDIA) {
    const recorded = JSON.parse(await readFile('.gameplay/verified.json', 'utf8'))
    assert.deepEqual(recorded.files, suite.filter(beforeTranslations))
    const translate = (await import('./tests/audit/gameplayKeys.ts')).gameplayTranslations()
    for (const key of recorded.keys) translate(key)
    const localized = suite.filter(file => !beforeTranslations(file))
    passed = recorded.passed.concat(await assertions(localized, rulesAudit))
    console.log('Checked', recorded.keys.length, 'gameplay keys and ran', localized.length, 'test files with language packs')
  } else {
    passed = await assertions(suite, rulesAudit)
  }
  for (const { ids, ...reference } of passed) for (const id of ids.match(/\d+/g)) {
    if (!valid.has(id)) throw new Error('Invalid ruling reference ' + id)
    ;(cases[id] ??= []).push(reference)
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
