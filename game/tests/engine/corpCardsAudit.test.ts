import test from 'node:test'
import { choiceValue } from '../../engine/api.ts'
import { EncounterRow } from '../../engine/encounterSubs.ts'
import { prepareResponse } from '../../engine/preparedResponse.ts'
import { blockedBreaks } from '../../engine/breakers.ts'
import { cardMention, cardName, english } from '../../engine/messages.ts'
import assert from 'node:assert/strict'
import { add, agenda, exercise, fixture, identity, install, live, run, pass, pick, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { reopen } from './restore.ts'

test('A transaction played by Plutus owns its draw, while only the Corp sees the drawn copies', () => {
  const g = fixture(true)
  live(g, 'plutus')
  const op = add(g, 'predictive_planogram', 'discard')
  const drawn = g.corp.deck.slice(0, 3)
  exercise(g.emit('turnStart'), d => d.focus === op ? d.options.findIndex(a => a.mode === 'draw') : pick(d, op))
  assert.equal(op.zone, 'other')
  for (const p of drawn) assert.ok(g.corp.hand.includes(p))
  for (const side of ['runner', 'corp', 'spectator'] as const) {
    const view = g.project(side)
    assert.ok(view.log.includes('corp plays Predictive Planogram · Plutus'))
    const event = view.events!.findLast(e => e.kind === 'draw')!
    assert.equal(event.source, op.id)
    assert.equal(event.count, 3)
    assert.deepEqual(event.uids, side === 'corp' ? drawn.map(p => p.uid) : undefined)
  }
})

test('An operation played by Sudden Commandment owns its install and advancement across a restore', () => {
  const game = fixture(true)
  const handUid = add(game, 'urtica_cipher').uid
  const grant = add(game, 'sudden_commandment'), op = add(game, 'mitosis')
  start(game)
  step(game, 'play', grant)
  step(game, 'select', op)
  for (const g of [game, reopen(game)]) {
    step(g, 'select', g.corp.hand.find(p => p.uid === handUid)!)
    g.apply('corp', g.project('corp').actions.find(a => a.mode === 'decline')!.key)
    for (const seat of ['corp', 'runner', 'omni', 'spectator'] as const) {
      const view = g.project(seat)
      const installed = view.events!.findLast(e => e.kind === 'install')!
      assert.equal(installed.source, op.id)
      assert.equal(installed.id, seat === 'corp' || seat === 'omni' ? 'urtica_cipher' : undefined)
      const cause = ({ id, uid }: typeof op) => ({
        kind: 'card', id, uid, playAt: view.events!.find(e => e.kind === 'play' && e.uid === uid)!.at,
      })
      assert.deepEqual(view.logMessages!.slice(-3).map(line => line.cause), [cause(grant), cause(op), cause(op)])
      assert.deepEqual(view.log.slice(-3), [
        'corp plays Mitosis · Sudden Commandment',
        'Corp installs a card in Server 1 · Mitosis',
        'Corp places 2 advancement counters on a facedown card · Mitosis',
      ])
    }
  }
})

test('Mitosis remembers the first install privately and advances it even if the Corp skips the second', () => {
  const g = fixture(true)
  const op = add(g, 'mitosis'), trap = add(g, 'urtica_cipher')
  add(g, 'offworld_office')
  start(g)
  step(g, 'play', op)
  step(g, 'select', trap)
  const view = g.project('corp')
  assert.ok(view.pickHint?.includes(trap.card.title))
  for (const side of ['runner', 'spectator'] as const) {
    const other = g.project(side)
    assert.equal(other.pickHint, undefined)
    assert.ok(!JSON.stringify(other).includes(trap.card.title))
  }
  assert.equal(trap.counters.advancement ?? 0, 0)
  const finish = view.actions.find(a => a.mode === 'decline')!
  g.apply('corp', finish.key)
  assert.equal(trap.counters.advancement, 2)
  assert.equal(trap.marks.noScoreRez, g.serial)
  assert.ok(!g.project('corp').actions.some(a => a.card === trap.uid && a.kind === 'rez'))
  const choices = g.project('spectator').choices
  assert.equal(choices?.find(c => c.source === op.uid)?.card, trap.uid)
  assert.ok(!JSON.stringify(choices).includes(trap.id))
})

test('Moon Pool trashes both HQ cards together and can reveal both to advance one target twice', () => {
  const g = fixture(), pool = live(g, 'moon_pool'), target = install(g, 'urtica_cipher', 'new')
  const pair = [add(g, 'offworld_office'), add(g, 'greenmail')]
  const open = add(g, 'send_a_message', 'discard')
  open.faceup = true
  use(g, pool, d => {
    const action = d.options[0].pickPurpose
    if (action === 'trash') assert.ok(pair.every(c => c.zone === 'hand'))
    if (action === 'recycle') {
      assert.ok(pair.every(c => c.zone === 'discard' && !c.faceup))
      assert.equal(pair[0].marks.trashBatch, pair[1].marks.trashBatch)
      assert.ok(!d.options.some(o => o.card === open.uid))
    }
    return pick(d, ...pair, target)
  })
  assert.ok(pair.every(c => g.corp.deck.includes(c)))
  assert.equal(target.counters.advancement, 2)
})

test('Lotus Haze moves Isaac Liberdade with his ability active in the new root', () => {
  const g = fixture(), haze = scored(g, 'lotus_haze', 3)
  const isaac = live(g, 'isaac_liberdade', 'hq')
  const palisade = live(g, 'palisade', 'rd')
  const strength = g.strength(palisade)
  use(g, haze, (d) => pick(d, isaac, 'R&D', palisade))
  assert.equal(isaac.server, 'rd')
  assert.equal(palisade.counters.advancement, 1)
  assert.equal(g.strength(palisade), strength + 2)
})

test('Plutus forfeits Greenmail as an additional cost and grants the Corp 4 credits', () => {
  const g = fixture(), plutus = install(g, 'plutus', 'new')
  const greenmail = scored(g, 'greenmail')
  g.corp.credits = 0
  exercise(g.rez(plutus), d => d.options[0].answer === true ? 0 : pick(d, greenmail))
  assert.equal(plutus.rezzed, true)
  assert.equal(greenmail.zone, 'other')
  assert.equal(g.corp.credits, 4)
})

test('Trust Operation can rez Plutus without three cards or a forfeitable agenda', () => {
  const g = fixture(), plutus = add(g, 'plutus', 'discard')
  g.corp.hand.splice(0)
  g.runner.tags = 1
  const operation = add(g, 'trust_operation')
  g.corp.credits = operation.card.cost!
  exercise(g.play(operation), (d) => pick(d, plutus, /New remote/))
  assert.equal(plutus.rezzed, true)
  assert.equal(g.corp.credits, 0)
})

test('Phật and The Red Room miss the first agenda if rezzed between steals', () => {
  const g = fixture()
  g.active = 'runner'
  exercise(g.access(add(g, 'greenmail')))
  const phat = live(g, 'phat_gioan_baotixita')
  const red = live(g, 'the_red_room', 'rd')
  exercise(g.access(add(g, 'greenmail')))
  assert.equal(g.runner.scored.length, 2)
  assert.equal(g.runner.hand.length, 5)
  assert.equal(red.counters.power ?? 0, 0)
  assert.equal(phat.counters.power ?? 0, 0)
})

test('the first installed Corp trash batch counts once and cannot retrigger a freshly rezzed copy', () => {
  const g = fixture()
  g.active = 'runner'
  scored(g, 'aggressive_trendsetting')
  const first = live(g, 'hostile_architecture')
  const later = install(g, 'hostile_architecture', 'new')
  exercise(g.trashMany([add(g, 'hedge_fund')], 'runner'))
  exercise(g.trashMany([install(g, 'palisade', 'rd'), first], 'runner'), pass)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.flags.nextClicks, 1)
  exercise(g.rez(later, Infinity))
  exercise(g.trashMany([later], 'runner'), pass)
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.flags.nextClicks, 1)
})

test('Storgotic Resonator cannot collect for a later trash after a matching grip card was trashed', () => {
  const g = fixture()
  identity(g, 'rene_loup_arcemont_party_animal')
  exercise(g.trashMany([add(g, 'cleaver')], 'corp'))
  const resonator = live(g, 'storgotic_resonator')
  exercise(g.trashMany([install(g, 'cleaver')], 'corp'))
  assert.equal(resonator.counters.power ?? 0, 0)
})

test('Cyberdex Sandbox can purge on score but cannot collect when Mavirus already purged', () => {
  const g = fixture()
  const sandbox = agenda(g, 'cyberdex_sandbox')
  use(g, live(g, 'mavirus'))
  const pelangi = install(g, 'pelangi')
  const amount = pelangi.counters.virus
  const credits = g.corp.credits
  exercise(g.score(sandbox), (d) => pick(d, 'Yes'))
  assert.equal(pelangi.counters.virus ?? 0, 0)
  assert.equal(g.corp.credits, credits)
  assert.deepEqual(g.project('runner').events?.filter(e => e.kind === 'purge').map(e => e.removed),
    [[], [{ uid: pelangi.uid, amount }]])
})

test('Working Prototype uninstalls a resource and its hosted cards', () => {
  const g = fixture(), prototype = live(g, 'working_prototype')
  const cafe = install(g, 'paules_cafe'), cleaver = add(g, 'cleaver')
  g.runner.clicks = 1
  use(g, cafe, (d) => pick(d, cleaver))
  assert.equal(cleaver.host, cafe)
  prototype.counters.power = 5
  g.corp.clicks = 1
  use(g, prototype, (d) => pick(d, cafe), 1)
  assert.equal(g.runner.deck[0], cafe)
  assert.ok(g.runner.discard.includes(cleaver))
  assert.equal(cleaver.marks.byGame, 1)
})

test('Yagi swaps an inner ice without moving the Runner and drops the trojan by game rule', () => {
  const g = fixture(), yagi = scored(g, 'project_yagi_uda', 1)
  const inner = live(g, 'tithe', 'rd')
  const outer = live(g, 'palisade', 'rd')
  const trojan = install(g, 'pichacao')
  assert.equal(trojan.host, inner)
  const replacement = add(g, 'whitespace')
  const r = run(g)
  r.position = 2
  r.ice = outer
  use(g, yagi, (d) => pick(d, inner, replacement, 'No'))
  assert.equal(r.ice, outer)
  assert.equal(r.position, 2)
  assert.equal(trojan.marks.byGame, 1)
  assert.deepEqual(g.servers.find((s) => s.id === 'rd')!.ice, [replacement, outer])
})

test('a second swap cannot identify the old ice by its new face-down slot', () => {
  for (const phase of ['encounter-ice', 'movement'] as const) {
    let firstOffer
    for (const sameCopy of [false, true]) {
      const g = fixture(true), yagi = scored(g, 'project_yagi_uda', 2)
      const old = live(g, 'palisade', 'rd')
      const first = add(g, 'tithe'), other = add(g, 'whitespace')
      const r = run(g)
      r.phase = phase
      r.ice = old
      r.subs = g.subs(old).map(s => new EncounterRow(s))
      r.subs[0].fired = true
      if (phase === 'movement') r.pastIce = { uid: old.uid, bypassed: false }
      assert.equal(g.project('runner').run?.ice, old.uid)
      use(g, yagi, d => pick(d, old, first, 'No'))
      const second = sameCopy ? old : other
      use(g, yagi, d => pick(d, first, second, 'No'))
      for (const viewer of ['runner', 'spectator'] as const) {
        const view = g.project(viewer)
        const face = view.servers.find(s => s.id === 'rd')!.ice[0]
        assert.equal(face.uid, second.uid)
        assert.equal(face.id, undefined)
        assert.equal(view.run?.ice, undefined)
      }
      const offer = prepareResponse(g, {
        side: 'corp', phase, window: phase, priority: 'first', options: [],
      }, 'runner', 1)?.prepare
      assert.ok(offer)
      assert.equal(offer.ice, undefined)
      if (sameCopy) assert.deepEqual(offer, firstOffer)
      else firstOffer = offer
      const installed = g.project('corp').servers.find(s => s.id === 'rd')!.ice[0]
      assert.equal(installed.iceTypes, undefined)
      assert.ok(installed.subs?.length && installed.subs.every(s => !s.fired && !s.broken))
      assert.equal(r.position, 1)
      if (phase === 'encounter-ice') assert.equal(r.replacementIce, second)
    }
  }
})

test('a root swap by Yagi triggers Tranquility Home Grid as an install', () => {
  const g = fixture(), yagi = scored(g, 'project_yagi_uda', 1)
  const grid = live(g, 'tranquility_home_grid')
  const nico = live(g, 'nico_campaign', grid.server)
  const replacement = add(g, 'greenmail')
  g.flags = {}
  g.active = 'runner'
  run(g).server = grid.server!
  const before = g.corp.credits
  use(g, yagi, d => d.focus === grid ? d.options.findIndex(a => a[choiceValue] === 'gain') : pick(d, nico, replacement, 'No'))
  assert.equal(g.corp.credits, before + 2)
  assert.equal(replacement.server, grid.server)
  assert.ok(g.corp.hand.includes(nico))
})

test('Sericulture spends an excess advancement at turn end and bars scoring until the next turn', () => {
  const g = fixture(), expansion = agenda(g, 'sericulture_expansion')
  expansion.counters.advancement++
  exercise(g.score(expansion))
  const target = agenda(g, 'greenmail')
  target.counters.advancement -= 2
  exercise(g.emit('turnEnd'), (d) => pick(d, 'Yes', target))
  assert.equal(expansion.counters.agenda, 0)
  assert.equal(target.counters.advancement, g.advancement(target))
  assert.equal(g.canScore(target), false)
  g.serial += 2
  assert.equal(g.canScore(target), true)
})

test('Perfect Recall gains a counter on score and prevents Whistleblower stealing even for free', () => {
  const g = fixture(), recall = live(g, 'perfect_recall')
  exercise(g.score(agenda(g, 'greenmail', recall.server)))
  assert.equal(recall.counters.power, 2)
  const named = add(g, 'bellona'), copy = install(g, 'bellona', recall.server)
  g.active = 'runner'
  install(g, 'whistleblower')
  g.runner.credits = 0
  const r = run(g)
  r.server = recall.server!
  use(g, recall, (d) => pick(d, named))
  exercise(g.emit('success'), (d) => pick(d, 'Yes', 'Bellona'))
  assert.ok(r.freeStealTitles?.has('bellona'))
  const namedCopies = (view: ReturnType<typeof g.project>) => view.choices?.filter(c => c.value === 'Bellona')
  const before = namedCopies(g.project('runner'))
  assert.deepEqual(before?.map(c => c.id), ['perfect_recall', 'whistleblower'])
  assert.ok(!JSON.stringify(before).includes(named.uid))
  exercise(g.access(copy), pass)
  assert.equal(copy.zone, 'installed')
  assert.ok(!r.freeStealTitles?.has('bellona'))
  assert.deepEqual(namedCopies(g.project('runner'))?.map(c => c.id), ['perfect_recall'])
})

test('Light the Fire! blanks even the on-rez and self-trash abilities of cards in the attacked root', () => {
  for (const id of ['spin_doctor', 'calvin_b4l3y']) {
    const g = fixture()
    const card = install(g, id, 'new')
    const fire = install(g, 'light_the_fire')
    g.active = 'runner'
    g.runner.clicks = 4
    const hand = g.corp.hand.length
    use(g, fire, (d) => pick(d, /^Rez /, 'Yes', 'Pass priority', /^Approach/))
    assert.equal(card.zone, 'discard')
    assert.equal(card.marks.wasRezzed, 1)
    assert.equal(g.corp.hand.length, hand, id)
  }
})

test('Light the Fire! publicly marks only the attacked root, without revealing its cards', () => {
  const g = fixture(true)
  const card = install(g, 'urtica_cipher', 'new')
  const ice = install(g, 'palisade', card.server)
  const other = install(g, 'offworld_office', 'new')
  const fire = install(g, 'light_the_fire')
  g.active = 'runner'
  g.runner.clicks = 4
  let checked = false
  use(g, fire, d => {
    if (!g.run) return d.options.findIndex(o => o.mode === card.server)
    if (!checked) {
      for (const side of ['corp', 'runner', 'spectator'] as const) {
        const servers = g.project(side).servers
        const root = servers.find(s => s.id === card.server)!
        assert.deepEqual(root.root[0].suppressed, { source: fire.id, until: 'run' })
        assert.equal(root.root[0].id, side === 'corp' ? card.id : undefined)
        assert.equal(root.ice[0].uid, ice.uid)
        assert.equal(root.ice[0].suppressed, undefined)
        assert.equal(servers.find(s => s.id === other.server)!.root[0].suppressed, undefined)
      }
      checked = true
    }
    return pass(d)
  })
  assert.ok(checked)
})

test('Transport Monopoly prevents success, but Light the Fire! still blanks the root on access', () => {
  for (const id of ['bellona', 'project_vacheron', 'urtica_cipher']) {
    const g = fixture(), monopoly = scored(g, 'transport_monopoly', 2)
    const root = install(g, id, 'new')
    const fire = install(g, 'light_the_fire')
    g.active = 'runner'
    g.runner.clicks = 4
    g.runner.credits = 0
    use(g, fire, (d) => pick(d, /Prevent successful run/, 'Pass priority', /^Approach/, /^Steal /))
    assert.equal(monopoly.counters.agenda, 1)
    assert.equal(g.runner.hand.length, 4)
    assert.equal(root.zone, root.card.type === 'agenda' ? 'scored' : 'installed')
    assert.equal(root.counters.agenda ?? 0, 0)
  }
})

test('Ansel stops Light the Fire! trashing even facedown Corp cards on success', () => {
  const g = fixture()
  const target = install(g, 'urtica_cipher', 'new')
  live(g, 'ansel_1_0', target.server)
  const fire = install(g, 'light_the_fire')
  g.active = 'runner'
  g.runner.clicks = 1
  use(g, fire, pass)
  assert.equal(g.flags['success:' + target.server], 1)
  assert.equal(g.runner.hand.length, 4)
  assert.equal(target.zone, 'installed')
})

test('Into the Depths counts the unrezzed ice passed after Yagi interrupts an encounter', () => {
  const g = fixture(), yagi = scored(g, 'project_yagi_uda', 1)
  const old = live(g, 'palisade', 'rd'), replacement = add(g, 'tithe')
  add(g, 'hedge_fund', 'deck')
  g.apply('corp', 'windows')
  g.active = 'runner'
  g.runner.credits = 1
  exercise(g.play(add(g, 'into_the_depths')), (d) => {
    if (d.phase === 'encounter-ice' && d.side === 'corp') return pick(d, yagi, 'Pass priority')
    if (d.phase === 'movement' && g.run?.ice === replacement) {
      assert.equal(g.run.subs.length, 0)
      const face = g.project('corp').servers.find(s => s.id === 'rd')!.ice[0]
      assert.deepEqual(face.subs?.map(s => s.label), g.subs(replacement).map(s => s.label))
    }
    return pick(d, 'R&D', old, replacement, 'No', 'Pass priority', /^Approach/, /^Gain 4/)
  })
  assert.equal(old.zone, 'hand')
  assert.equal(g.flags.encounters, 1)
  assert.equal(g.flags.success, 1)
  assert.equal(g.runner.credits, 4)
})

test('Hush removes Rime’s extra rez window but still lets the Corp rez it on approach', () => {
  const g = fixture()
  const ice = install(g, 'rime', 'rd')
  g.active = 'runner'
  g.apply('corp', 'windows')
  const rezWindows = () => {
    const windows: string[] = []
    exercise(g.makeRun('rd'), d => {
      if (d.options.some(o => o.kind === 'rez' && o.card === ice.uid)) windows.push(d.phase)
      return pass(d)
    })
    return windows
  }
  assert.ok(rezWindows().includes('initiation'))
  const hush = install(g, 'hush')
  assert.equal(hush.host, ice)
  assert.deepEqual(rezWindows(), ['approach-ice'])
  exercise(g.trash(hush), pass)
  assert.ok(rezWindows().includes('initiation'))
})

test('Leaving Bellona in Archives does not trigger Audrey or consume Loup’s first trash', () => {
  const g = fixture()
  identity(g, 'rene_loup_arcemont_party_animal')
  const audrey = install(g, 'audrey_v2')
  const bellona = add(g, 'bellona', 'discard')
  const asset = install(g, 'spin_doctor', 'new')
  g.active = 'runner'
  const hand = g.runner.hand.length
  exercise(g.breach('archives'), d => pick(d, 'Leave card'))
  assert.equal(bellona.zone, 'discard')
  assert.equal(g.runner.hand.length, hand)
  assert.equal(audrey.counters.virus ?? 0, 0)
  exercise(g.access(asset), d => pick(d, /^Trash ·/))
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.hand.length, hand + 1)
  assert.equal(audrey.counters.virus, 1)
})

test('Hákarl blocks F2P’s printed break only while Pelangi gives it the bioroid subtype', () => {
  const g = fixture()
  const ice = live(g, 'f2p', 'rd')
  const hakarl = install(g, 'hakarl_1_0', 'rd')
  const payment = live(g, 'spin_doctor')
  const pelangi = install(g, 'pelangi')
  g.active = 'runner'
  run(g)
  exercise(g.rez(hakarl, Infinity), d => pick(d, payment))
  assert.ok(!payment.rezzed)
  const offered: boolean[] = []
  exercise(g.encounterIce(ice), d => {
    if (d.prompt?.includes('Which subtype')) return pick(d, 'bioroid')
    if (d.window === 'encounter-ice' && d.side === 'runner') {
      offered.push(d.options.some(o => o.kind === 'runner-ability' && o.card === ice.uid))
      if (offered.length === 1) return pick(d, pelangi)
      const reason = blockedBreaks(g, ice, 'encounter-ice')[0].reason
      assert.deepEqual(cardMention(reason, hakarl.card), cardName(hakarl))
      const { choices, log } = g.project('runner')
      const lock = choices!.find(c => c.source === hakarl.uid)!
      assert.equal(english(reason), hakarl.card.title + '\n' + lock.effect)
      assert.ok(log.some(line => line.includes(lock.effect)))
    }
    return pass(d)
  })
  assert.deepEqual(offered, [true, false])
  assert.ok(!g.subtype(ice, 'bioroid'))
})
