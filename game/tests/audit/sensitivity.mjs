import { execFile } from 'node:child_process'
import { promisify } from 'node:util'

const run = promisify(execFile)

// After a clean run, replace exactly one handler with a no-op in each
// isolated test process. Require an assertion failure. A broken harness,
// timeout, or incidental TypeError cannot verify an outcome.
export async function verifyAssertions(files) {
  const pending = [...files]
  const misses = []
  async function worker() {
    while (pending.length) {
      const [key, suites] = pending.pop()
      try {
        await run(process.execPath, [
          '--experimental-strip-types', '--import', './tests/audit/hooks.mjs',
          '--test', '--test-reporter=tap', ...suites,
        ], {
          env: { ...process.env, NR_AUDIT_OMIT: key, NR_OUTCOMES: '', NR_HOOK_DIR: '' },
          timeout: 30000,
        })
        misses.push(key + ' still passed')
      } catch (e) {
        if (e.code !== 1 || !e.stdout?.includes("code: 'ERR_ASSERTION'"))
          misses.push(key + ' failed without an assertion')
      }
    }
  }
  await Promise.all(Array.from({ length: 4 }, worker))
  if (misses.length) throw Error(misses.sort().join('\n'))
  console.error('Each of ' + files.size + ' omitted effects failed an assertion')
}
