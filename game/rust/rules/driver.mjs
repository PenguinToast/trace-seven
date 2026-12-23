// Build once so the inventory and the positions are always evaluated by
// the same binary, including in a checkout with ongoing card edits.
import { spawnSync } from 'node:child_process'
const cwd = new URL('..', import.meta.url)

function run(program, args, input, env = process.env) {
  const result = spawnSync(program, args, {
    cwd, encoding: 'utf8', input, env, maxBuffer: 256 * 1024 * 1024,
  })
  if (result.error) throw result.error
  if (result.status !== 0) throw Error(result.stderr || program + ' exited ' + result.status)
  return result.stdout.trim()
}

function build() {
  const output = run('cargo', [
    'test', '--no-run', '--locked', '--offline', '-j2', '--quiet', '--message-format=json-render-diagnostics',
    '-p', 'trace7-server', '--bin', 'trace7-server',
  ])
  const executable = output.split('\n').map(line => JSON.parse(line))
    .find(row => row.target?.name === 'trace7-server' && row.profile?.test && row.executable)?.executable
  if (!executable) throw Error('Cargo did not report the native server test executable')
  return executable
}

let binary
export function native(args, requests = []) {
  binary ??= process.env.TRACE7_VIEW_DRIVER || build()
  const output = run(binary, [
    '--ignored', '--exact', 'native::matches::timeline::reference::independent_traces', '--nocapture',
  ], requests.join('\n'), { ...process.env, TRACE7_REFERENCE_CASES: args[0] || 'script' })
  const rows = output.match(/^BEGIN TRACE\n([\s\S]*?)\nEND TRACE$/m)
  if (!rows) throw Error('Missing reference output from native test executable')
  return rows[1]
}
