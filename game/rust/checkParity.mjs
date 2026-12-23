// Build the native server and the comparison drivers in a single Cargo
// graph. This unifies dependency features and avoids compiling the rules
// and catalog again for each differential check.
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import './checkEngineDeps.mjs'

const cwd = fileURLToPath(new URL('.', import.meta.url))
const build = spawnSync('cargo', [
  'build', '--locked', '--offline', '--message-format=json-render-diagnostics',
  '-p', 'trace7-server', '--features', 'trace7-server/native-push', '--bin', 'trace7-server',
  '-p', 'trace7-heist', '--example', 'route_check',
  '-p', 'trace7-live', '--features', 'trace7-live/manual', '--example', 'coverage',
], { cwd, encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'], maxBuffer: 32 * 1024 * 1024 })
if (build.error) throw build.error
if (build.status !== 0) process.exit(build.status ?? 1)
const binaries = new Map()
for (const line of build.stdout.trim().split('\n')) {
  const artifact = JSON.parse(line)
  if (artifact.executable) binaries.set(artifact.target.name, artifact.executable)
}
function executable(name) {
  if (!binaries.has(name)) throw Error('Cargo did not report ' + name)
  return binaries.get(name)
}
const env = {
  ...process.env,
  TRACE7_HEIST_DRIVER: executable('route_check'),
  TRACE7_COVERAGE_DRIVER: executable('coverage'),
  TRACE7_SERVER: executable('trace7-server'),
}
const checks = [
  ['coverage/collect.mjs', '--mapped'],
  ['coverage/report.mjs', '--verify-maps'],
  ['coverage/report.mjs', '--observed', '--check', '--required'],
  ['coverage.mjs', '--summary', '--require-all'],
  ['rules/causes.mjs'],
  ['rules/check.mjs', '--all-fields', '--extended'],
  ['rules/sweep.mjs'],
  ['heist/check.mjs'],
  ['heist/openings.mjs', '--require-all'],
  ['cards/reboot.mjs'],
]
for (const args of checks) {
  console.log('Checking', ...args)
  const result = spawnSync(process.execPath, ['--experimental-strip-types', ...args],
    { cwd, env, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) process.exitCode = 1
}
