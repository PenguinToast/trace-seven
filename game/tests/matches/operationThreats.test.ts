import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { add, fixture, install, scored } from '../rulings/corpRulingsHelpers.ts'
import { answer, playOperation } from './choices.ts'
import { actions } from './driver.ts'

const types = ['agenda', 'asset', 'event', 'hardware', 'ice', 'identity', 'operation', 'program', 'resource', 'upgrade']

for (const id of ['focus_group', 'standard_procedure', 'touch_ups'])
  test(id + ' resolves each named type against the actual grip', () => {
    for (const type of types) {
      const g = fixture(true)
      for (const p of [...g.runner.hand]) g.move(p, 'deck')
      for (const id of ['sure_gamble', 'sure_gamble', 'akamatsu_mem_chip', 'cleaver', 'daily_casts']) add(g, id)
      const matches = g.runner.hand.filter(p => p.card.type === type).length
      const target = install(g, 'offworld_office', 'new')
      install(g, 'ice_wall', 'rd')
      g.flags.success = 1
      playOperation(g, id)
      if (id === 'touch_ups') answer(g, target)
      answer(g, type)
      if (id === 'focus_group') {
        const n = type === 'event' ? matches : 0
        if (matches) {
          assert.deepEqual(
            actions(g).map(a => a.mode),
            Array.from({ length: matches + 1 }, (_, i) => i),
          )
          answer(g, n)
        }
        if (n) answer(g, target)
        assert.equal(target.counters.advancement || 0, n)
        assert.equal(g.corp.credits, 27 - n)
      } else if (id === 'standard_procedure') assert.equal(g.corp.credits, 30 + 2 * matches)
      else {
        if (matches) {
          const offers = () =>
            actions(g)
              .filter(a => a.mode !== 'decline')
              .map(a => a.id)
          assert.deepEqual(
            offers(),
            g.runner.hand.filter(t => t.card.type === type).map(t => t.id),
          )
          if (type === 'event') {
            answer(g, '#target')
            assert.deepEqual(offers(), ['sure_gamble'])
          }
          answer(g, 'decline')
        }
        assert.equal(g.runner.hand.length, type === 'event' ? 4 : 5)
        assert.equal(target.counters.advancement, 2)
      }
      assert.equal(g.decisionState().choice.choose, 'action')
    }
  })

for (const id of ['ark_lockdown', 'salems_hospitality'])
  test(id + ' removes or trashes every copy of the title named', () => {
    const g = fixture(true)
    const ark = id === 'ark_lockdown'
    const copies = Array.from({ length: 2 }, () => add(g, 'sure_gamble', ark ? 'discard' : 'hand'))
    playOperation(g, id)
    answer(g, 'Sure Gamble')
    for (const card of copies) {
      if (ark) assert.ok(card.marks.removed)
      else assert.equal(card.zone, 'discard')
    }
  })

test('Complete Image repeats after a hit and stops on a miss', () => {
  const g = fixture()
  g.addToScore(add(g, 'send_a_message'), 'runner')
  g.flags.success = 1
  for (const p of [...g.runner.hand]) g.move(p, 'deck')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  playOperation(g, 'complete_image')
  answer(g, 'Sure Gamble', 'Cleaver')
  assert.equal(g.runner.hand.length, 1)
  assert.equal(g.runner.discard.length, 2)
})

test('Game Over can protect one installed copy, trash the rest and exclude icebreakers', () => {
  for (const type of ['event', 'hardware', 'identity', 'resource', 'program']) {
    const g = fixture(true)
    const paid = install(g, 'akamatsu_mem_chip'),
      other = install(g, 'akamatsu_mem_chip')
    const safe = install(g, 'cleaver'),
      leech = install(g, 'leech'),
      resource = install(g, 'daily_casts')
    g.flags.steal = 1
    playOperation(g, 'game_over')
    answer(g, type)
    if (type === 'hardware') {
      assert.ok(actions(g).some(a => a.card === paid.uid))
      answer(g, paid)
    }
    if (type === 'resource' || type === 'program') answer(g, 'decline')
    assert.equal(paid.zone, 'installed')
    assert.equal(safe.zone, 'installed')
    for (const p of [other, leech, resource]) assert.equal(p.zone, p.card.type === type ? 'discard' : 'installed')
    assert.equal(g.runner.credits, type === 'hardware' ? 2 : 5)
    assert.equal(g.corp.badPub, 1)
  }
})

for (const [id, copy, destination] of [
  ['retribution', 'cleaver', 'discard'],
  ['retribution', 'akamatsu_mem_chip', 'discard'],
  ['scapenet', 'akamatsu_mem_chip', 'removed'],
  ['scapenet', 'ghost_runner', 'removed'],
  ['foxfire', 'access_to_globalsec', 'discard'],
  ['foxfire', 'ghost_runner', 'discard'],
  ['power_grid_overload', 'akamatsu_mem_chip', 'discard'],
  ['trojan_horse', 'cleaver', 'discard'],
  ['hunter_seeker', 'cleaver', 'discard'],
  ['observe_and_destroy', 'cleaver', 'discard'],
  ['enforcing_loyalty', 'akamatsu_mem_chip', 'discard'],
  ['best_defense', 'akamatsu_mem_chip', 'discard'],
  ['under_the_bus', 'film_critic', 'discard'],
  ['voter_intimidation', 'film_critic', 'discard'],
  ['hatchet_job', 'cleaver', 'hand'],
  ['hellion_alpha_test', 'daily_casts', 'deck'],
  ['power_shutdown', 'cortez_chip', 'discard'],
  ['power_shutdown', 'cleaver', 'discard'],
  ['power_shutdown', 'akamatsu_mem_chip', 'discard'],
])
  test(id + ' moves only the selected copy of ' + copy, () => {
    const starter = decks['starter-corp']
    const g = new Match('threats', { ...starter, cards: { ...starter.cards, [id]: 1 } }, decks['starter-runner'])
    const keep = install(g, copy),
      target = install(g, copy)
    Object.assign(g.flags, { runs: 1, success: 1, accessed: 1, steal: 1, 'install:resource': 1 })
    g.addToScore(add(g, 'offworld_office'), 'runner')
    g.runner.tags = 2
    playOperation(g, id)
    if (id === 'power_shutdown') {
      const before = g.corp.deck.length
      answer(g, target.card.cost!)
      assert.equal(g.corp.deck.length, before - target.card.cost!)
    }
    if (id === 'voter_intimidation' || g.project(g.actingSeat).traceBid) answer(g, 1, 0)
    answer(g, target)
    assert.equal(keep.zone, 'installed')
    if (destination === 'removed') assert.ok(target.marks.removed)
    else assert.equal(target.zone, destination)
    if (destination === 'deck') assert.equal(g.runner.deck[0], target)
  })

for (const id of [
  'financial_collapse',
  'the_all_seeing_i',
  'threat_assessment',
  'snatch_and_grab',
  'wake_up_call',
  'freelancer',
  'hellion_beta_test',
  'self_growth_program',
])
  test(id + ' resolves a threat to installed resources', () => {
    for (const protect of [false, true]) {
      const g = fixture(true)
      g.runner.credits = 9
      g.runner.tags = 1
      g.corp.badPub = 1
      g.flags.runnerTrash = g.flags.trashedDuringAccess = 1
      const first = install(g, 'film_critic'),
        second = install(g, 'film_critic'),
        third = install(g, 'film_critic')
      playOperation(g, id)
      if (g.project(g.actingSeat).traceBid) answer(g, 0, 0)
      const optional = protect !== (id === 'wake_up_call') ? 'yes' : 'no'
      if (id === 'financial_collapse') {
        answer(g, protect ? second : 'decline')
        assert.equal(g.runner.credits, protect ? 9 : 3)
        assert.equal(second.zone, protect ? 'discard' : 'installed')
      } else if (id === 'the_all_seeing_i') {
        answer(g, optional)
        assert.equal(g.corp.badPub, protect ? 0 : 1)
        assert.equal(g.installed('runner').length, protect ? 3 : 0)
      } else if (id === 'freelancer' || id === 'hellion_beta_test' || id === 'self_growth_program') {
        answer(g, first, protect ? (id === 'freelancer' ? 'decline' : third) : second)
        assert.equal(first.zone, id === 'self_growth_program' ? 'hand' : 'discard')
        assert.equal(second.zone, protect ? 'installed' : first.zone)
      } else {
        answer(g, second, optional)
        assert.equal(first.zone, 'installed')
        assert.equal(second.zone, protect ? 'installed' : id === 'threat_assessment' ? 'deck' : 'discard')
        if (id === 'wake_up_call') assert.equal(g.runner.hand.length, protect ? 1 : 5)
        else assert.equal(g.runner.tags, 1 + (protect ? (id === 'threat_assessment' ? 2 : 1) : 0))
      }
    }
  })

for (const id of ['biased_reporting', 'restoring_face'])
  test(id + ' distinguishes all three kinds of targets', () => {
    const reporting = id === 'biased_reporting'
    for (const i of [0, 1, 2]) {
      const g = fixture(true)
      g.corp.badPub = 2
      const list = reporting
        ? ['daily_casts', 'cleaver', 'akamatsu_mem_chip']
        : ['bernice_mai', 'drago_ivanov', 'charlotte_cacador']
      const targets = list.map(code => install(g, code, 'new'))
      if (reporting && i === 0) targets.push(install(g, 'daily_casts'))
      const target = targets[i]
      playOperation(g, id)
      if (reporting) {
        answer(g, target.card.type)
        assert.ok(actions(g).some(a => a.card === target.uid))
        answer(g, i ? target : 'decline')
        assert.equal(g.corp.credits, i ? 28 : 32)
        assert.equal(g.runner.credits, i ? 6 : 5)
      } else {
        answer(g, target, i)
        assert.equal(g.corp.badPub, 2 - i)
      }
      assert.equal(target.zone, reporting && !i ? 'installed' : 'discard')
      assert.ok(targets.every(p => p === target || p.zone === 'installed'))
    }
  })

for (const [id, sequence, totals] of [
  ['active_policing', ['decline', 'yes'], { credits: 28, next: -2, clicks: 0 }],
  ['active_policing', ['decline', 'no'], { credits: 30, next: -1, clicks: 0 }],
  ['bring_them_home', ['yes'], { credits: 28, grip: 2, clicks: 0 }],
  ['bring_them_home', ['no'], { credits: 30, grip: 3, clicks: 0 }],
  ['oppo_research', ['yes'], { credits: 23, tags: 6, clicks: 0 }],
  ['oppo_research', ['no'], { credits: 28, tags: 4, clicks: 0 }],
  ['sudden_commandment', ['decline', 'yes'], { credits: 26, clicks: 3 }],
  ['sudden_commandment', ['decline', 'no'], { credits: 29, clicks: 2 }],
  ['nonequivalent_exchange', ['yes'], { credits: 35, runnerCredits: 12 }],
  ['nonequivalent_exchange', ['no'], { credits: 33, runnerCredits: 10 }],
  ['o_shortage', ['yes'], { grip: 4, clicks: 2 }],
  ['o_shortage', ['no'], { grip: 5, clicks: 4 }],
  ['riot_suppression', ['yes'], { core: 1, grip: 4 }],
  ['riot_suppression', ['no'], { next: -3, grip: 5 }],
  ['caveat_emptor', ['gain-click'], { credits: 35, next: 1 }],
  ['caveat_emptor', ['lose-click'], { credits: 31, next: -1 }],
  ['bigger_picture', ['tag'], { tags: 3, credits: 30 }],
  ['bigger_picture', ['take', 0], { tags: 2, credits: 30, runnerCredits: 10 }],
  ['cerebral_cast', [1, 0, 'tag'], { grip: 5, tags: 3 }],
  ['bigger_picture', ['take', 1], { tags: 1, runnerCredits: 5 }],
  ['measured_response', ['yes'], { grip: 5, runnerCredits: 2 }],
  ['measured_response', ['no'], { grip: 1, runnerCredits: 10 }],
  ['reverse_infection', ['no'], { credits: 32 }],
  ['cerebral_cast', [1, 0, 'core'], { core: 1, grip: 4, tags: 2 }],
  ['witness_tampering', [2], { badPub: 0 }],
  ['witness_tampering', [0], { badPub: 2 }],
  ['consulting_visit', ['decline'], { credits: 28, clicks: 1 }],
  ['reboot_rate_hike', [2, 'no'], { credits: 30, runnerCredits: 8 }],
] as const)
  test(id + ' settles ' + sequence.join(', '), () => {
    const g = fixture(true)
    g.runner.tags = g.corp.badPub = 2
    g.runner.credits = 10
    scored(g, 'offworld_office')
    scored(g, 'offworld_office')
    g.flags.steal = g.flags.runnerTrash = g.flags.success = 1
    add(g, 'hedge_fund')
    playOperation(g, id)
    if (id === 'bigger_picture' && sequence[0] === 'take') {
      answer(g, 'take')
      assert.equal(g.runner.tags, 2)
      answer(g, ...sequence.slice(1))
    } else answer(g, ...sequence)
    const result: Record<string, number> = {
      credits: g.corp.credits,
      clicks: g.corp.clicks,
      badPub: g.corp.badPub,
      runnerCredits: g.runner.credits,
      tags: g.runner.tags,
      core: g.runner.core,
      grip: g.runner.hand.length,
      next: g.flags.nextClicks,
    }
    for (const [key, expected] of Object.entries(totals)) assert.equal(result[key], expected, key)
  })

test('Bad Times allocates memory loss among available virus, Caïssa and general memory', () => {
  for (const [virus, caissa] of [
    [0, 0],
    [0, 1],
    [0, 2],
    [1, 0],
    [1, 1],
    [2, 0],
  ]) {
    const g = fixture()
    install(g, 'deep_red')
    install(g, 'memstrips')
    g.runner.tags = 1
    playOperation(g, 'bad_times')
    answer(g, 'virus-' + virus + '-caissa-' + caissa)
    assert.equal(g.maxMemory(), 2 + virus + caissa)
  }
})

test('Mindscaping caps damage at three and its other mode returns one selected card', () => {
  for (const damage of [true, false]) {
    const g = fixture()
    g.runner.tags = 5
    const target = add(g, 'offworld_office')
    playOperation(g, 'mindscaping')
    const grip = g.runner.hand.length,
      hq = g.corp.hand.length
    if (damage) answer(g, 'deal-net-damage-per-tag-up-to-3')
    else {
      answer(g, 'gain-4-credits-draw-2-return-1-to-r-d', target)
      assert.equal(g.corp.deck[0], target)
    }
    assert.equal(g.corp.credits, damage ? 28 : 32)
    assert.equal(g.runner.hand.length, grip - (damage ? 3 : 0))
    assert.equal(g.corp.hand.length, hq + (damage ? 0 : 1))
  }
})

test('Scapegoat lets the Runner decide between removing bad publicity and losing an install', () => {
  for (const shuffle of [true, false]) {
    const g = fixture()
    const target = install(g, 'cleaver')
    install(g, 'akamatsu_mem_chip')
    g.corp.badPub = 3
    playOperation(g, 'scapegoat')
    if (shuffle) {
      answer(g, 'shuffle')
      assert.equal(g.corp.badPub, 3)
      answer(g, target)
    } else answer(g, 'publicity')
    assert.equal(target.zone, shuffle ? 'deck' : 'installed')
    assert.equal(g.corp.badPub, shuffle ? 3 : 1)
  }
})

for (const id of ['business_as_usual', 'reverse_infection'])
  test(id + ' removes counters first', () => {
    const g = fixture(),
      t = install(g, 'leech')
    install(g, 'ice_wall', 'hq')
    t.counters.virus = 4
    const top = g.runner.deck[0]
    playOperation(g, id)
    answer(g, id === 'reverse_infection' ? 'yes' : 'remove-virus')
    assert.ok(!t.counters.virus)
    assert.equal(top.zone, id === 'reverse_infection' ? 'discard' : 'deck')
  })
