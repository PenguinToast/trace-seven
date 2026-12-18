import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { instrument, registrationCoverage } from './listener_trace.ts'
import { listenerCounts } from './reaction_check.ts'
import { plans, probe } from './rez_window_probe.ts'

// Isolate the module loader. Other probes in the same test process may have
// already loaded the ordinary engine, which must keep producing version 1.
function run(file: string, flags: string[], preload = true, input?: string) {
  const args = process.versions.bun ? [] : ['--experimental-strip-types']
  if (preload) args.push(process.versions.bun ? '--preload' : '--import', './bench/rust/listener_preload.ts')
  return spawnSync(process.execPath, [...args, 'bench/rust/' + file, '--listeners', ...flags], {
    cwd: fileURLToPath(new URL('../../', import.meta.url)), input, encoding: 'utf8', maxBuffer: 32 * 1024 * 1024, windowsHide: true,
  })
}

function read(file: string, index: number): ReturnType<typeof probe> {
  const result = run(file, ['--case', String(index)])
  assert.equal(result.status, 0, result.stderr)
  return result.stdout.trimEnd().split('\n').map(line => JSON.parse(line))
}

test('Coverage counts each print once per event and separates absent matches from canceled effects', () => {
  const on = { success: ['a', 'b'], breach: ['a'], other: ['a', 'c'] }
  const counts = { 'success:a': { matched: 4, fired: 3 }, 'breach:a': { matched: 1, fired: 0 } }
  assert.deepEqual(registrationCoverage(on, counts), {
    total: 5, audited: 3, matched: 2, fired: 1, unmatched: ['success:b'],
    unfired: ['breach:a', 'success:b'], untracked: { other: 2 },
  })
  assert.throws(() => registrationCoverage(on, { 'other:a': counts['success:a'] }), /Unexpected/)
  assert.throws(() => registrationCoverage(on, { 'success:a': { matched: 1, fired: 2 } }), /Unmatched/)
})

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

test('Turn end keeps the matched Class Act but cancels its draw if Poemu trashes it', () => {
  const tape = (index: number) => read('turn_end_probe.ts', index)
    .flatMap(r => r.type === 'game' ? [] : r.listeners!.filter(k => k.includes('turnEnd:')))
  const act = 'turnEnd:the_class_act', poemu = 'fire:turnEnd:paladin_poemu'
  const kept = tape(9), removed = tape(15)
  assert.ok(kept.indexOf(act) >= 0 && kept.indexOf(act) < kept.indexOf(poemu))
  assert.deepEqual(kept.slice(0, kept.indexOf(poemu) + 1), removed.slice(0, removed.indexOf(poemu) + 1))
  assert.equal(kept.at(-1), 'fire:' + act)
  assert.ok(!removed.includes('fire:' + act))
  // One turn for a facedown HQ discard, then the other player's turn
  // for the unconditional end-of-turn derez on ice.
  const restore = 'turnEnd:jinteki_restoring_humanity', ice = 'turnEnd:lycian_multi_munition'
  assert.deepEqual(tape(31), [restore, 'fire:' + restore, ice, 'fire:' + ice])
})

test('All run-end listeners fire, including a trashed Amaze and a delayed Arissana after a second run', () => {
  const result = run('run_end_probe.ts', [])
  assert.equal(result.status, 0, result.stderr)
  const cases: ReturnType<typeof probe>[] = []
  for (const line of result.stdout.trimEnd().split('\n')) {
    const row = JSON.parse(line)
    if (row.type === 'game') cases.push([])
    cases.at(-1)!.push(row)
  }
  // The marked R&D probe also exercises Virtuoso.
  const coverage = [...cases, read('success_probe.ts', 0)].map(listenerCounts)
  const ids: string[] = JSON.parse(readFileSync(new URL('./reactions_registry.json', import.meta.url), 'utf8')).on.runEnd
  for (const id of ids) {
    const key = 'runEnd:' + id
    assert.ok(coverage.some(c => c.matched[key] && c.fired[key]), key)
  }
  const tape = (index: number) => cases[index].flatMap(r => {
    if (r.type === 'game') return []
    const end = r.listeners!.filter((name, i, events) => name === 'match'
      ? events[i + 1]?.startsWith('runEnd:') : name.includes('runEnd:'))
    return end.length ? [end] : []
  })
  const grid = 'runEnd:amaze_amusements', zahya = 'runEnd:zahya_sadeghi_versatile_smuggler'
  const conduit = 'runEnd:conduit', shot = 'runEnd:trick_shot'
  assert.deepEqual(tape(2), [
    ['match', grid, zahya, conduit, shot], ['fire:' + shot], ['fire:' + zahya], ['fire:' + conduit], ['fire:' + grid],
  ])
  const retry = 'runEnd:always_have_a_backup_plan', temporary = 'runEnd:arissana_rocha_nahu_street_artist'
  assert.deepEqual(tape(7), [
    ['match', retry, temporary], ['fire:' + retry], ['fire:' + temporary],
  ])
})

test('Passing the only ice matches Sipa even without a swap, before Pichacao and the Corp effect', () => {
  const rows = read('pass_probe.ts', 9)
  const sipa = 'passIce:sipa', click = 'passIce:pichacao', swap = 'passIce:tatu_bola'
  assert.deepEqual(rows.flatMap(r => r.type !== 'game' && r.listeners?.length ? [r.listeners] : []), [
    ['match', swap, sipa, click], ['fire:' + sipa, 'fire:' + click], ['fire:' + swap],
  ])
})

test('Success snapshots both owners before the Runner acts and skips removed programs', () => {
  const dewi = 'success:dewi_subrotoputri_pedagogical_dhalang', dream = 'success:dreamnet'
  const quest = 'success:daily_quest', prav = 'success:pravdivost_consulting_political_solutions'
  const tape = (i: number) => read('success_probe.ts', i)
    .flatMap(r => r.type !== 'game' && r.listeners?.some(k => k.includes('success:')) ? [r.listeners] : [])
  assert.deepEqual(tape(15), [
    ['match', prav, quest, dewi, dream],
    ['fire:' + dewi, 'fire:' + dream],
    ['fire:' + prav],
    ['fire:' + quest],
  ])
  // Light the Fire! fires from the heap and blanks the attacked Daily Quest.
  assert.deepEqual(tape(10), [
    ['match', dewi, dream, 'success:light_the_fire'],
    ['fire:' + dewi],
    ['fire:' + dream, 'fire:success:light_the_fire'],
  ])
  // Into the Depths replaces the matched Leech before it can fire.
  assert.deepEqual(tape(8), [
    ['match', dewi, 'success:stowaway', 'success:leech', 'success:into_the_depths'],
    ['fire:success:into_the_depths'],
    ['fire:' + dewi, 'fire:success:stowaway'],
  ])
})

for (const event of ['success', 'breach', 'turnStart']) test(`Every printed ${event} listener matches and fires in legal probes`, () => {
  const result = run((event === 'turnStart' ? 'turn_start' : event) + '_probe.ts', [])
  assert.equal(result.status, 0, result.stderr)
  const registry = JSON.parse(readFileSync(new URL('./reactions_registry.json', import.meta.url), 'utf8'))
  const tape: string[] = result.stdout.trimEnd().split('\n').flatMap(line => {
    const row = JSON.parse(line)
    return row.type === 'game' ? [] : row.listeners
  })
  for (const prefix of [event + ':', 'fire:' + event + ':']) {
    const sources = new Set(tape.filter(s => s.startsWith(prefix)).map(s => s.slice(prefix.length)))
    assert.deepEqual([...sources].sort(), registry.on[event])
  }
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
