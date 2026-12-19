import test from 'node:test'
import assert from 'node:assert/strict'
import { captionCause } from '../../engine/recordedLinks.ts'
import { add, agenda, exercise, fixture, install, live, pass, pick, start, step } from '../rulings/corpRulingsHelpers.ts'

test('Argus Crackdown damages successes protected even by unrezzed ice, but leaves bare servers alone', () => {
  const g = fixture(), op = add(g, 'argus_crackdown')
  install(g, 'palisade', 'rd')
  add(g, 'hedge_fund', 'deck')
  exercise(g.play(op))
  assert.ok(g.activeCards('corp').includes(op))
  assert.equal(g.canPlay(add(g, 'argus_crackdown')), false)
  g.active = 'runner'
  exercise(g.makeRun('archives'), pass)
  assert.equal(g.runner.hand.length, 5)
  exercise(g.makeRun('rd'), pass)
  assert.equal(g.runner.hand.length, 3)
})

test('Bigger Picture transfers only the credits the Runner actually loses', () => {
  const g = fixture(), op = add(g, 'bigger_picture')
  assert.equal(g.canPlay(op), false)
  g.runner.tags = 2
  g.runner.credits = 7
  exercise(g.play(op), (d) => pick(d, 'Give 1 tag'))
  assert.equal(g.runner.tags, 3)
  exercise(g.play(add(g, 'bigger_picture')), (d) => d.options.findIndex(o => o.mode === 'take' || o.mode === 2))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 0)
  assert.equal(g.corp.credits, 12)
})

test('Caveat Emptor trades higher profit for an extra Runner click and its modifiers can cancel', () => {
  const g = fixture()
  exercise(g.play(add(g, 'caveat_emptor')), (d) => pick(d, /^Gain 10/))
  assert.equal(g.corp.credits, 10)
  assert.equal(g.flags.nextClicks, 1)
  exercise(g.play(add(g, 'caveat_emptor')), (d) => pick(d, /^Gain 6/))
  assert.equal(g.corp.credits, 11)
  assert.equal(g.flags.nextClicks, 0)
})

test('DRM finds and installs an agenda but prevents scoring even a different ready agenda', () => {
  const g = fixture(), ready = agenda(g, 'greenmail')
  const found = add(g, 'bellona', 'deck')
  g.serial = 3
  assert.ok(g.canScore(ready))
  exercise(g.play(add(g, 'digital_rights_management')), (d) => pick(d, found, 'New remote'))
  assert.ok(g.project('runner').log.includes('corp reveals Bellona · Digital Rights Management'))
  assert.equal(found.zone, 'installed')
  assert.notEqual(found.server, ready.server)
  assert.ok(!g.canScore(ready))
})

test('Distributed Tracing after a steal supplies the tag for Retribution to trash hardware', () => {
  const g = fixture(), trace = add(g, 'distributed_tracing'), punishment = add(g, 'retribution')
  const chip = install(g, 'simulchip'), resource = install(g, 'paules_cafe')
  g.corp.clicks = 2 // play() charges only the additional click cost.
  assert.equal(g.canPlay(punishment), false)
  assert.equal(g.canPlay(trace), false)
  g.flags.lastSteal = 1
  exercise(g.play(trace))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.clicks, 1)
  exercise(g.play(punishment), (d) => {
    assert.ok(!d.options.some((o) => o.card === resource.uid))
    return pick(d, chip)
  })
  assert.equal(chip.zone, 'discard')
  assert.equal(g.runner.tags, 1)
  assert.equal(g.corp.credits, 1)
})

test('Mutually Assured Destruction trashes a chosen rezzed batch to set up End of the Line', () => {
  const g = fixture(), destruction = add(g, 'mutually_assured_destruction')
  const end = add(g, 'end_of_the_line')
  const asset = live(g, 'nico_campaign'), ice = live(g, 'palisade', 'rd')
  const spare = live(g, 'tithe', 'hq'), hidden = install(g, 'whitespace', 'hq')
  g.corp.credits = 7
  g.corp.clicks = 3
  assert.ok(!g.canPlay(end))
  exercise(g.play(destruction), (d) => {
    assert.ok(!d.options.some((o) => o.card === hidden.uid))
    return pick(d, ice, asset, 'Decline')
  })
  assert.equal(g.corp.clicks, 1)
  assert.equal(g.runner.tags, 2)
  assert.equal(asset.marks.trashBatch, ice.marks.trashBatch)
  assert.ok(spare.rezzed)
  exercise(g.play(end))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.corp.credits, 0)
})

test('Extract can cash out an unrezzed card to afford Vulture Fund', () => {
  const g = fixture(), asset = install(g, 'nico_campaign', 'new')
  g.corp.credits = 3
  exercise(g.play(add(g, 'extract')), (d) => {
    assert.equal(g.corp.credits, 6)
    return pick(d, asset)
  })
  assert.equal(asset.zone, 'discard')
  assert.equal(g.corp.credits, 9)
  exercise(g.play(add(g, 'vulture_fund')))
  assert.equal(g.corp.credits, 16)
  assert.equal(g.corp.badPub, 1)
})

test('Flood the Market counts iced remotes with roots, excluding bare, empty and central servers', () => {
  const g = fixture(), target = install(g, 'sacrifice_zone_expansion', 'new')
  install(g, 'tithe', target.server)
  install(g, 'tithe', install(g, 'nico_campaign', 'new').server)
  install(g, 'nico_campaign', 'new')
  install(g, 'tithe', 'new')
  install(g, 'tithe', 'rd')
  install(g, 'mavirus', 'rd')
  g.corp.clicks = 1
  exercise(g.play(add(g, 'flood_the_market')), (d) => pick(d, target))
  assert.equal(target.counters.advancement, 2)
  assert.equal(g.corp.credits, 2)
  assert.equal(g.corp.clicks, 0)
})

test('Measured Response requires threat and a recent success; the Runner can buy out exactly at 8', () => {
  for (const credits of [7, 8]) {
    const g = fixture(), op = add(g, 'measured_response')
    g.flags.lastSuccess = 1
    exercise(g.score(agenda(g, 'bellona')))
    assert.equal(g.canPlay(op), false)
    exercise(g.score(agenda(g, 'greenmail')))
    delete g.flags.lastSuccess
    assert.equal(g.canPlay(op), false)
    g.flags.lastSuccess = 1
    g.runner.credits = credits
    exercise(g.play(op), d => d.options.findIndex(a => a.answer))
    assert.equal(g.runner.credits, credits === 8 ? 0 : 7)
    assert.equal(g.runner.hand.length, credits === 8 ? 5 : 1)
    if (credits === 8) {
      const view = g.project('runner')
      const playAt = view.events!.findLast(e => e.kind === 'play' && e.uid === op.uid)!.at
      const prevention = view.events!.findLast(e => e.kind === 'prevent')!
      assert.deepEqual(captionCause(view, prevention.at), { kind: 'card', id: op.id, uid: op.uid, playAt })
    }
  }
})

test('Install warnings about HQ are private even when the Corp plays a public operation', () => {
  const g = fixture(true), op = add(g, 'red_level_clearance')
  start(g)
  step(g, 'play', op)
  const corp = g.project('corp')
  assert.equal(corp.effectChoices?.limit, 2)
  g.apply('corp', corp.actions.find(a => a.mode === 'gain-1-click')!.key)
  assert.equal(g.project('corp').effectChoices?.step, 2)
  assert.equal(g.project('runner').effectChoices, undefined)
  assert.equal(g.project('spectator').effectChoices, undefined)
})

test('Red Level Clearance can draw then install one of the newly drawn non-agendas', () => {
  const g = fixture(), target = add(g, 'nico_campaign', 'deck')
  g.corp.hand = []
  const excluded = add(g, 'bellona', 'deck')
  exercise(g.play(add(g, 'red_level_clearance')), (d) => {
    assert.ok(!d.options.some((o) => o.card === excluded.uid))
    const modes = d.effectChoices
    if (modes) {
      const install = modes.rows.find(r => r.mode === 'install-a-non-agenda')
      assert.equal(Boolean(install?.warning), modes.step === 1)
      assert.equal(modes.rows.find(r => r.mode === 'draw-2-cards')?.taken, modes.step - 1)
      return d.options.findIndex(o => o.mode === (modes.step === 1 ? 'draw-2-cards' : 'install-a-non-agenda'))
    }
    return pick(d, target, 'New remote')
  })
  assert.equal(excluded.zone, 'hand')
  assert.equal(target.zone, 'installed')
  assert.ok(!target.rezzed)
  assert.equal(g.corp.credits, 4)
})

test('Sprint can shuffle a newly drawn card and a prior HQ card back into R&D', () => {
  const g = fixture(), old = g.corp.hand[0]
  const [first, second, third] = g.corp.deck
  exercise(g.play(add(g, 'sprint')), (d) => pick(d, old, third))
  assert.ok(g.corp.deck.includes(old) && g.corp.deck.includes(third))
  assert.ok(g.corp.hand.includes(first) && g.corp.hand.includes(second))
  assert.equal(g.corp.hand.length, 6)
})

test('Scapenet removes a chip on a successful trace but a tie protects the target', () => {
  for (const resist of [0, 6, 7]) {
    const g = fixture(), chip = install(g, 'simulchip')
    const program = install(g, 'cleaver')
    g.flags.lastSuccess = 1
    const op = add(g, 'scapenet')
    if (!resist) g.corp.credits = op.card.cost!
    const pool = resist ? 7 : 0
    g.runner.credits = pool
    exercise(g.play(op), (d) => {
      assert.ok(!d.options.some((o) => o.card === program.uid))
      if (!d.traceBid) return pick(d, chip)
      assert.ok(pool, 'Scapenet skips a bid with no spendable credits')
      assert.equal(d.traceBid.uid, op.uid)
      assert.equal(d.focus, undefined)
      return d.options.findIndex(o => o.mode === (d.side === 'runner' ? resist : 0))
    })
    assert.equal(chip.zone, resist === 7 ? 'installed' : 'other')
    assert.equal(!!chip.marks.removed, resist < 7)
    assert.equal(program.zone, 'installed')
    const view = g.project('runner')
    const result = view.events?.find(e => e.kind === 'trace')
    assert.ok(result)
    assert.deepEqual([result.id, result.base, result.runner, result.success], ['scapenet', 7, resist, resist < 7])
    const playAt = view.events!.find(e => e.kind === 'play' && e.uid === op.uid)!.at
    assert.deepEqual(captionCause(view, result.at), { kind: 'card', id: op.id, uid: op.uid, playAt })
    assert.equal(g.runner.credits, pool - resist)
    assert.ok(!g.runner.discard.includes(chip))
  }
})
