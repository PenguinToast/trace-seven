// Keep JSON in transport, build tools and fixtures. Running this before the
// parity build checks the actual resolved graph without compiling anything.
import { spawnSync } from 'node:child_process'

function check(root, ...options) {
  const result = spawnSync('cargo', [
    'tree', '--locked', '--offline', '--color', 'never', '--edges', 'normal',
    '--prefix', 'depth', '--format', '|{p}|{f}', '--no-dedupe', '-p', root, ...options,
  ], { cwd: new URL('.', import.meta.url), encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 16 * 1024 * 1024 })
  if (result.error) throw result.error
  if (result.status !== 0) throw Error('cargo tree failed for ' + root)

  // Server siblings are allowed to use serde_json. A shared dependency
  // could first appear under one of them, so expand each path in full.
  const chain = []
  let found = false
  for (const line of result.stdout.split(/\r?\n/)) {
    if (!line) continue
    const row = /^(\d+)\|(\S+) .*\|([^|]*)$/.exec(line)
    if (!row || Number(row[1]) > chain.length) throw Error('Unexpected cargo tree output: ' + line)
    const [, depth, name, features] = row
    chain.length = Number(depth)
    chain.push(name)
    if (name === 'trace7-rules' && chain[0] === root) found = true
    if (name === 'serde_json' && chain.includes('trace7-rules'))
      throw Error('Runtime rules depend on JSON through ' + chain.join(' → '))
    // The standalone rules check deliberately enables every feature. No
    // path in either server build may enable recorded shuffle substitution.
    if (root === 'trace7-server' && name.startsWith('trace7-') && features.split(',').includes('replay-audit'))
      throw Error('Server enables offline replay audit through ' + chain.join(' → '))
  }
  if (!found) throw Error('cargo tree did not report trace7-rules under ' + root)
}

check('trace7-rules', '--target', 'all', '--all-features')
check('trace7-server', '--features', 'trace7-server/native-push')
check('trace7-server', '-p', 'trace7-database', '--features', 'trace7-server/native-push,trace7-server/native-metrics')
console.log('Verified JSON-free rules dependencies and excluded replay audit features from server builds.')
