import { interfaceReason } from '../../engine/breakRequirements.ts'
import { validate } from '../../catalog.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import {
  add,
  activate,
  exercise,
  fixture,
  identity,
  install,
  pass,
  pick,
  run,
  start,
  step,
  use,
} from './corpRulingsHelpers.ts'

function runner() {
  const g = fixture()
  g.serial = 7
  g.active = 'runner'
  g.runner.hand = []
  g.runner.credits = 30
  g.runner.clicks = 4
  g.corp.credits = 30
  g.corp.hand = []
  g.corp.deck = []
  for (let i = 0; i < 10; i++) add(g, 'hedge_fund', 'deck')
  identity(g, 'iain_stirling_retired_spook')
  return g
}
function yes(d: Decision) {
  const i = d.options.findIndex(a => a.answer)
  return i >= 0 ? i : pass(d)
}

test('NRDB 1 564 · Forged Activation Orders pays full cost without a rez window for Akitaro Watanabe', () => {
  const g = runner(),
    ice = install(g, 'wall_of_static', 'rd'),
    a = install(g, 'akitaro_watanabe', 'rd')
  exercise(g.play(add(g, 'forged_activation_orders')), d => {
    assert.ok(!d.options.some(o => o.card === a.uid))
    return yes(d)
  })
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 30 - ice.card.cost!)
})

test('NRDB 5 · Aesop’s single start trigger sells only one of two hardware cards', () => {
  const g = runner()
  install(g, 'aesops_pawnshop')
  const a = install(g, 'akamatsu_mem_chip'),
    b = install(g, 'akamatsu_mem_chip')
  exercise(g.emit('turnStart'), d => pick(d, a, b))
  assert.equal(g.runner.credits, 33)
  assert.equal(a.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('NRDB 10 471 · Security Testing must survive to replace the breach, and leaves Docklands Pass available', () => {
  for (const trash of [false, true]) {
    const g = runner(),
      p = install(g, 'security_testing')
    install(g, 'docklands_pass')
    exercise(g.emit('turnStart'), d => pick(d, 'HQ'))
    add(g, 'project_atlas')
    add(g, 'project_atlas')
    exercise(g.makeRun('hq'), d => {
      if (trash && p.zone === 'installed' && g.run && !g.run.successful) exercise(g.trash(p))
      return pass(d)
    })
    if (!trash) {
      assert.equal(g.runner.points, 0)
      exercise(g.makeRun('hq'), pass)
    }
    assert.equal(g.runner.points, 4)
    assert.equal(g.runner.credits, trash ? 30 : 32)
  }
})

test('NRDB 28 · Four meat damage flatlines three copies of I’ve Had Worse before drawing', () => {
  const g = runner()
  for (let i = 0; i < 3; i++) add(g, 'ive_had_worse')
  const size = g.runner.deck.length
  assert.throws(() => exercise(g.damage(4, 'meat'), pass))
  assert.equal(g.winCondition, 'flatline')
  assert.equal(g.runner.deck.length, size)
})

test('NRDB 29 · At six bad publicity the Corp discards the entire HQ and stays alive', () => {
  const g = fixture()
  start(g)
  exercise(g.play(add(g, 'itinerant_protesters')))
  g.corp.badPub = 6
  assert.equal(g.handSize('corp'), -1)
  g.corp.clicks = 1
  step(g, 'credit')
  step(g, 'end-turn')
  for (let i = 0; i < 20 && g.active === 'corp'; i++) {
    const view = g.project(g.actingSeat)
    g.apply(view.side, view.actions[0].key)
  }
  assert.equal(g.active, 'runner')
  assert.equal(g.corp.hand.length, 0)
  assert.equal(g.winner, undefined)
})

test('NRDB 31 · Enhanced Vision reveals a random HQ card but does not keep it visible during the breach', () => {
  const g = runner()
  install(g, 'enhanced_vision')
  const a = add(g, 'hedge_fund'),
    b = add(g, 'pad_campaign')
  let accessed = false
  exercise(g.makeRun('hq'), d => {
    if (d.phase === 'access') {
      accessed = true
      assert.equal(g.project('runner').corp.hand.filter(p => p.id).length, 1)
    }
    return pass(d)
  })
  const view = g.project('runner')
  assert.ok(view.events?.some(e => e.kind === 'reveal' && e.ids?.some(id => id === a.id || id === b.id)))
  assert.ok(accessed)
})

test('NRDB 35 252 · Only the icebreakers installed at run start get +2 despite later grip or rig changes', () => {
  for (const event of ['pushing_the_envelope', 'lean_and_mean'])
    for (const qualifies of [true, false]) {
      const g = runner(),
        b = install(g, 'corroder')
      install(g, 'mimic')
      install(g, 'yog_0')
      install(g, 'akamatsu_mem_chip')
      const late = add(g, 'paperclip', 'discard')
      const extra = qualifies ? undefined : install(g, 'datasucker')
      for (let i = 0; i < (qualifies ? 2 : 3); i++) add(g, 'sure_gamble')
      let checked = false
      exercise(g.play(add(g, event)), d => {
        if (!checked && g.run) {
          checked = true
          if (extra) {
            exercise(g.trash(extra))
            g.move(g.runner.hand[0], 'discard')
          } else add(g, 'sure_gamble')
          assert.equal(g.strength(b), qualifies ? 4 : 2)
          exercise(g.install(late, undefined, Infinity), pass)
          assert.equal(g.strength(late), late.card.strength)
          assert.equal(g.strength(b), qualifies ? 4 : 2)
        }
        return pass(d)
      })
      assert.ok(checked)
      assert.equal(g.strength(b), 2)
    }
})

test('NRDB 37 · Bio-Modeled Network leaves one net damage which Net Shield prevents', () => {
  const g = runner(),
    bio = install(g, 'bio_modeled_network'),
    shield = install(g, 'net_shield')
  exercise(g.damage(4, 'net'), d => pick(d, bio, shield))
  assert.equal(bio.zone, 'discard')
  assert.equal(shield.zone, 'installed')
  assert.equal(g.runner.credits, 29)
  assert.equal(g.winner, undefined)
})

test('NRDB 44 · Counter Surveillance accesses nothing if unable to pay or after Eater; Eater still requires payment', () => {
  for (const eater of [false, true]) {
    const g = runner(),
      p = install(g, 'counter_surveillance')
    add(g, 'project_atlas', 'deck')
    if (eater) {
      install(g, 'eater')
      activate(g, install(g, 'ice_wall', 'rd'))
    }
    g.runner.credits = eater ? 3 : 1
    g.runner.tags = 2
    use(g, p, d => {
      assert.notEqual(d.phase, 'access')
      if (d.options.some(o => /Fully break/.test(o.label))) return pick(d, /Fully break/)
      return d.phase === 'choice' ? pick(d, 'R&D', '2') : pass(d)
    })
    assert.equal(g.flags['success:rd'], 1)
    assert.equal(g.runner.credits, eater ? 0 : 1)
  }
})

test('NRDB 45 · Möbius pays immediately on the second success before the second access', () => {
  const g = runner(),
    p = add(g, 'mobius'),
    cash: number[] = []
  exercise(g.play(p), d => {
    if (d.phase === 'access') cash.push(g.runner.credits)
    return yes(d)
  })
  assert.deepEqual(cash, [30 - p.card.cost!, 34 - p.card.cost!])
})

test('NRDB 46 · System Seizure retains pumps for one run and preserves longer LLDS boosts', () => {
  const g = runner(),
    b = install(g, 'corroder')
  exercise(g.play(add(g, 'system_seizure')))
  install(g, 'llds_processor')
  run(g)
  const t = install(g, 'gordian_blade')
  g.boost(b, 1)
  g.boost(t, 2)
  g.run!.boosts = {}
  assert.equal(g.strength(b), 2)
  assert.equal(g.strength(t), 5)
  g.run = undefined
  assert.equal(g.strength(t), 3)
  run(g)
  g.boost(b, 1)
  g.run!.boosts = {}
  assert.equal(g.strength(b), 2)
  g.run = undefined
  g.serial++
  assert.equal(g.strength(t), 2)
  g.boost(t, 1)
  assert.equal(g.strength(t), 2)
})

test('NRDB 57 · Hernando charges for printed subroutines, excluding dynamic and encounter subroutines', () => {
  const g = runner()
  install(g, 'hernando_cortez')
  activate(g, install(g, 'pad_campaign', 'new'))
  for (const id of ['next_silver', 'ashigaru', 'tour_guide', 'komainu', 'ice_wall']) {
    add(g, 'hedge_fund')
    add(g, 'sure_gamble')
    const ice = install(g, id, 'rd')
    g.corp.credits = 30
    exercise(g.rez(ice))
    assert.equal(g.corp.credits, 30 - ice.card.cost! - Number(id === 'ice_wall'), id)
  }
})

test('NRDB 59 · Deuces Wild chooses distinct modes sequentially and runs without a valid expose target', () => {
  const g = runner(),
    p = add(g, 'deuces_wild')
  const live = fixture()
  live.active = 'runner'
  const card = add(live, p.id)
  install(live, 'always_be_running')
  start(live)
  assert.ok(!live.project('runner').actions.some(a => a.card === card.uid))
  exercise(g.play(p), d => {
    if (d.options.some(o => /Draw 2/.test(o.label))) return pick(d, /Draw 2/)
    if (d.options.some(o => /Expose/.test(o.label))) assert.equal(g.runner.hand.length, 2)
    return d.phase === 'choice' ? pick(d, /Expose/, 'HQ') : pass(d)
  })
  assert.equal(g.flags['success:hq'], 1)
})

test('NRDB 72 · Credit Crash reveals a non-agenda from R&D to the Corp, then offers normal trash if protected', () => {
  const g = runner(),
    p = add(g, 'credit_crash'),
    t = add(g, 'pad_campaign', 'deck')
  exercise(g.play(p), d =>
    d.side === 'corp' ? yes(d) : d.phase === 'choice' ? pick(d, 'R&D') : d.phase === 'access' ? pick(d, /Trash/) : pass(d),
  )
  assert.ok(g.project('corp').events?.some(e => e.kind === 'reveal' && e.ids?.includes(t.id)))
  assert.equal(g.corp.credits, 30 - t.card.cost!)
  assert.equal(g.runner.credits, 30 - p.card.cost! - t.card.trash!)
  assert.equal(t.zone, 'discard')
})

test('NRDB 73 · Rumor Mill suppresses unique abilities in R&D and before rez without evicting hosted assets', () => {
  const g = runner(),
    plaza = install(g, 'worlds_plaza', 'new')
  activate(g, plaza)
  const pad = add(g, 'pad_campaign')
  g.corp.clicks = 3
  use(g, plaza, d => pick(d, pad))
  assert.equal(pad.host, plaza)
  const salem = install(g, 'ibrahim_salem', 'new')
  exercise(g.play(add(g, 'rumor_mill')))
  exercise(g.rez(salem))
  assert.ok(salem.rezzed)
  assert.equal(pad.host, plaza)
  const haas = add(g, 'director_haas', 'deck')
  exercise(g.makeRun('rd'), d => (d.phase === 'access' ? pick(d, /Trash/) : pass(d)))
  assert.equal(haas.zone, 'discard')
  assert.equal(g.runner.points, 0)
})

test('NRDB 77 · A new remote cannot cash out a contract on a deleted remote', () => {
  const g = runner(),
    pad = install(g, 'pad_campaign', 'new'),
    p = add(g, 'temujin_contract')
  exercise(g.install(p), d => d.options.length - 1)
  exercise(g.makeRun(pad.server!), d => (d.phase === 'access' ? pick(d, /Trash/) : pass(d)))
  assert.equal(p.counters.credit, 16)
  const other = install(g, 'pad_campaign', 'new')
  exercise(g.makeRun(other.server!), pass)
  assert.equal(p.counters.credit, 16)
  assert.equal(p.zone, 'installed')
})

test('NRDB 54 · Temple clicks are available for actions after the start window, never during discard', () => {
  for (const early of [true, false]) {
    const g = runner(),
      p = install(g, 'temple_of_the_liberated_mind')
    p.counters.power = 1
    g.runner.clicks = 0
    const flow = early ? g.beginTurn('runner', g.runner) : g.endTurn('runner', g.runner)
    exercise(flow, d => {
      assert.ok(!d.options.some(o => o.kind === 'run'))
      const i = d.options.findIndex(o => o.kind === 'ability' && o.card === p.uid)
      return i >= 0 ? i : pass(d)
    })
    assert.equal(p.counters.power, 0)
    if (early) assert.equal(g.runner.clicks, 5)
    else {
      exercise(g.beginTurn('runner', g.runner), pass)
      assert.equal(g.runner.clicks, 4)
    }
  }
})

test('NRDB 79 · Data Breach and Doppelgänger allow both orders of additional runs', () => {
  for (const first of ['rd', 'hq']) {
    const g = runner(),
      p = install(g, 'doppelganger'),
      e = add(g, 'data_breach')
    const runs: string[] = []
    const seen = new Set()
    exercise(g.play(e), d => {
      if (g.run && !seen.has(g.run)) {
        seen.add(g.run)
        runs.push(g.run.server)
      }
      if (d.options.some(o => o.card === e.uid) && d.options.some(o => o.card === p.uid))
        return pick(d, first === 'rd' ? e : p)
      return d.options.some(o => o.label === 'HQ') ? pick(d, 'HQ') : yes(d)
    })
    assert.deepEqual(runs, ['rd', first, first === 'rd' ? 'hq' : 'rd'])
  }
})

test('NRDB 80 · Beth reads the pool at turn start before Corporate Sales Team pays out', () => {
  const g = runner()
  install(g, 'beth_kilrain_chang')
  const sales = add(g, 'corporate_sales_team')
  g.addToScore(sales, 'corp')
  sales.counters.credit = 10
  g.corp.credits = 9
  exercise(g.emit('turnStart'), pass)
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.credits, 31)
  assert.equal(g.corp.credits, 10)
})

test('NRDB 91 · Net Mercur credits survive pool losses and can still pay an install cost', () => {
  const g = runner(),
    net = install(g, 'net_mercur')
  net.counters.credit = 2
  g.gain('runner', -30)
  assert.equal(net.counters.credit, 2)
  exercise(g.install(add(g, 'corroder')), pass)
  assert.equal(g.runner.credits, 0)
  assert.equal(net.counters.credit, 0)
})

test('NRDB 92 · Adam hides the opening hand but reveals subsequent draws with Find the Truth', () => {
  const g = fixture()
  identity(g, 'adam_compulsive_hacker')
  step(g, 'keep')
  step(g, 'keep')
  const skip = g.project('runner').actions.find(a => a.label.includes('Always Be Running'))
  assert.ok(skip)
  g.apply('runner', skip.key)
  assert.ok(g.rig.some(p => p.id === 'find_the_truth'))
  const reveals = () => g.project('corp').events?.filter(e => e.kind === 'reveal' && e.side === 'runner') ?? []
  assert.equal(reveals().length, 0)
  exercise(g.draw('runner', 1))
  assert.equal(reveals().length, 1)
})

test('NRDB 101 · En Passant trashes ice passed rezzed then derezzed by Emergency Shutdown', () => {
  const g = runner()
  install(g, 'corroder')
  const ep = add(g, 'en_passant'),
    wall = install(g, 'ice_wall', 'hq')
  activate(g, wall)
  exercise(g.makeRun('hq'), d => (d.options.some(o => /Fully break/.test(o.label)) ? pick(d, /Fully break/) : pass(d)))
  assert.ok(wall.rezzed)
  exercise(g.play(add(g, 'emergency_shutdown')))
  exercise(g.play(ep))
  assert.equal(wall.zone, 'discard')
})

test('NRDB 102 · Paige Piper shuffles and ends Frantic Coding’s ability to track the remainder', () => {
  const g = runner()
  install(g, 'paige_piper')
  g.flags['install:resource'] = 0
  const other = add(g, 'corroder', 'deck'),
    b = add(g, other.id, 'deck')
  const n = g.runner.deck.length
  exercise(g.play(add(g, 'frantic_coding')), d => pick(d, b, /Move 1/))
  assert.equal(b.zone, 'installed')
  assert.equal(other.zone, 'discard')
  assert.equal(g.runner.deck.length, n - 2)
})

test('NRDB 105 · Joshua B. tags an untagged Runner too late for Citadel Sanctuary', () => {
  const g = runner()
  install(g, 'joshua_b')
  install(g, 'citadel_sanctuary')
  exercise(g.emit('turnStart'), yes)
  assert.equal(g.runner.clicks, 5)
  exercise(g.emit('turnEnd'), pass)
  assert.equal(g.runner.tags, 1)
})

test('NRDB 110 · On the Lam is a hosted condition and its trash gives no Wasteland income', () => {
  const g = runner(),
    w = install(g, 'wasteland'),
    p = add(g, 'on_the_lam')
  exercise(g.play(p), d => pick(d, w))
  const before = g.runner.credits
  exercise(g.tag(3), () => 3)
  assert.equal(p.zone, 'discard')
  assert.equal(g.runner.tags, 0)
  assert.equal(g.runner.credits, before)
  const event = add(g, 'on_the_lam', 'deck')
  const host = install(g, 'street_peddler')
  assert.equal(event.host, host)
  assert.ok(!g.canInstall(event, 1))
})

test('NRDB 111 · Spending a Cloak credit counts as using that program during Cold Read', () => {
  const g = runner(),
    c = install(g, 'cloak'),
    b = install(g, 'corroder')
  let spent = false
  exercise(g.play(add(g, 'cold_read')), d => {
    if (!spent && g.run) {
      spent = true
      exercise(g.fund('runner', 5, { target: b, purpose: 'stealth' }), pass)
      assert.equal(c.counters.credit, 0)
    }
    return pass(d)
  })
  assert.equal(c.zone, 'discard')
  assert.equal(b.zone, 'installed')
})

test('NRDB 115 · Aaron Marrón resolves as much as possible after spending a power counter', () => {
  for (const tags of [0, 1])
    for (const empty of [true, false]) {
      const g = runner(),
        p = install(g, 'aaron_marron')
      p.counters.power = 1
      g.runner.tags = tags
      if (empty) g.runner.deck = []
      use(g, p)
      assert.equal(g.runner.hand.length, empty ? 0 : 1)
      assert.equal(g.runner.tags, 0)
      assert.equal(p.counters.power, 0)
    }
})

test('NRDB 116 · Two Encores queue two extra turns', () => {
  const g = runner()
  for (const server of ['rd', 'hq', 'archives']) exercise(g.makeRun(server), pass)
  for (let i = 0; i < 2; i++) {
    const p = add(g, 'encore')
    assert.ok(g.canPlay(p))
    exercise(g.play(p))
    assert.ok(p.marks.removed)
  }
  for (let i = 2; i > 0; i--) {
    assert.equal(g.flags.additionalRunnerTurns, i)
    exercise(g.endTurn('runner', g.runner), pass)
    exercise(g.beginTurn('runner', g.runner), pass)
  }
  assert.ok(!g.flags.additionalRunnerTurns)
})

test('NRDB 117 127 · Only Ashes already in the heap trigger. Neither run spends the first action', () => {
  const g = runner(),
    a = add(g, 'out_of_the_ashes', 'discard'),
    b = add(g, a.id, 'discard')
  const c = add(g, a.id),
    peace = add(g, 'peace_in_our_time')
  exercise(g.emit('turnStart'), d => {
    if (g.run && c.zone === 'hand') exercise(g.trash(c))
    return yes(d)
  })
  assert.equal(g.flags.success, 2)
  assert.ok(a.marks.removed && b.marks.removed)
  assert.equal(c.zone, 'discard')
  assert.ok(g.canPlay(peace))
})

test('NRDB 123 125 127 · The printed six-copy limit overrides ordinary three-copy limits', () => {
  for (const id of ['exclusive_party', 'fear_the_masses', 'out_of_the_ashes']) {
    const errors = (n: number) =>
      validate({
        name: 'six',
        identity: 'iain_stirling_retired_spook',
        format: 'unlimited',
        side: 'runner',
        cards: { [id]: n },
      })
    assert.ok(!errors(6).some(e => e.includes('quantity')))
    assert.ok(errors(7).some(e => e.includes('1 to 6')))
  }
})

test('NRDB 1079 · Fear the Masses reveals copies only after success and mills one plus the number shown', () => {
  const g = runner(),
    e = add(g, 'fear_the_masses'),
    copy = add(g, e.id)
  exercise(g.play(e), d => {
    if (!d.options.some(o => o.card === copy.uid)) return pass(d)
    assert.ok(g.run?.successful)
    return pick(d, copy)
  })
  assert.equal(g.corp.discard.length, 2)
  assert.equal(copy.zone, 'hand')
})

test('NRDB 586 · The Runner can inspect R&D before choosing cards for Steve Cambridge', () => {
  const g = runner(),
    steve = identity(g, 'steve_cambridge_master_grifter'),
    p = install(g, 'find_the_truth')
  const a = add(g, 'sure_gamble', 'discard'),
    b = add(g, 'corroder', 'discard')
  let ordered = false
  exercise(g.makeRun('hq'), d => {
    if (d.options.some(o => o.card === p.uid) && d.options.some(o => o.card === steve.uid)) {
      ordered = true
      return pick(d, p)
    }
    if (d.options.some(o => o.card === a.uid || o.card === b.uid)) return pick(d, a, b)
    return yes(d)
  })
  assert.ok(ordered)
  assert.equal(b.zone, 'hand')
})

test('NRDB 140 · Run Amok can trash ice rezzed then derezzed on that run', () => {
  const g = runner(),
    ice = install(g, 'ice_wall', 'hq'),
    e = add(g, 'run_amok')
  let rezzed = false
  exercise(g.play(e), d => {
    if (!rezzed && g.run) {
      rezzed = true
      activate(g, ice)
      g.turnFace(ice, false)
      ice.rezzed = false
    }
    if (g.run && !g.run.successful) assert.equal(ice.zone, 'installed')
    return d.phase === 'choice' ? pick(d, 'HQ', ice) : pass(d)
  })
  assert.equal(ice.zone, 'discard')
})

test('NRDB 141 · Street Magic sets the whole order before any subroutine resolves', () => {
  const g = runner()
  install(g, 'street_magic')
  activate(g, install(g, 'ichi_1_0', 'hq'))
  let ordered = 0
  add(g, 'sure_gamble')
  exercise(g.makeRun('hq'), d => {
    if (d.prompt === 'Choose a subroutine') {
      ordered++
      assert.ok(g.run!.subs.every(s => !s.fired))
      assert.equal(d.options.length, 4 - ordered)
      return 0
    }
    return pass(d)
  })
  assert.equal(ordered, 2)
})

test('NRDB 142 · High-Stakes Job waits until the successful run ends to pay', () => {
  const g = runner(),
    e = add(g, 'high_stakes_job')
  install(g, 'ice_wall', 'rd')
  let accessed = false
  exercise(g.play(e), d => {
    if (d.phase === 'access') {
      accessed = true
      assert.equal(g.runner.credits, 30 - e.card.cost!)
    }
    return pass(d)
  })
  assert.ok(accessed)
  assert.equal(g.runner.credits, 42 - e.card.cost!)
})

test('NRDB 146 147 · Artist Colony excludes events and Chatterjee installs even without counters', () => {
  const g = runner(),
    p = install(g, 'artist_colony')
  g.addToScore(add(g, 'hostile_takeover'), 'runner')
  const e = add(g, 'sure_gamble', 'deck'),
    u = add(g, 'chatterjee_university', 'deck')
  use(g, p, d => {
    assert.ok(!d.options.some(o => o.card === e.uid))
    return pick(d, u)
  })
  for (const counters of [0, 1]) {
    if (counters) use(g, u)
    const t = add(g, 'corroder'),
      credits = g.runner.credits
    use(g, u, pass, 1)
    assert.equal(t.zone, 'installed')
    assert.equal(credits - g.runner.credits, 2 - counters)
    assert.equal(u.counters.power || 0, 0)
  }
})

test('NRDB 151 · Exposé cannot remove virtual bad publicity to protect resources from The All-Seeing I', () => {
  const g = runner(),
    scandal = add(g, 'corporate_scandal')
  exercise(g.play(scandal))
  g.corp.badPub = 2
  const expose = install(g, 'expose', 'new')
  activate(g, expose)
  expose.counters.advancement = 2
  use(g, expose)
  assert.equal(g.corp.badPub, 0)
  assert.ok(g.canPlay(add(g, 'blackmail')))
  g.runner.tags = 1
  const p = install(g, 'scrubber')
  exercise(g.play(add(g, 'the_all_seeing_i')), yes)
  assert.equal(p.zone, 'discard')
  exercise(g.trash(scandal))
  assert.ok(!g.canPlay(add(g, 'blackmail')))
})

test('NRDB 162 · Graffiti reduces the modified value by one and always replaces the Archives breach', () => {
  for (const [id, points] of [
    ['project_beale', 2],
    ['astroscript_pilot_program', 1],
    [undefined, 0],
  ] as const) {
    const g = runner(),
      e = add(g, 'political_graffiti')
    if (id) {
      const t = add(g, id)
      g.addToScore(t, 'corp')
      t.counters.agenda = 1
    }
    const other = add(g, 'project_atlas', 'discard')
    exercise(g.play(e), pass)
    assert.equal(g.corp.points, points)
    assert.equal(other.zone, 'discard')
    assert.equal(e.zone, id ? 'hosted' : 'discard')
  }
})

test('NRDB 163 · Political Operative uses a modified trash cost but cannot spend Scrubber credits', () => {
  const g = runner(),
    scrubber = install(g, 'scrubber')
  g.flags['success:hq'] = 1
  add(g, 'sure_gamble')
  install(g, 'skulljack')
  const p = install(g, 'political_operative'),
    asset = install(g, 'pad_campaign', 'new')
  activate(g, asset)
  g.runner.credits = 3
  use(g, p, pass)
  assert.equal(asset.zone, 'discard')
  assert.equal(g.runner.credits, 0)
  assert.equal(scrubber.counters.credit, 2)
})

test('NRDB 167 · Freedom Through Equality stays in the score area when another current enters play', () => {
  const g = runner(),
    e = add(g, 'freedom_through_equality')
  exercise(g.play(e))
  exercise(g.access(add(g, 'hostile_takeover')))
  exercise(g.play(add(g, 'corporate_scandal')))
  assert.ok(g.runner.scored.includes(e))
  assert.equal(g.runner.points, 2)
})

test('NRDB 168 · Councilman pays the modified cost and trashes as a cost, with active player priority', () => {
  for (const active of ['runner', 'corp'] as const) {
    const g = runner()
    g.active = active
    const grid = install(g, 'breaker_bay_grid', 'new')
    activate(g, grid)
    const p = install(g, 'councilman'),
      guard = install(g, 'fall_guy')
    const lakshmi = install(g, 'lakshmi_smartfabrics', grid.server)
    exercise(g.rez(lakshmi), yes)
    assert.equal(lakshmi.counters.power || 0, active === 'corp' ? 1 : 0)
    assert.equal(p.zone, 'discard')
    assert.equal(guard.zone, 'installed')
    assert.ok(!lakshmi.rezzed)
    assert.equal(g.runner.credits, 30)
  }
})

test('NRDB 172 · Each Slums can remove a later access without triggering Hostile Infrastructure', () => {
  const g = runner()
  install(g, 'salsette_slums')
  install(g, 'salsette_slums')
  activate(g, install(g, 'hostile_infrastructure', 'new'))
  add(g, 'sure_gamble')
  exercise(g.access(add(g, 'pad_campaign', 'deck')), d => pick(d, /Trash/))
  assert.equal(g.runner.hand.length, 0)
  for (let i = 0; i < 2; i++) {
    const p = add(g, 'pad_campaign', 'deck')
    exercise(g.access(p), d => pick(d, /Remove from game/))
    assert.ok(p.marks.removed)
  }
  exercise(g.access(add(g, 'pad_campaign', 'deck')), d => {
    assert.ok(!d.options.some(o => /Remove from game/.test(o.label)))
    return pass(d)
  })
  assert.equal(g.winner, undefined)
})

test('NRDB 174 · Patron still replaces the breach if the stack is empty', () => {
  const g = runner()
  install(g, 'patron')
  exercise(g.emit('turnStart'), d => pick(d, 'HQ'))
  g.runner.deck = []
  add(g, 'project_atlas')
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.points, 0)
  assert.equal(g.runner.hand.length, 0)
  exercise(g.makeRun('hq'), pass)
  assert.equal(g.runner.points, 2)
})

test('NRDB 176 · Replicator supplies both copies for Bazaar after the original install', () => {
  const g = runner()
  install(g, 'bazaar')
  const rep = install(g, 'replicator')
  const a = add(g, 'akamatsu_mem_chip'),
    b = add(g, a.id, 'deck'),
    c = add(g, a.id, 'deck')
  exercise(g.install(a), d => (d.options.some(o => [b, c, rep].some(p => p.uid === o.card)) ? pick(d, rep, b, c) : yes(d)))
  assert.ok([a, b, c].every(t => t.zone === 'installed'))
  assert.equal(g.runner.credits, 30 - 3 * a.card.cost!)
})

test('NRDB 180 1082 · Noble Path protects against Checkpoint on success but not damage after the run', () => {
  for (const drt of [false, true]) {
    const g = runner()
    activate(g, install(g, 'checkpoint', 'hq'))
    if (drt) activate(g, install(g, 'dedicated_response_team', 'new'))
    g.runner.tags = 1
    const e = add(g, 'the_noble_path')
    assert.ok(g.canPlay(e))
    const doRun = () => exercise(g.play(e), d => (d.phase === 'choice' ? pick(d, 'HQ') : pass(d)))
    if (drt) assert.throws(doRun, () => g.winCondition === 'flatline')
    else doRun()
    assert.equal(g.flags.success, 1)
  }
})

test('NRDB 181 · Emptied Mind checks after the earlier Out of the Ashes run empties the grip', () => {
  const g = runner(),
    ash = add(g, 'out_of_the_ashes', 'discard')
  install(g, 'emptied_mind')
  const card = add(g, 'sure_gamble')
  exercise(g.emit('turnStart'), d => {
    if (g.run && card.zone === 'hand') exercise(g.trash(card))
    return d.options.some(o => o.card === ash.uid) ? pick(d, ash) : yes(d)
  })
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.clicks, 5)
})

test('NRDB 182 · Sifting needs two nonempty piles and excludes new arrivals in HQ', () => {
  for (const single of [true, false]) {
    const g = runner(),
      a = add(g, 'project_atlas')
    const b = single ? undefined : add(g, 'hostile_takeover')
    if (!single) add(g, 'hedge_fund')
    let seen = false
    exercise(g.play(add(g, 'information_sifting')), d => {
      if (d.options.some(o => o.card === a.uid)) {
        assert.ok(!d.options.some(o => o.mode === 'decline'))
        return pick(d, a)
      }
      if (b && d.options.some(o => o.card === b.uid)) return pick(d, b)
      if (d.options.some(o => /Pile 1/.test(o.label))) {
        assert.ok(d.options.some(o => /Shuffle/.test(o.label)))
        return pick(d, /Pile 1/)
      }
      if (d.phase === 'access' && !seen) {
        seen = true
        add(g, 'project_atlas')
      }
      return pass(d)
    })
    assert.equal(g.runner.points, single ? 0 : 3)
    assert.equal(g.corp.hand.length, single ? 1 : 2)
  }
})

test('NRDB 183 · The Corp can cancel Chela before a potential Runner victory', () => {
  const g = runner(),
    p = install(g, 'liberated_chela'),
    fan = install(g, 'fan_site')
  const atlas = add(g, 'project_atlas')
  g.addToScore(atlas, 'corp')
  g.addToScore(fan, 'runner', 0)
  g.runner.extraPoints = 5
  g.runner.clicks = 5
  use(g, p, d => pick(d, atlas, fan))
  g.check()
  assert.ok(p.marks.removed)
  assert.equal(g.runner.points, 5)
  assert.equal(g.corp.points, 0)
  assert.equal(g.winner, undefined)
})

test('NRDB 184 · Rebirth excludes draft-only Criminal identities', () => {
  const g = runner()
  identity(g, 'andromeda_dispossessed_ristie')
  exercise(g.play(add(g, 'rebirth')), d => {
    assert.ok(!d.options.some(o => o.label.includes('Boris')))
    return pick(d, /Gabriel/)
  })
  assert.equal(g.runner.identity.id, 'gabriel_santiago_consummate_professional')
  for (const id of ['adam_compulsive_hacker', 'apex_invasive_predator', 'sunny_lebeau_security_specialist']) {
    identity(g, id)
    const e = add(g, 'rebirth')
    assert.ok(g.canPlay(e))
    exercise(g.play(e))
    assert.ok(e.marks.removed)
    assert.equal(g.runner.identity.id, id)
  }
})

test('NRDB 185 · A simultaneous conditional interrupt can prevent damage before Guru Davinder', () => {
  for (const net of [true, false]) {
    const g = runner(),
      guru = install(g, 'guru_davinder'),
      shield = install(g, net ? 'net_shield' : 'muresh_bodysuit')
    exercise(g.damage(1, net ? 'net' : 'meat'), d =>
      d.options.some(o => o.card === shield.uid) ? pick(d, shield) : yes(d),
    )
    assert.equal(guru.zone, 'installed')
    assert.equal(g.runner.credits, net ? 29 : 30)
  }
})

test('NRDB 186 321 · Each use of The Turning Wheel boosts only the chosen central', () => {
  const g = runner(),
    w = install(g, 'the_turning_wheel')
  run(g)
  w.counters.power = 4
  use(g, w, d => pick(d, 'HQ'))
  assert.equal(g.run!.flags['access:hq'], 1)
  assert.ok(!g.run!.flags['access:rd'])
  use(g, w, d => pick(d, 'R&D'))
  exercise(g.breach('rd'), pass)
  assert.equal(g.run!.accessed, 2)
})

test('NRDB 1083 · A Turning Wheel activation during Archangel cannot enlarge a breach already underway', () => {
  const g = runner(),
    w = install(g, 'the_turning_wheel')
  w.counters.power = 2
  const t = add(g, 'project_atlas', 'deck')
  add(g, 'archangel', 'deck')
  let used = false
  exercise(g.makeRun('rd'), d => {
    if (g.run?.phase === 'encounter-ice' && !used) {
      used = true
      use(g, w, d => pick(d, 'R&D'))
    }
    return d.side === 'corp' ? yes(d) : pass(d)
  })
  assert.ok(used)
  assert.equal(t.zone, 'deck')
  assert.equal(g.runner.points, 0)
})

test('NRDB 189 · Black File bars a simultaneous Corp point victory', () => {
  const g = runner()
  install(g, 'the_black_file')
  g.corp.extraPoints = g.runner.extraPoints = 7
  assert.throws(
    () => g.check(),
    () => g.winner === 'runner' && g.winCondition === 'points',
  )
})

test('NRDB 190 · Price of Freedom prevents advancing but allows counters from a card effect', () => {
  const g = runner()
  install(g, 'tech_trader')
  exercise(g.play(add(g, 'the_price_of_freedom')), pass)
  g.active = 'corp'
  exercise(g.beginTurn('corp', g.corp), pass)
  const t = install(g, 'project_atlas', 'new')
  assert.ok(g.flags.cannotAdvance)
  g.placeAdvancement(t, 1, add(g, 'shipment_from_sansan'))
  assert.equal(t.counters.advancement, 1)
})

test('NRDB 201 · Spear Phishing bypasses the inner ice again when The Twins repeats the encounter', () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'hq'),
    copy = add(g, t.id)
  activate(g, t)
  activate(g, install(g, 'the_twins', 'hq'))
  exercise(g.play(add(g, 'spear_phishing')), d => (d.phase === 'choice' ? pick(d, 'HQ', copy) : pass(d)))
  assert.equal(copy.zone, 'discard')
  assert.equal(g.flags['success:hq'], 1)
})

test('NRDB 202 · Syn Attack forces a draw with fewer than two cards in HQ', () => {
  const g = runner()
  add(g, 'hedge_fund')
  exercise(g.play(add(g, 'syn_attack')))
  assert.equal(g.corp.hand.length, 5)
})

test('NRDB 204 · Charlatan cannot bypass ice rezzed after the approach trigger', () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'hq')
  use(g, install(g, 'charlatan'), d =>
    d.options.some(o => /Rez Ice Wall|^HQ$/.test(o.label)) ? pick(d, 'HQ', /Rez Ice Wall/) : yes(d),
  )
  assert.ok(t.rezzed)
  assert.ok(!g.flags.success)
  assert.equal(g.runner.credits, 30)
})

test('NRDB 206 · Four unused MU grant four extra R&D accesses on top of the normal access', () => {
  const g = runner()
  let accesses = 0
  exercise(g.play(add(g, 'deep_data_mining')), d => {
    if (d.phase === 'access') accesses++
    return pass(d)
  })
  assert.equal(accesses, 5)
})

test('NRDB 209 · Levy excludes non-programs and bottoms all four cards if declined', () => {
  const g = runner(),
    p = install(g, 'levy_advanced_research_lab')
  const cards = ['corroder', 'sure_gamble', 'sure_gamble', 'sure_gamble'].map(id => add(g, id, 'deck'))
  use(g, p, d => {
    if (d.prompt === 'Add to grip') {
      assert.ok(!d.options.some(o => cards.slice(1).some(c => o.card === c.uid)))
      return pass(d)
    }
    return pick(d, ...cards)
  })
  assert.equal(g.runner.hand.length, 0)
  assert.deepEqual(new Set(g.runner.deck.slice(-4)), new Set(cards))
})

test('NRDB 210 · Dean Lister expires immediately when activated outside a run', () => {
  const g = runner(),
    b = install(g, 'corroder'),
    p = install(g, 'dean_lister')
  add(g, 'sure_gamble')
  use(g, p)
  assert.equal(p.zone, 'discard')
  assert.equal(g.strength(b), 2)
  run(g)
  use(g, install(g, p.id))
  assert.equal(g.strength(b), 3)
  add(g, 'sure_gamble')
  assert.equal(g.strength(b), 4)
})

test('NRDB 211 · Biometric Spoofing can prevent a single damage point', () => {
  const g = runner(),
    p = install(g, 'biometric_spoofing')
  exercise(g.damage(1, 'net'), yes)
  assert.equal(p.zone, 'discard')
  assert.equal(g.winner, undefined)
})

test('NRDB 212 · The Shadow Net cannot play a priority event even as the first action', () => {
  const g = runner(),
    p = install(g, 'the_shadow_net')
  g.addToScore(add(g, 'project_atlas'), 'runner')
  const priority = add(g, 'by_any_means', 'discard'),
    e = add(g, 'sure_gamble', 'discard')
  use(g, p, d => {
    assert.ok(!d.options.some(o => o.card === priority.uid))
    return pick(d, e)
  })
  assert.equal(g.runner.credits, 39)
})

test('NRDB 223 286 · Aeneas pays even if the accessed card is removed or trashed afterwards by Maw', () => {
  for (const slums of [true, false]) {
    const g = runner(),
      action = install(g, slums ? 'salsette_slums' : 'maw')
    install(g, 'aeneas_informant')
    const p = add(g, 'pad_campaign')
    exercise(g.makeRun('hq'), d => {
      if (d.phase === 'access') return slums ? pick(d, /Remove from game/) : pass(d)
      if (d.options.some(o => o.card === action.uid)) return pick(d, action)
      return yes(d)
    })
    assert.equal(g.runner.credits, slums ? 27 : 31)
    assert.ok(slums ? p.marks.removed : p.zone === 'discard')
  }
})

test('NRDB 224 · Rosetta discounts the full printed cost of a program installed cheaply on Dhegdheer', () => {
  const g = runner(),
    p = install(g, 'rosetta_2_0'),
    h = install(g, 'dhegdheer'),
    b = add(g, 'corroder')
  exercise(g.install(b), d => pick(d, h, /Dhegdheer/))
  assert.equal(b.host, h)
  assert.equal(g.runner.credits, 29)
  const next = add(g, 'mimic', 'deck')
  use(g, p, d => pick(d, b, next, /Install separately/))
  assert.equal(next.zone, 'installed')
  assert.ok(!next.host)
  assert.equal(g.runner.credits, 29 - next.card.cost! + b.card.cost!)
})

test('NRDB 227 1266 · Emptying the pool to play Sure Gamble triggers Dadiana before its payout', () => {
  for (const order of [true, false]) {
    const g = runner(),
      p = install(g, 'dadiana_chacon')
    if (order) install(g, 'order_of_sol')
    const e = add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    add(g, 'sure_gamble')
    g.runner.credits = 5
    assert.throws(
      () => exercise(g.play(e), pass),
      () => g.winCondition === 'flatline',
    )
    assert.equal(g.runner.credits, Number(order))
    assert.equal(p.zone, 'discard')
    assert.equal(e.zone, 'other')
  }
})

test('NRDB 235 · Jarogniew counts the new tag and survives simultaneous Corp resource destruction', () => {
  for (const id of ['the_all_seeing_i', 'freelancer']) {
    const g = runner(),
      p = install(g, 'jarogniew_mercs'),
      other = install(g, 'scrubber')
    assert.equal(p.counters.power, 4)
    exercise(g.play(add(g, id)), d => pick(d, p, other))
    assert.equal(p.zone, 'installed')
    assert.equal(other.zone, 'discard')
  }
})

test('NRDB 237 962 · Bug Out Bag counts X before discounts, costs zero once installed and draws before trash prevention', () => {
  for (const defense of [false, true]) {
    const g = runner(),
      p = add(g, 'bug_out_bag')
    exercise(g.install(p, undefined, 3), d => pick(d, '5', /5₡/))
    assert.equal(p.counters.power, 5)
    assert.equal(g.runner.credits, 28)
    if (defense) {
      exercise(g.play(add(g, 'best_defense')), d => pick(d, p))
      assert.equal(p.zone, 'discard')
    } else {
      const guard = install(g, 'fall_guy')
      exercise(g.emit('turnEnd'), d => pick(d, guard, p))
      assert.equal(g.runner.hand.length, 5)
      assert.equal(guard.zone, 'discard')
      assert.equal(p.zone, 'installed')
    }
  }
})

test('NRDB 238 · Keros does not pay when Muertos instructs the Corp to derez', () => {
  const g = runner(),
    t = install(g, 'ice_wall', 'hq')
  activate(g, t)
  install(g, 'keros_mcintyre')
  install(g, 'muertos_gang_member')
  assert.ok(!t.rezzed)
  assert.equal(g.runner.credits, 30)
  activate(g, t)
  g.flags['success:hq'] = 1
  exercise(g.play(add(g, 'emergency_shutdown')))
  assert.equal(g.runner.credits, 32)
})

test('NRDB 250 826 · Rip Deal counts Nerve Agent even with a short HQ or heap and keeps root accesses', () => {
  for (const n of [2, 3]) {
    const g = runner(),
      agent = install(g, 'nerve_agent')
    agent.counters.virus = 2
    add(g, 'project_atlas')
    const root = install(g, 'crisium_grid', 'hq')
    for (let i = 0; i < n; i++) add(g, 'sure_gamble', 'discard')
    exercise(g.play(add(g, 'rip_deal')), d => {
      if (d.options.some(o => o.label === 'Access +2')) return pick(d, 'Access +2')
      if (d.phase === 'access') return pick(d, /Trash/)
      return yes(d)
    })
    assert.equal(g.runner.hand.length, n)
    assert.equal(g.runner.points, 0)
    assert.equal(root.zone, 'discard')
    assert.equal(agent.counters.virus, 3)
  }
})

test('Rip Deal uses both Black Hat bonuses even when HQ only has one card', () => {
  const g = runner()
  for (let i = 0; i < 2; i++)
    exercise(g.play(add(g, 'black_hat')), d => d.traceBid && d.side === 'runner' ? 3 : pass(d))
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble', 'discard')
  const agenda = add(g, 'project_atlas')
  exercise(g.play(add(g, 'rip_deal')))
  assert.equal(g.runner.hand.length, 5)
  assert.equal(agenda.zone, 'hand')
})

test('Black Hat lets Pretty Mary offer a fourth R&D access', () => {
  const g = runner()
  install(g, 'pretty_mary_da_silva')
  exercise(g.play(add(g, 'black_hat')), d => d.traceBid && d.side === 'runner' ? 3 : pass(d))
  for (let i = 0; i < 4; i++) add(g, 'hostile_takeover', 'deck')
  exercise(g.makeRun('rd'), yes)
  assert.equal(g.runner.points, 4)
})

test('NRDB 253 · Bloo Moose removes the card Aesop sold at the same turn start', () => {
  const g = runner(),
    shop = install(g, 'aesops_pawnshop'),
    b = install(g, 'corroder')
  install(g, 'bloo_moose')
  exercise(g.emit('turnStart'), d => pick(d, shop, b))
  assert.ok(b.marks.removed)
  assert.equal(g.runner.credits, 35)
})

test('NRDB 262 · Mining Accident gives bad publicity when the Corp has less than five credits', () => {
  const g = runner()
  g.flags['success:rd'] = 1
  g.corp.credits = 4
  exercise(g.play(add(g, 'mining_accident')), yes)
  assert.equal(g.corp.badPub, 1)
  assert.equal(g.corp.credits, 4)
})

test('NRDB 264 · Femme installed by Diana’s Hunt misses the current encounter trigger', () => {
  const g = runner(),
    ice = install(g, 'ice_wall', 'hq')
  activate(g, ice)
  const f = add(g, 'femme_fatale')
  exercise(g.play(add(g, 'dianas_hunt')), d => (d.phase === 'choice' ? pick(d, f, ice, 'HQ') : pass(d)))
  assert.equal(f.zone, 'discard')
  assert.ok(!g.flags.success)
})

test('NRDB 265 · Dummy Box cannot prevent losing a program to its host leaving or to Conundrum', () => {
  for (const host of [true, false]) {
    const g = runner()
    install(g, 'dummy_box')
    const h = install(g, 'netchip'),
      p = add(g, 'corroder')
    exercise(g.install(p), d => pick(d, h, /NetChip/))
    assert.equal(p.host, h)
    const spare = add(g, p.id)
    if (host) exercise(g.trashMany([h], 'corp'), d => pick(d, p, spare))
    else {
      const ice = install(g, 'conundrum', 'hq')
      activate(g, ice)
      exercise(g.makeRun('hq'), d => (d.phase === 'choice' ? pick(d, p, spare) : pass(d)))
    }
    assert.equal(p.zone, 'discard')
    assert.equal(spare.zone, 'hand')
  }
})

test('NRDB 269 · By Any Means destroys access traps first and leaves only Archives agendas stealable', () => {
  const g = runner(),
    trap = install(g, 'project_junebug', 'new')
  trap.counters.advancement = 2
  exercise(g.play(add(g, 'by_any_means')))
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
  const credits = g.corp.credits
  for (const t of [trap, add(g, 'archangel'), add(g, 'project_atlas', 'deck')]) {
    exercise(g.access(t), yes)
    assert.equal(t.zone, 'discard')
  }
  assert.equal(g.runner.hand.length, 0)
  assert.equal(g.runner.points, 0)
  assert.equal(g.corp.credits, credits)
  exercise(g.access(add(g, 'project_atlas', 'discard')))
  assert.equal(g.runner.points, 2)
})

test('NRDB 271 · Fall Guy can save Lewi when choosing to trash him at turn start', () => {
  const g = runner(),
    p = install(g, 'lewi_guilherme'),
    guard = install(g, 'fall_guy')
  exercise(g.emit('turnStart'), d => pick(d, /Trash this card/, guard, p))
  assert.equal(p.zone, 'installed')
  assert.equal(guard.zone, 'discard')
  assert.equal(g.runner.credits, 30)
})

test('NRDB 273 961 · Assimilator skips install effects and keeps only the newly active console', () => {
  const g = runner(),
    a = install(g, 'assimilator'),
    console = install(g, 'desperado')
  identity(g, 'apex_invasive_predator')
  const flip = (id: string) => {
    const p = add(g, id)
    exercise(g.installFacedown([p], a))
    g.runner.clicks = 2
    use(g, a, d => pick(d, p))
    return p
  }
  const b = flip('cyber_cypher'),
    ice = install(g, 'enigma', 'rd')
  run(g).ice = ice
  assert.equal(interfaceReason(g, b, ice, { type: 'code gate', target: 'chosenServer' }), undefined)
  g.run = undefined
  assert.equal(flip('daily_casts').counters.credit || 0, 0)
  assert.equal(flip('corporate_scandal').zone, 'discard')
  assert.equal(flip('grimoire').zone, 'installed')
  assert.equal(console.zone, 'discard')
})

test('NRDB 279 · Avoiding the tag with Decoy preserves the Credit Kiting install', () => {
  const g = runner(),
    decoy = install(g, 'decoy'),
    p = add(g, 'gordian_blade')
  g.flags['success:hq'] = 1
  exercise(g.play(add(g, 'credit_kiting')), d => (d.options.some(o => o.card === p.uid) ? pick(d, p) : yes(d)))
  assert.equal(decoy.zone, 'discard')
  assert.equal(p.zone, 'installed')
  assert.equal(g.runner.tags, 0)
})
