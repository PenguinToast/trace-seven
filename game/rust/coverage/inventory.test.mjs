import assert from 'node:assert/strict'
import test from 'node:test'
import { inventory } from './inventory.mjs'
import { cargoResults } from './native.mjs'
import { registrationSignature, review, rustTest, signature } from './review.mjs'

function scenarios(file, line) {
  return inventory({ select: (path, ts) => path === file && (!ts || ts === file + ':' + line) }).scenarios
}

test('each practice edition has separate obligations for the default side and its swapped opponent', () => {
  const rows = scenarios('tests/server/skirmishPresets.test.ts', 14)
  const editions = Map.groupBy(rows, r => r.params.format)
  for (const id of ['starter', 'boosted', 'own', 'standard', 'open', 'unlimited']) assert.ok(editions.has(id))
  for (const [id, entries] of editions) {
    const seats = entries.filter(r => r.params.side)
    assert.equal(entries.length, 3, id)
    assert.deepEqual(seats.map(r => r.params.side).sort(), ['corp', 'runner'], id)
    for (const [a,b] of [[0,1],[1,0]]) {
      assert.ok(seats[a].params.key)
      assert.equal(seats[a].params.key, seats[b].params.against, id)
      assert.ok(seats[a].assertions.some(check => check.at.endsWith(':46:7')), id)
    }
  }
})

test('an opponent opening covers the exact actions for each solver seat', () => {
  const rows = scenarios('tests/server/puzzles.test.ts', 248)
  for (const [side, actions] of [
    ['runner', ['run', 'continue', 'choice']],
    ['corp', ['rez', 'continue', 'advance', 'score']],
  ]) {
    const sequence = rows.filter(row => row.params.side === side && row.params.kind)
    assert.deepEqual(sequence.map(row => row.params.kind), actions)
    assert(sequence.every(row => !row.unresolved && row.assertions.length === 1))
  }
})

test('account scenarios retain idle sessions, each observer and asymmetric seat results', () => {
  const renewal = scenarios('tests/server/auth.test.ts', 365)
  const tabs = line => renewal.filter(r => r.assertions.some(a => a.at.includes(':' + line + ':'))).map(r => r.params.tab)
  assert.deepEqual(tabs(387), ['left', 'right', 'inactive'])
  assert.deepEqual(tabs(413), ['left', 'right'])
  const failed = scenarios('tests/server/adminAccess.test.ts', 141)
  for (const key of ['socket', 'feed'])
    assert.deepEqual(failed.flatMap(r => r.params[key] ?? []), ['corp', 'runner', 'admin'])
  const cards = scenarios('tests/server/playerCard.test.ts', 141)
  assert.deepEqual(cards.filter(r => r.params.viewer).map(r => r.params),
    [{ viewer: 'host', wins: 3 }, { viewer: 'opponent', wins: 1 }])
})

test('isolated database coverage requires the matching test lane', () => {
  const storage = 'server/src/native/receipts.rs::receipt_eviction_prunes_at_most_one_batch_and_respects_owner_boundaries'
  const ordinary = 'formats/tests/admission.rs::the_fifth_three_pointer_is_only_illegal_in_startup'
  const database = 'database/src/native/schema_test.rs::writable_startup_discards_starting_and_standby_sessions'
  assert(!rustTest(database))
  assert(rustTest(database, 'postgres'))
  assert(!rustTest(storage))
  assert(rustTest(storage, 'postgres'))
  assert(rustTest(ordinary))
  assert(!rustTest(ordinary, 'postgres'))
  const assets = 'assets/src/tests/release.rs::all_game_deep_links_reload_the_same_pinned_app_shell'
  assert(rustTest(assets, 'browser'))
  assert(!rustTest(assets))
  assert(!rustTest(assets, 'postgres'))
  assert(!rustTest(database, 'browser'))
})

test('a passing ruling cannot certify a namesake in another module or crate', () => {
  const name = 'baz_installs_fransofia_after_rez_in_time_to_bypass_the_ice'
  const a = 'rules/src/test_support/board/rig_audit/rulings/elevation.rs::' + name
  const b = 'rules/src/test_support/board/rulings/corp_identities/priority.rs::' + name
  const first = 'test test_support::board::rig_audit::rulings::elevation::' + name + ' ... ok'
  const second = 'test test_support::board::rulings::corp_identities::priority::' + name + ' ... ok'
  const both = cargoResults(first + '\n' + second)
  assert.equal(both(a).result, 'ok')
  assert.equal(both(b).result, 'ok')
  assert(!cargoResults(first)(b))
  assert(!cargoResults('test unrelated::' + name + ' ... ok')(a))
  assert(!cargoResults('Running unittests src/lib.rs (target/debug/deps/trace7_ai-a123)\n' + first)(a))
  assert(!cargoResults(first + '\n' + first)(a))
})

test('the isolated run must pass even when the workspace skips the same path-aliased test', () => {
  const name = 'writable_startup_discards_starting_and_standby_sessions'
  const target = 'database/src/native/schema_test.rs::' + name
  const header = 'Running unittests src/lib.rs (target/debug/deps/trace7_database-1a22)\n'
  const line = 'test native::schema::tests::' + name + ' ... '
  const skipped = header + line + 'ignored, requires checkout-local PostgreSQL\n'
  assert(!cargoResults(skipped)(target, 'postgres'))
  assert.equal(cargoResults(skipped + header + line + 'ok')(target, 'postgres').result, 'ok')
  assert.equal(cargoResults(skipped + line + 'FAILED')(target, 'postgres').result, 'FAILED')
  assert(!cargoResults(skipped + line + 'FAILED\n' + line + 'ok')(target, 'postgres'))
})

test('dynamic matrices pin each title and every choice on its path', () => {
  const rows = scenarios('tests/matches/rigPrograms.test.ts', 16)
  const data = rows.map(row => ({ ...row, observed: true,
    assertions: row.assertions.map(a => ({ ...a, hits: 1 })) }))
  const map = { ts: rows[0].ts, assertions: [19], matrix: registrationSignature(data, 19),
    rust: ['rules/src/test_support/rig.rs::a_paid_install_charges_the_printed_cost_and_loads_the_initial_counters'] }
  assert.throws(() => review(rows, map, 'missing'), /observed titles/)
  const [first, ...rest] = data
  assert.throws(() => review([{ ...first, title: 'substitution' }, ...rest], map, 'title'), /generated matrix/)
  const twice = first.assertions.map(a => ({ ...a, hits: 2 }))
  assert.throws(() => review([{ ...first, assertions: twice }, ...rest], map, 'twice'), /generated matrix/)
  review(data, map, 'initial')
  assert.ok(data.every(s => s.assertions.filter(a => a.mapping).length === 1))
})

test('paid install checks bind the print, counter and amount even under nested generated titles', () => {
  const rows = scenarios('tests/matches/rigPrograms.test.ts', 16)
  const [first, second, third] = rows
  assert.deepEqual(first.params, { kind: 'virus', id: 'botulus', n: 1 })
  const pair = [first, second].map(row => ({ title: row.title, params: [row.params] }))
  const mapping = { ts: first.ts, assertions: [19],
    rust: ['rules/src/test_support/rig.rs::a_paid_install_charges_the_printed_cost_and_loads_the_initial_counters'] }
  const stale = [pair[0], { ...pair[1], params: [{ ...second.params, n: 4 }] }]
  assert.throws(() => review(rows, { ...mapping, variants: stale }, 'stale'), /parameter set/)
  assert.ok(first.assertions.every(a => !a.mapping))
  review(rows, { ...mapping, variants: pair }, 'pair')
  assert.ok([first, second].every(r => r.assertions.filter(a => a.mapping === 'pair').length === 1))
  assert.ok(third.assertions.every(a => !a.mapping))
})

test('reviewing one saved Pelangi menu does not cover its other pool or another assertion', () => {
  const checks = scenarios('tests/engine/auditProgramEffects.test.ts', 10)
  const [live, saved] = checks
  assert.deepEqual(checks.map(s => s.params), [{ legacy: false }, { legacy: true }])
  const mapping = { ts: live.ts, title: live.title, params: [live.params], assertions: [23],
    rust: ['rules/src/run/tests/programs.rs::pelangi_uses_the_saved_pool_and_the_granted_name_expires_on_movement'] }
  assert.throws(() => review(checks, { ...mapping, digest: 'before-a-rule-change' }, 'outdated'), /source changed/)
  assert.throws(() => review(checks, { ...mapping, rust: ['rules/src/test_support.rs::table'] }, 'helper'), /native/)
  review(checks, mapping, 'live')
  assert.equal(live.assertions[0].mapping, 'live')
  assert.equal(live.assertions[1].mapping, undefined)
  assert.ok(saved.assertions.every(a => !a.mapping))
  assert.throws(() => review(checks, mapping, 'again'), /duplicate/)
})

test('review of a generation matrix goes stale on substitution even at identical size', () => {
  const rows = scenarios('tests/engine/auditOperationOptional.test.ts', 578)
  const first = rows[0]
  const mapping = { ts: first.ts, title: first.title, assertions: [585], matrix: signature(rows),
    rust: ['rules/src/runner/tests.rs::announced_pool_controls_complete_image_even_for_absent_cards'] }
  assert.deepEqual(rows.map(s => s.params.format), ['standard', 'open', 'unlimited'])
  assert.throws(() => review([...rows.slice(1), first], mapping, 'reordered'), /generated matrix/)
  review(rows, mapping, 'formats')
  assert.ok(rows.every(r => r.assertions[0].mapping === 'formats'))
})

test('an older pool with changed live gameplay requires an explicit migration test', () => {
  const rows = scenarios('tests/engine/archivesQuick.test.ts', 295)
  const mapping = { ts: rows[0].ts, title: rows[0].title, assertions: [303],
    reason: { kind: 'obsolete', detail: 'Quick picks are available on every live pool' } }
  assert.throws(() => review(rows, mapping, 'removed'), /resumed current rules/)
})

test('a never-entered condition needs its reviewed invariant and a native test on the exact deal', () => {
  const file = 'tests/ai/mirrormorph.test.ts'
  const row = {
    ts: file + ':43', title: 'deal', params: { credits: 12 }, observed: true,
    digest: '5adb26fc7d4ec7fa5dcbc8fa', unresolved: file + ':60:5',
    assertions: [{ at: file + ':62:49', digest: 'c8de40f0ec46f510f85ed707', hits: 0 }]
  }
  const map = {
    ts: row.ts, title: row.title, assertions: ['62:49'], params: [row.params],
    change: 'Inspect every action for the forbidden install, even when the guard never ran.',
    rust: ['ai/src/corp/tests/distinct.rs::a_trash_ability_and_an_operation_can_chain_but_two_operations_cannot']
  }
  for (const changed of [
    { observed: false }, { digest: 'other' }, { unresolved: file + ':61:5' },
    { assertions: [{ ...row.assertions[0], digest: 'other' }] },
    { assertions: [{ ...row.assertions[0], hits: 1 }] }
  ]) {
    assert.throws(() => review([{ ...row, ...changed }], map, 'changed'), /needs observation/)
  }
  assert.throws(() => review([row], { ...map, change: undefined }, 'missing'), /needs observation/)
  review([row], map, 'invariant')
  assert.equal(row.assertions[0].hits, 0)
  assert.equal(row.assertions[0].mapping, 'invariant')
})

test('each frozen sample has both an owner check and an independent continuation check', () => {
  const cases = inventory({ select: file => file === 'tests/server/frozenPositions.test.ts' }).scenarios
  const owners = cases.filter(s => s.ts.endsWith(':55'))
  const continuations = cases.filter(s => s.ts.endsWith(':91') || s.ts.endsWith(':105'))
  assert.ok(owners.length >= 1839)
  assert.equal(new Set(owners.map(c => c.params.index)).size, owners.length)
  assert.deepEqual(continuations.map(c => c.params.index).sort((a, b) => a - b), owners.map(c => c.params.index))
  assert.ok(continuations.every(c => c.assertions[0].at.endsWith(':80:5')))
})

test('rewards keep both negative Deep Dive paths and the steal after a cold reload', () => {
  const rows = scenarios('tests/server/rewards.test.ts', 236)
  const steps = (call, branch) => rows.filter(r => r.params.call === call && r.params.branch === branch)
    .sort((a, b) => a.params.step - b.params.step).map(r => r.params.action)
  assert.deepEqual(steps(272, 0), ['offworld_office', 'steal', 'decline', 'rd', 'continue', 'steal'])
  assert.deepEqual(steps(272, 1), ['palisade', 'leave', 'send_a_message', 'steal'])
  assert.deepEqual(steps(294, 0), ['steal'])
  const decks = scenarios('tests/server/historicalDecks.test.ts', 103)
  assert.equal(decks.length, 23)
  assert.equal(new Set(decks.map(r => JSON.stringify(r.params))).size, 23)
})

test('tail sampling keeps every command and the full multibyte failure burst', () => {
  const names = scenarios('tests/server/tracing.test.ts', 19).filter(r => r.params.op)
  const ops = new Set(names.map(r => r.params.op))
  assert.equal(ops.size, 68)
  for (const op of ['history', 'log', 'rewind', 'adminLog', 'move']) assert.ok(ops.has(op))
  assert.ok(names.every(row => row.assertions.length === 3))
  const burst = scenarios('tests/server/tracing.test.ts', 186).filter(r => r.params.span !== undefined)
  assert.deepEqual(burst.map(r => r.params.span).sort((x, y) => x - y), Array.from({ length: 72 }, (_, i) => i))
  assert.ok(burst.every(row => row.assertions.length === 3))
})
