// Build once so the inventory and the positions are always evaluated by
// the same binary, including in a checkout with ongoing card edits.
import { spawnSync } from 'node:child_process'
const cwd = new URL('..', import.meta.url)

function run(program, args, input) {
  const result = spawnSync(program, args, {
    cwd, encoding: 'utf8', input, maxBuffer: 128 * 1024 * 1024,
  })
  if (result.error) throw result.error
  if (result.status !== 0) throw Error(result.stderr || program + ' exited ' + result.status)
  return result.stdout.trim()
}

function build() {
  const output = run('cargo', [
    'build', '--locked', '--offline', '-j2', '--quiet', '--message-format=json-render-diagnostics',
    '-p', 'trace7-rules', '--example', 'check_views',
  ])
  const executable = output.split('\n').map(line => JSON.parse(line))
    .find(row => row.target?.name === 'check_views' && row.executable)?.executable
  if (!executable) throw Error('Cargo did not report the check_views executable')
  return executable
}

let binary
export function native(args, requests = []) {
  binary ??= process.env.TRACE7_VIEW_DRIVER || build()
  return run(binary, args, requests.join('\n'))
}
