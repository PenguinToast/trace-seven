import { execFile } from 'node:child_process'
import { promisify } from 'node:util'

const run = promisify(execFile)

// Pick a witness from the cases that actually entered the handler. Try
// focused outcome suites first, and stop as soon as a case detects the loss.
async function witness(key, files) {
  if (!files) return { status: 'unreached' }
  const order = [...files.keys()].sort().sort((a, b) =>
    Number(/outcomes/i.test(b)) - Number(/outcomes/i.test(a)))
  let status = 'passed'
  for (const file of order) {
    const names = files.get(file)
    try {
      await run(process.execPath, [
        '--experimental-strip-types', '--import', './tests/audit/hooks.mjs',
        '--test-reporter=./tests/audit/assertions.mjs', file,
      ], {
        env: { ...process.env, NR_AUDIT_OMIT: key, NR_OUTCOMES: '', NR_HOOK_DIR: '' },
        timeout: 30000,
      })
    } catch (error) {
      if (error.code !== 1) throw error
      status = 'non-assertion'
      const assertions = new Set(error.stdout.split('\n'))
      for (const test of names) {
        if (assertions.has(JSON.stringify(test)))
          return { status: 'asserted', file, test }
      }
    }
  }
  return { status }
}

export async function auditAll(hooks, cases, output = true) {
  const jobs = Number(process.env.NR_AUDIT_JOBS ?? 4)
  if (!Number.isInteger(jobs) || jobs < 1 || jobs > 16) throw Error('Use NR_AUDIT_JOBS=1 through 16')
  const files = new Map()
  for (const hit of [...cases].sort()) {
    const [key, file, name] = JSON.parse(hit)
    if (!files.has(key)) files.set(key, new Map())
    const suites = files.get(key)
    if (!suites.has(file)) suites.set(file, new Set())
    suites.get(file).add(name)
  }
  const pending = [...hooks].sort()
  const results = new Map()
  async function worker() {
    while (pending.length) {
      const key = pending.pop()
      const found = await witness(key, files.get(key))
      if (found.status !== 'asserted') console.error(key, found.status)
      results.set(key, found)
    }
  }
  await Promise.all(Array.from({ length: jobs }, worker))
  if (output) console.log('id,handler,file,test,status')
  let misses = 0
  for (const key of [...hooks].sort()) {
    const { file, test, status } = results.get(key)
    if (output) console.log([...key.split('/'), file, test && '"' + test.replaceAll('"', '""') + '"', status].join(','))
    if (status !== 'asserted') misses++
  }
  console.error((hooks.size - misses) + '/' + hooks.size + ' omissions caused assertion failures')
  if (misses) process.exitCode = 1
}
