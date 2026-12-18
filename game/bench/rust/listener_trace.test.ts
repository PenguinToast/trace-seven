import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { instrument } from './listener_trace.ts'
import { listenerCounts } from './reaction_check.ts'
import { plans, probe } from './rez_window_probe.ts'

// Isolate the module loader. Other probes in the same test process may have
// already loaded the ordinary engine, which must keep producing version 1.
function run(file: string, flags: string[], preload = true, input?: string) {
  const args = process.versions.bun ? [] : ['--experimental-strip-types']
  if (preload) args.push(process.versions.bun ? '--preload' : '--import', './bench/rust/listener_preload.ts')
  return spawnSync(process.execPath, [...args, 'bench/rust/' + file, '--listeners', ...flags], {
    cwd: fileURLToPath(new URL('../../', import.meta.url)), input, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024, windowsHide: true,
  })
}

function read(file: string, index: number): ReturnType<typeof probe> {
  const result = run(file, ['--case', String(index)])
  assert.equal(result.status, 0, result.stderr)
  return result.stdout.trimEnd().split('\n').map(line => JSON.parse(line))
}

test('A missing hook or changed matching or firing anchor cannot attest an empty tape', () => {
  const result = run('oracle.ts', ['--limit', '1'], false)
  assert.notEqual(result.status, 0)
  assert.match(result.stderr, /--listeners requires/)
  assert.equal(result.stdout, '')
  const source = readFileSync(new URL('../../engine/reactions.ts', import.meta.url), 'utf8')
  assert.throws(() => instrument(source + source), /one reaction anchor/)
  assert.throws(() => instrument(source.replaceAll('matchedEffect(entry)', 'other(entry)')), /one reaction anchor/)
})

test('An automatic singleton and both sides of a grouped rez are private, with invalidated Echo matches', () => {
  const rows = read('rez_window_probe.ts', 2)
  const plain = probe(plans[2])
  const stripped = rows.map(({ listeners, ...r }) => r.type === 'game' ? { ...r, version: 1 } : r)
  assert.deepEqual(stripped, JSON.parse(JSON.stringify(plain)))
  const lab = 'runStart:lightning_laboratory', barry = 'rez:barry_baz_wong_tri_maf_veteran'
  const echo = 'rez:echo', grid = 'rez:brasilia_government_grid'
  assert.deepEqual(rows.flatMap(r => r.type === 'game' ? [] : r.listeners!), [
    'match', lab, 'fire:' + lab,
    'match', echo, grid, echo, grid, barry, barry,
    'fire:' + barry, 'fire:' + barry, 'fire:' + grid, 'fire:' + grid,
  ])
  assert.deepEqual(listenerCounts(rows), {
    games: 1, windows: 2, rows: rows.length - 1, checked: rows.length - 1,
    matched: { [lab]: 1, [echo]: 2, [grid]: 2, [barry]: 2 }, fired: { [lab]: 1, [grid]: 2, [barry]: 2 },
  })
  delete rows.at(-1)!.listeners
  assert.throws(() => listenerCounts(rows), /Missing listener/)
  assert.throws(() => listenerCounts(plain), /version 2/)
})

test('Passing the only ice matches Sipa even without a swap, before Pichacao and the Corp effect', () => {
  const rows = read('pass_probe.ts', 9)
  const sipa = 'passIce:sipa', click = 'passIce:pichacao', swap = 'passIce:tatu_bola'
  assert.deepEqual(rows.flatMap(r => r.type !== 'game' && r.listeners?.length ? [r.listeners] : []), [
    ['match', swap, sipa, click], ['fire:' + sipa, 'fire:' + click], ['fire:' + swap],
  ])
})

test('Tucana fires after recovery, while the intervening intrinsic Basalt Spire stays off the tape', () => {
  const rows = read('steal_order_probe.ts', 92)
  assert.deepEqual(rows.flatMap(r => r.type !== 'game' && r.listeners?.length ? [r.listeners] : []), [
    ['match', 'steal:perfect_recall', 'steal:tucana'], ['fire:steal:tucana'], ['fire:steal:perfect_recall'],
  ])
})

test('Ending the tape immediately after the first run keeps the automatic runStart on the end row', () => {
  const [game, ...steps] = probe(plans[2])
  assert.ok(game.type === 'game')
  const picks: string[] = []
  for (const r of steps) {
    assert.ok(r.type === 'step')
    picks.push('--pick', r.step + '=' + r.choice)
    if (r.actions[r.choice].kind === 'run') break
  }
  const flags = ['--mode', 'random', '--decks', '-', '--start', String(game.index),
    '--seed', game.seed.slice(0, game.seed.lastIndexOf('/')), '--limit', String(picks.length / 2), ...picks]
  const result = run('oracle.ts', flags, true, JSON.stringify([game.corp, game.runner]))
  assert.equal(result.status, 0, result.stderr)
  const end = JSON.parse(result.stdout.trimEnd().split('\n').at(-1)!)
  assert.equal(end.type, 'end')
  assert.deepEqual(end.listeners, ['match', 'runStart:lightning_laboratory', 'fire:runStart:lightning_laboratory'])
})
