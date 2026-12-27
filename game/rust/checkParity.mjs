// Build the native server and setup drivers in a single Cargo graph.
// Each gameplay check uses the server's own test harness.
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { build as bundle } from 'esbuild-wasm'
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
const reboot = spawnSync('cargo', ['test', '--locked', '--offline', '-p', 'trace7-cards', '--lib', 'reboot::tests::'],
  { cwd, stdio: 'inherit' })
if (reboot.error) throw reboot.error
if (reboot.status !== 0) process.exitCode = 1

const checks = [
  ['coverage.mjs', '--summary', '--require-all'],
  ['rules/causes.mjs'],
  ['rules/timing.mjs'],
  ['rules/check.mjs', '--all-fields', '--extended'],
  ['rules/sweep.mjs'],
  ['heist/check.mjs'],
  ['heist/openings.mjs', '--require-all'],
]
// An innocuous-looking setup helper once pulled in the entire retired
// registry. Follow runtime imports, leaving client messages and types usable.
const { metafile } = await bundle({
  absWorkingDir: cwd, platform: 'node',
  entryPoints: [...checks.map(([file]) => file), 'checkPuzzles.mjs', 'checkHeist.mjs'],
  packages: 'external', bundle: true, format: 'esm', metafile: true, write: false, outdir: 'unused',
})
for (const path of Object.keys(metafile.inputs)) {
  // Recorded choice labels are also used by the browser playback codec.
  if (path === '../engine/cards/modeLabels.ts') continue
  if (/^\.\.\/(engine\.ts|registry\.ts|engine\/(match\.ts|api\.ts|cards\/)|heist\/reference\.ts)/.test(path))
    throw Error('Native checks import the reference interpreter through ' + path)
}
for (const args of checks) {
  console.log('Checking', ...args)
  const result = spawnSync(process.execPath, ['--experimental-strip-types', ...args],
    { cwd, env, stdio: 'inherit' })
  if (result.error) throw result.error
  if (result.status !== 0) process.exitCode = 1
}
