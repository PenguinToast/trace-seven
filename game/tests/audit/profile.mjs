import { relative, resolve } from 'node:path'
import { dot } from 'node:test/reporters'

// Keep Node's progress and failure details. Its file completion events include
// worker startup and teardown, which are missing from individual test timings.
export default async function* profile(events) {
  const files = [], cases = []
  let summary
  async function* collect() {
    for await (const event of events) {
      const { type, data } = event
      if (type === 'test:summary' && !data.file) summary = data
      if (type === 'test:complete' && data.nesting === 0 && data.file) {
        const path = relative(process.cwd(), data.file)
        const ms = data.details.duration_ms
        if (resolve(data.name) === resolve(data.file)) files.push({ ms, label: path })
        else cases.push({ ms, label: `${path}:${data.line}  ${data.name}` })
      }
      yield event
    }
  }
  yield* dot(collect())
  const seconds = ms => (ms / 1000).toFixed(2) + 's'
  const total = rows => seconds(rows.reduce((sum, row) => sum + row.ms, 0))
  const { counts, duration_ms } = summary
  yield `\n${counts.passed}/${counts.tests} passed in ${seconds(duration_ms)}\n`
  yield `Summed over ${files.length} files, workers took ${total(files)}, including ${total(cases)} in top-level cases.\n`
  function* slowest(title, rows) {
    if (!rows.length) return
    yield '\n' + title + '\n'
    for (const { ms, label } of rows.sort((a, b) => b.ms - a.ms).slice(0, 10))
      yield `${seconds(ms).padStart(8)}  ${label}\n`
  }
  const server = row => /^tests[/\\]server[/\\]/.test(row.label)
  yield* slowest('Slowest files', files)
  yield* slowest('Slowest server cases', cases.filter(server))
  yield* slowest('Slowest other cases', cases.filter(row => !server(row)))
}
