// Build once so the inventory and the positions are always evaluated by
// the same binary, including in a checkout with ongoing card edits.
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { createInterface } from 'node:readline'
const cwd = new URL('..', import.meta.url)

function run(program, args, input, env = process.env) {
  const result = spawnSync(program, args, {
    cwd, encoding: 'utf8', input, env, maxBuffer: 256 * 1024 * 1024,
  })
  if (result.error) throw result.error
  // Scripted scenarios capture stdout as one trace. Keep opt-in branch
  // counts on stderr, like the streaming catalog walk.
  if (env.TRACE7_TRANSITIONS && result.status === 0 && result.stderr) process.stderr.write(result.stderr)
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

const test = ['--ignored', '--exact', 'native::matches::timeline::reference::independent_traces', '--nocapture']
let binary
export function native(args, requests = []) {
  binary ??= process.env.TRACE7_VIEW_DRIVER || build()
  const output = run(binary, test, requests.join('\n'), { ...process.env, TRACE7_REFERENCE_CASES: args[0] || 'script' })
  const rows = output.match(/^BEGIN TRACE\n([\s\S]*?)\nEND TRACE$/m)
  if (!rows) throw Error('Missing reference output from native test executable')
  return rows[1]
}

// Keep one native session alive while each script selects the next action
// from its current public view. A null answer closes just that scenario.
export async function walk(scenarios, choose, mode = '--walk') {
  binary ??= process.env.TRACE7_VIEW_DRIVER || build()
  const child = spawn(binary, test, { cwd, stdio: ['pipe', 'pipe', 'inherit'],
    env: { ...process.env, TRACE7_REFERENCE_CASES: mode } })
  const closed = once(child, 'close')
  const lines = createInterface({ input: child.stdout, crlfDelay: Infinity })
  const send = v => child.stdin.write(JSON.stringify(v) + '\n')
  let index = -1, step, ended = false
  function next() {
    if (++index === scenarios.length) child.stdin.end()
    else {
      step = 0
      send(scenarios[index].input)
    }
  }
  try {
    for await (const row of lines) {
      if (row === `test ${test[2]} has been running for over 60 seconds`) continue
      if (row === 'BEGIN TRACE') next()
      else if (row === 'END TRACE') ended = true
      else if (index >= 0 && !ended) {
        const reply = choose(scenarios[index], JSON.parse(row), step++)
        send(reply)
        if (reply === null) next()
      }
    }
    const [code] = await closed
    if (code || !ended || index !== scenarios.length)
      throw Error('Incomplete decisions at ' + (scenarios[index]?.input.seed ?? index) + ' step ' + step)
  } finally {
    child.stdin.end()
    await closed
  }
}
