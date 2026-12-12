import { advance, assert, create, fixture, identity, inRun, installed, label, play, test, use } from '../rulings/actionCases.ts'

test('Zwicky can draw the ice Greasing the Palm installs, even when the install spends the whole gain', () => {
  const g = fixture('corp')
  identity(g, 'the_zwicky_group_invisible_hands')
  for (let i = 0; i < 5; i++) installed(g, 'tithe', 'hq')
  const ice = create(g, 'palisade', 'deck')
  const before = g.corp.credits
  const op = play(g, 'greasing_the_palm', (d) => label(d, 'Yes') ?? label(d, 'Palisade') ?? label(d, 'HQ'))
  assert.equal(ice.zone, 'installed')
  assert.equal(ice.server, 'hq')
  assert.equal(g.corp.credits, before - op.card.cost!)
})

test('Rejig takes Touchstone out of play before the first-event trigger', () => {
  const g = fixture()
  const returned = installed(g, 'touchstone')
  const hardware = create(g, 'buffer_drive')
  play(g, 'rejig', (d) => {
    if (d.prompt === 'Return a card to the grip') {
      assert.equal(returned.counters.credit ?? 0, 0)
      assert.equal(g.flags['played:event'] ?? 0, 0)
      return label(d, 'Touchstone')
    }
    return label(d, 'Buffer Drive')
  })
  assert.equal(returned.zone, 'hand')
  assert.equal(hardware.zone, 'installed')
})

test('Khusyuk counts printed costs of faceup cards and charges no additional credits', () => {
  const g = fixture()
  installed(g, 'cleaver')
  installed(g, 'unity')
  installed(g, 'cleaver').faceup = false
  const third = create(g, 'palisade', 'deck')
  const agenda = create(g, 'offworld_office', 'deck')
  const top = create(g, 'hedge_fund', 'deck')
  const before = g.runner.credits
  const event = play(g, 'khusyuk', d => {
    if (d.options.some(o => o.kind === 'select' && o.card === agenda.uid)) {
      assert.deepEqual(d.options.map(o => o.card), [top.uid, agenda.uid])
      return 1
    }
  })
  assert.equal(g.runner.credits, before - event.card.cost!)
  assert.deepEqual(g.runner.scored, [agenda])
  assert.deepEqual(new Set(g.corp.deck), new Set([third, top]))
})

test('CR 8.1.4 · A facedown installed card cannot pay Rejig or Spec Work costs', () => {
  const g = fixture()
  const hidden = installed(g, 'unity'), rejig = create(g, 'rejig'), spec = create(g, 'spec_work')
  hidden.faceup = false
  assert.equal(g.memory(), 0)
  assert.ok(!g.activeCards('runner').includes(hidden))
  assert.ok(!g.canPlay(rejig) && !g.canPlay(spec))
  const visible = installed(g, 'cleaver')
  advance(g.play(rejig), d => {
    assert.ok(d.options.every(o => o.card !== hidden.uid))
    return d.options.findIndex(o => o.card === visible.uid)
  })
  assert.equal(visible.zone, 'installed')
  hidden.faceup = true
  assert.equal(g.memory(), visible.card.memory! + hidden.card.memory!)
  assert.ok(g.activeCards('runner').includes(hidden))
})

test('Tag punishment cannot identify or trash facedown cards by type', () => {
  const g = fixture('corp')
  g.runner.tags = 1
  const resource = installed(g, 'daily_casts'), program = installed(g, 'cleaver')
  resource.faceup = program.faceup = false
  assert.ok(!g['basics']('corp').some(o => o.kind === 'trash-resource'))
  const asset = create(g, 'nico_campaign')
  g.move(asset, 'discard')
  for (const id of ['trust_operation', 'retribution'])
    play(g, id, d => {
      assert.ok(d.options.every(o => o.card !== resource.uid && o.card !== program.uid))
      return undefined
    })
  assert.equal(asset.rezzed, true)
  assert.equal(resource.zone, 'installed')
  assert.equal(program.zone, 'installed')
})

test('Backroom Machinations pays its tag before the operation is played', () => {
  const g = fixture('corp')
  identity(g, 'synapse_global_faster_than_thought')
  g.runner.tags = 1
  const ice = create(g, 'tithe')
  const op = play(g, 'backroom_machinations', (d) => {
    if (label(d, 'Tithe') !== undefined) {
      assert.equal(g.flags['played:operation'] ?? 0, 0)
      assert.equal(g.runner.tags, 0)
      return label(d, 'Tithe')
    }
  })
  assert.equal(ice.zone, 'installed')
  assert.equal(op.zone, 'scored')
})

test('Focus Group and Big Deal can place counters on an installed Runner card', () => {
  const g = fixture('corp')
  const target = installed(g, 'cleaver')
  create(g, 'sure_gamble')
  g.flags.lastSuccess = 1
  g.corp.credits = 30
  play(g, 'focus_group', (d) => label(d, 'event') ?? label(d, '1') ?? label(d, 'Cleaver'))
  assert.equal(target.counters.advancement, 1)
  play(g, 'big_deal', (d) => label(d, 'Cleaver'))
  assert.equal(target.counters.advancement, 5)
  assert.equal(target.zone, 'installed')
})

test('Spree moves Hush’s suppression to its new host until Hush leaves play', () => {
  const g = fixture()
  const old = installed(g, 'palisade', 'new')
  const next = installed(g, 'palisade', 'new')
  const hush = installed(g, 'hush')
  assert.equal(hush.host, old)
  assert.deepEqual([g.strength(old), g.strength(next)], [2, 4])
  const event = create(g, 'spree')
  event.counters.power = 1
  inRun(g, next.server)
  use(g, event)
  assert.deepEqual([g.strength(old), g.strength(next)], [4, 2])
  advance(g.trash(hush))
  assert.deepEqual([g.strength(old), g.strength(next)], [4, 4])
})

test('Hyoubu receives credit when the Corp reveals an agenda on the Runner’s turn', () => {
  const g = fixture()
  identity(g, 'hyoubu_institute_absolute_clarity')
  create(g, 'offworld_office')
  const before = g.corp.credits
  play(g, 'chrysopoeian_skimming', (d) => label(d, 'Offworld'))
  assert.equal(g.corp.credits, before + 1)
})

test('Beta Build shuffles before an In the Groove draw from installing the chosen program', () => {
  const g = fixture()
  play(g, 'in_the_groove')
  const bottom = create(g, 'sure_gamble', 'deck')
  create(g, 'overclock', 'deck')
  const breaker = create(g, 'cleaver', 'deck')
  // A shuffle of the two remaining cards swaps them.
  g.random = () => 0
  play(g, 'beta_build', (d) => label(d, 'Cleaver') ?? label(d, 'Draw 1'))
  assert.equal(bottom.zone, 'hand')
  assert.equal(g.runner.deck[0], breaker)
})

test('Arissana can delay trashing a breaker until after an Aircheck or Backup Plan follow-up run', () => {
  for (const event of ['aircheck', 'always_have_a_backup_plan']) {
    const g = fixture()
    identity(g, 'arissana_rocha_nahu_street_artist')
    const site = installed(g, 'ablative_barrier', event === 'aircheck' ? 'new' : 'hq').server!
    if (event === 'always_have_a_backup_plan') installed(g, 'kessleroid', site)
    const breaker = create(g, 'cleaver')
    play(g, event, (d) => {
      if (d.prompt === 'Resolve which ability first?') return d.options.findIndex((o) => o.id === event)
      if (g.flags.runs === 2 && d.options.some((o) => o.kind === 'dynamic-ability'))
        return d.options.findIndex((o) => o.kind === 'dynamic-ability')
      return label(d, 'Install a program during')
    })
    assert.equal(g.flags.runs, 2)
    assert.equal(g.flags['success:' + site], 1)
    assert.equal(breaker.zone, 'discard')
    assert.ok(g.project('corp').log.includes('Trashed Cleaver · ' + g.runner.identity.card.title))
  }
})

test('CR 8.5.13d · Trust Operation reveals an agenda without rezzing it', () => {
  const g = fixture('corp')
  identity(g, 'hyoubu_institute_absolute_clarity')
  g.runner.tags = 1
  const agenda = create(g, 'offworld_office')
  g.move(agenda, 'discard')
  const before = g.corp.credits
  const op = play(g, 'trust_operation')
  assert.equal(agenda.zone, 'installed')
  assert.equal(agenda.rezzed, false)
  assert.ok(g.project('runner').log.some((entry) => entry.includes('corp reveals Offworld Office')))
  assert.equal(g.corp.credits, before - op.card.cost! + 1)
})

test('Chain Reaction needs all three central successes and resolves Hostile Architecture before the Corp trashes', () => {
  const g = fixture()
  const hostile = installed(g, 'hostile_architecture', 'new')
  const asset = installed(g, 'nico_campaign', 'new')
  const breaker = installed(g, 'cleaver')
  const survivor = installed(g, 'buzzsaw')
  create(g, 'sure_gamble')
  create(g, 'overclock')
  const event = create(g, 'chain_reaction')
  advance(g.makeRun('hq'))
  advance(g.makeRun('rd'))
  assert.equal(g.canPlay(event), false)
  advance(g.makeRun('archives'))
  assert.ok(g.canPlay(event))
  advance(g.play(event), (d) => {
    if (d.prompt === 'Trash an installed Runner card') {
      assert.deepEqual([hostile.zone, asset.zone], ['discard', 'discard'])
      assert.equal(g.runner.hand.length, 0)
      return label(d, 'Cleaver')
    }
  })
  assert.equal(hostile.marks.trashBatch, asset.marks.trashBatch)
  assert.equal(g.flags.runnerTrash, 2)
  assert.equal(breaker.zone, 'discard')
  assert.equal(breaker.marks.byCorp, 1)
  assert.equal(survivor.zone, 'installed')
})

test('Privileged Access installs on its own tag before the Corp chooses a Reality Plus reward', () => {
  const g = fixture()
  identity(g, 'nbn_reality_plus')
  const resource = create(g, 'daily_casts')
  g.move(resource, 'discard')
  const before = g.corp.credits
  play(g, 'privileged_access', (d) => {
    if (d.prompt === 'Reality Plus') assert.equal(resource.zone, 'installed')
    return label(d, 'Daily Casts')
  })
  assert.equal(g.runner.tags, 1)
  assert.equal(resource.zone, 'installed')
  assert.equal(g.corp.credits, before + 2)
})

test('Mitosis completes both installs before placing the advancement counters', () => {
  const g = fixture('corp')
  const agenda = create(g, 'offworld_office')
  const asset = create(g, 'nico_campaign')
  play(g, 'mitosis', (d) => {
    if (agenda.zone === 'installed' && asset.zone === 'hand') {
      assert.equal(agenda.counters.advancement ?? 0, 0)
      return label(d, 'Nico')
    }
    return label(d, 'Offworld')
  })
  assert.equal(agenda.counters.advancement, 2)
  assert.equal(asset.counters.advancement, 2)
  assert.notEqual(agenda.server, asset.server)
})
