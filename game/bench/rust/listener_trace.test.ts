import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import { instrument, registrationCoverage } from './listener_trace.ts'
import { listenerCounts } from './reaction_check.ts'
import { plans, probe } from './rez_window_probe.ts'
import { plans as turnEndPlans } from './turn_end_probe.ts'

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

function readCases(file: string) {
  const result = run(file, [])
  assert.equal(result.status, 0, result.stderr)
  const cases: ReturnType<typeof probe>[] = []
  for (const line of result.stdout.trimEnd().split('\n')) {
    const row = JSON.parse(line)
    if (row.type === 'game') cases.push([])
    cases.at(-1)!.push(row)
  }
  return cases
}

test('Played listeners precede the run and an action refund can wait for a trash decision', () => {
  const cases = readCases('action_probe107.ts')
  const fires = (i: number) => cases[i].flatMap(r => r.type === 'game' ? [] : r.listeners ?? [])
    .filter(s => s.startsWith('fire:played:'))
  const three = ['fire:played:debbie_downtown_moreira', 'fire:played:swift', 'fire:played:touchstone']
  assert.deepEqual(fires(0), three)
  assert.deepEqual(fires(1), three.toReversed())
  assert.equal(listenerCounts(cases[2]).fired['action:juli_moreira_lee'], 1)
  assert.equal(listenerCounts(cases[2]).fired['action:mirrormorph_endless_iteration'], 1)
  assert.deepEqual(fires(3), ['fire:played:nebula_talent_management_making_stars'])
  for (const i of [0, 1]) {
    const steps = cases[4 + i].filter(r => r.type === 'step')
    const order = steps.findIndex(r => r.listeners?.includes('action:wage_workers'))
    assert.ok(order >= 0)
    assert.equal(listenerCounts(cases[4 + i]).fired['play:nuvem_sa_law_of_the_land'], 1)
    assert.equal(steps[order + 1].state.corp.clicks, i)
    assert.equal(steps[order + 2].state.corp.clicks, 1)
    assert.equal(steps[order + 2].phase, 'response')
  }
})

test('Break batches and completed arrows preserve trigger order and count physical activations', () => {
  const cases = readCases('break_probe.ts')
  const tape = (i: number) => cases[i].flatMap(r => r.type === 'game' ? [] : r.listeners ?? [])
  assert.deepEqual(tape(0), [
    'match', 'break:gold_farmer', 'break:flux_capacitor', 'break:the_tungsten_tailor', 'fullBreak:makler',
    'fire:break:flux_capacitor', 'fire:break:the_tungsten_tailor', 'fire:fullBreak:makler', 'fire:break:gold_farmer',
  ])
  // All six clicks match, including three on different ice with no effect.
  assert.equal(listenerCounts(cases[5]).fired['iceBreakClick:tyr'], 6)
  // Mycoweb contributes four completions plus its copy. A match for the
  // event named fire is distinct from a fire: prefix on its invocation.
  for (const [i, n] of [2, 5, 1, 1].entries()) {
    const counts = listenerCounts(cases[6 + i])
    assert.equal(counts.matched['fire:raindrops_cut_stone'], n)
    assert.equal(counts.fired['fire:raindrops_cut_stone'], n)
    assert.ok(tape(6 + i).indexOf('runEnd:raindrops_cut_stone') >
      tape(6 + i).lastIndexOf('fire:fire:raindrops_cut_stone'))
  }
})

test('Tag order matches both owners before either private zone is inspected', () => {
  const [first, second, , , corp] = readCases('tag_probe.ts')
  const reality = 'tag:nbn_reality_plus', event = 'tag:privileged_access'
  const seb = 'tag:sebastiao_souza_pessoa_activist_organizer'
  const tape = (rows: ReturnType<typeof probe>) => rows.flatMap(r => r.type === 'game' ? [] : r.listeners ?? [])
    .filter(s => /(^|:)tag:/.test(s))
  assert.deepEqual(tape(first), [reality, seb, event, 'fire:' + seb, 'fire:' + event, 'fire:' + reality])
  assert.deepEqual(tape(second), [reality, seb, event, 'fire:' + event, 'fire:' + seb, 'fire:' + reality])
  const identity = 'removeTag:synapse_global_faster_than_thought'
  const records = corp.flatMap(r => r.type === 'game' ? [] : r.listeners ?? [])
  assert.deepEqual(records.filter(s => s.includes('removeTag:')), [identity, 'fire:' + identity])
})

test('The Corp damage listener waits for the Runner and any resulting sabotage', () => {
  const corp = 'damage:au_co_the_gold_standard_in_clones', runner = 'damage:esa_afontov_eco_insurrectionist'
  for (const index of [0, 1]) {
    const rows = read('core_damage_probe.ts', index)
    const steps = rows.filter(r => r.type === 'step')
    const offer = steps.findIndex(r => r.listeners?.includes(runner))
    assert.ok(offer >= 0)
    assert.deepEqual(steps[offer].listeners, ['match', corp, runner, 'fire:' + runner])
    assert.equal(steps.findIndex(r => r.listeners?.includes('fire:' + corp)), offer + (index ? 3 : 1))
  }
})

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
  const match = readFileSync(new URL('../../engine/match.ts', import.meta.url), 'utf8')
  for (const anchor of ['canPreventDamage(p)', 'on!.beforeDamage(this, p)'])
    assert.throws(() => instrument(match.replaceAll(anchor, 'other(p)'), 'match'), /one reaction anchor/)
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

test('Purge pays during the score, while Witch Hunt and Cacophony wait for action end', () => {
  function firing(index: number, event: string) {
    const steps = read('turn_probe.ts', index).filter(r => r.type === 'step')
    const fired = steps.findIndex(r => r.listeners!.includes('fire:' + event))
    assert.ok(fired > 0)
    assert.deepEqual(steps[fired].listeners, ['match', event, 'fire:' + event])
    return { before: steps[fired - 1], after: steps[fired], last: steps.at(-1)! }
  }
  const sandbox = firing(50, 'purge:cyberdex_sandbox')
  assert.equal(sandbox.before.actions[0].pickPurpose, 'purge')
  assert.equal(sandbox.after.state.corp.credits, sandbox.before.state.corp.credits + 4)
  const witch = firing(51, 'actionEnd:witch_hunt')
  assert.equal(witch.before.actions[witch.before.choice].kind, 'end-turn')
  assert.equal(witch.after.state.runner.tags, 3)
  assert.equal(witch.after.actions[0].pickPurpose, 'discard')
  const song = firing(52, 'actionEnd:cacophony')
  assert.equal(song.after.actions[song.after.choice].answer, true)
  assert.equal(song.last.state.corp.discard.length, 3)
  assert.equal(song.last.phase, 'end-window')
})

test('Damage snapshots and alternating priority stay distinct from queued listeners', () => {
  const paid = 'beforeDamage:airbladex_jsrf_ed', conditional = 'beforeDamage:prana_condenser'
  const first = ['prevention', paid, conditional, 'interrupt:' + paid]
  const rows = read('prevention_probe.ts', 1)
  const tape = (rows: ReturnType<typeof probe>) => rows.flatMap(r =>
    r.type !== 'game' && r.listeners!.some(name => name.includes('beforeDamage:')) ? [r.listeners!] : [])
  assert.deepEqual(tape(rows), [first, ['interrupt:' + conditional], ['interrupt:' + paid]])
  const counts = listenerCounts(rows)
  assert.equal(counts.windows, 0)
  assert.deepEqual(counts.matched, {})
  assert.deepEqual(counts.fired, {})
  assert.deepEqual(counts.prevention, { windows: 1, eligible: { [paid]: 1, [conditional]: 1 },
    invoked: { [paid]: 2, [conditional]: 1 } })
  const on = { beforeDamage: ['airbladex_jsrf_ed', 'prana_condenser'] }
  assert.equal(registrationCoverage(on, {}, counts.prevention).fired, 2)
  assert.throws(() => registrationCoverage(on, { [paid]: { matched: 1, fired: 1 } }), /Unexpected/)
  // Preventing all the damage cancels the Corp offer. The same installed
  // Airblade does not reappear for Cataloguer's second, off-run access.
  assert.deepEqual(tape(read('prevention_probe.ts', 9)), [first])
  assert.deepEqual(tape(read('prevention_probe.ts', 12)), [
    first, ['prevention', conditional, 'interrupt:' + conditional],
  ])
})

test('Turn end keeps the matched Class Act but cancels its draw if Poemu trashes it', () => {
  const cases = readCases('turn_end_probe.ts')
  const tape = (index: number) => cases[index]
    .flatMap(r => r.type === 'game' ? [] : r.listeners!.filter(k => k.includes('turnEnd:')))
  const act = 'turnEnd:the_class_act', poemu = 'fire:turnEnd:paladin_poemu'
  const upkeep = (trash: string) => tape([...turnEndPlans()].findIndex(p => p.name === 'upkeep' && p.trash === trash))
  const kept = upkeep('fencer_fueno'), removed = upkeep('the_class_act')
  assert.ok(kept.indexOf(act) >= 0 && kept.indexOf(act) < kept.indexOf(poemu))
  assert.deepEqual(kept.slice(0, kept.indexOf(poemu) + 1), removed.slice(0, removed.indexOf(poemu) + 1))
  assert.equal(kept.at(-1), 'fire:' + act)
  assert.ok(!removed.includes('fire:' + act))
  // One turn for a facedown HQ discard, then the other player's turn
  // for the unconditional end-of-turn derez on ice.
  const restore = 'turnEnd:jinteki_restoring_humanity', ice = 'turnEnd:lycian_multi_munition'
  const jinteki = cases.findIndex(([g]) => g.type === 'game' && g.seed === 'finish-turn/4' &&
    g.corp.identity === 'jinteki_restoring_humanity')
  assert.deepEqual(tape(jinteki), [restore, 'fire:' + restore, ice, 'fire:' + ice])
})

test('All run-end listeners fire, including a trashed Amaze and a delayed Arissana after a second run', () => {
  const cases = readCases('run_end_probe.ts')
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

test('Redirect, instruction prevention and bypass trace the original matches before any cancellation', () => {
  const cases = readCases('entry_probe.ts')
  const tape = (i: number, event: string) => cases[i].flatMap(r =>
    r.type === 'game' ? [] : r.listeners!.filter(k => k.includes(event + ':')))
  const baker = 'beforeApproach:baker', maintenance = 'beforeApproach:maintenance_access'
  assert.deepEqual(tape(20, 'beforeApproach'), []) // Installed Baker, but a basic Archives run.
  for (const i of [21, 22]) assert.deepEqual(tape(i, 'beforeApproach'), [baker, 'fire:' + baker])
  assert.deepEqual(tape(23, 'beforeApproach'), [maintenance, 'fire:' + maintenance])
  const blade = 'beforeEncounter:airbladex_jsrf_ed'
  assert.deepEqual(tape(9, 'beforeEncounter'), [blade, 'fire:' + blade, blade, 'fire:' + blade])
  const ice = 'bypass:lethe', rig = 'bypass:capybara', heap = 'bypass:jeitinho'
  assert.deepEqual(tape(17, 'bypass'), [ice, rig, heap, 'fire:' + rig, 'fire:' + heap])
  assert.deepEqual(tape(19, 'bypass'), [ice, rig, heap, 'fire:' + heap, 'fire:' + rig, 'fire:' + ice])
})

test('Passing the only ice matches Sipa even without a swap, before Pichacao and the Corp effect', () => {
  const rows = read('pass_probe.ts', 9)
  const sipa = 'passIce:sipa', click = 'passIce:pichacao', swap = 'passIce:tatu_bola'
  assert.deepEqual(rows.flatMap(r => r.type !== 'game' && r.listeners?.length ? [r.listeners] : []), [
    ['match', swap, sipa, click], ['fire:' + sipa, 'fire:' + click], ['fire:' + swap],
  ])
})

test('Encounter matches precede payment checks, and a bypass cancels unselected listeners', () => {
  function encounter(index: number) {
    const rows = read('encounter_probe.ts', index)
    const steps = rows.filter(r => r.type === 'step')
    const tape = rows.flatMap(r => r.type === 'game' ? [] : r.listeners!.filter(k => k.includes('encounter:')))
    return { steps, tape }
  }
  const charm = 'encounter:devil_charm', mal = 'encounter:malandragem'
  const reduced = encounter(0), early = encounter(1)
  // Both abilities resolve either way. Only Charm first makes Sandstone
  // weak enough to spend a counter and bypass its printed instruction.
  assert.deepEqual(reduced.tape, [charm, mal, 'fire:' + charm, 'fire:' + mal])
  assert.deepEqual(early.tape, [charm, mal, 'fire:' + mal, 'fire:' + charm])
  assert.ok(reduced.steps.some(r => r.actions[r.choice].mode === 'spend'))
  assert.ok(!early.steps.some(r => r.actions[r.choice].mode === 'spend'))
  const back = 'encounter:backstitching', ward = 'encounter:fransofia_ward'
  assert.deepEqual(encounter(4).tape, [back, ward, 'fire:' + back, 'fire:' + ward])
  assert.deepEqual(encounter(5).tape, [back, ward, 'fire:' + ward])
})

test('Approach and encounter end distinguish matching, conditional effects and active seat order', () => {
  const listener = (i: number, key: string) => read('exit_probe.ts', i)
    .flatMap(r => r.type === 'step' && r.listeners?.includes(key) ? [[r.phase, r.listeners]] : [])
  const seeker = 'encounterEnd:knowledge_seeker', dragon = 'encounterEnd:gamedragon_pro'
  // Seeker matches below its threshold even if its end-the-run subroutine fired.
  const both = ['match', seeker, dragon, 'fire:' + dragon, 'fire:' + seeker]
  assert.deepEqual(listener(0, seeker), [['response', both]])
  assert.deepEqual(listener(1, seeker), [['movement', both]])
  // Mitra replaces the approached ice without opening another approach trigger.
  const mitra = 'approachIce:mitra_aman'
  assert.deepEqual(listener(2, mitra), [['choice', ['match', mitra, 'fire:' + mitra]]])
  // The second bypass still fires even though Cloud Eater was rezzed last turn.
  assert.deepEqual(listener(3, 'fire:encounterEnd:cloud_eater').map(([phase]) => phase), ['choice', 'movement'])
  assert.deepEqual(listener(7, dragon), [['movement', ['match', dragon, 'fire:' + dragon]]])
})

test('Server listeners survive a changed approach position but stop on a real run end', () => {
  const toll = 'approachServer:manegarm_skunkworks', psi = 'approachServer:letheia_nisei'
  const nano = 'approachServer:nanisivik_grid', deny = 'approachServer:anoetic_void'
  const tape = (i: number) => read('approach_server_probe.ts', i)
    .flatMap(r => r.type !== 'game' && r.listeners?.some(k => k.includes('approachServer:')) ? [r.listeners] : [])
  // First finish the previous approach after Letheia, then reach the same server again.
  assert.deepEqual(tape(0), [
    ['match', psi, toll], ['fire:' + psi], ['fire:' + toll], ['match', toll, 'fire:' + toll],
  ])
  assert.deepEqual(tape(1), [['match', psi, toll], ['fire:' + psi]])
  // An empty Archives and an unaffordable optional cost are still order choices.
  assert.deepEqual(tape(3), [
    ['match', nano, deny, toll], ['fire:' + nano], ['fire:' + deny, 'fire:' + toll],
  ])
  assert.deepEqual(tape(4), [['match', nano, deny, toll], ['fire:' + toll]])
  const grid = 'approachServer:cayambe_grid'
  assert.deepEqual(tape(6), [['match', grid, 'fire:' + grid]])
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

test('The first draw can interrupt Lat or damage before The Class Act draws four', () => {
  const name = 'beforeDraw:the_class_act'
  for (const [index, count] of [[3, 2], [4, 5], [16, 3]]) {
    const rows = read('turn_end_probe.ts', index)
    const offers = rows.filter(r => r.type === 'step' && r.listeners!.includes(name))
    assert.equal(offers.length, 1)
    const draw = offers[0]
    assert.ok(draw.type === 'step')
    assert.equal(draw.actions.length, count)
    assert.deepEqual(draw.listeners!.slice(-3), ['match', name, 'fire:' + name])
    const own = rows.findIndex(r => r.type === 'step' && r.listeners!.includes('fire:turnEnd:the_class_act'))
    // Declining Lat makes the resource's own draw the first one. Otherwise
    // the earlier draw already spent the interrupt before that listener fires.
    if (index === 4) assert.equal(rows[own], draw)
    else assert.ok(own > rows.indexOf(draw))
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
