import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { add, exercise, install, live, pass, pick, run, use } from '../rulings/corpRulingsHelpers.ts'
import { runner } from './auditEventFixture.ts'

function yes(d: Decision) {
  const i = d.options.findIndex(o => o.answer)
  return i < 0 ? pass(d) : i
}
const hq = (d: Decision) => (d.options.some(o => o.server === 'hq') ? pick(d, 'HQ') : pass(d))

test('Day Job pays its printed income after all three extra clicks', () => {
  const g = runner(),
    p = add(g, 'day_job')
  g.runner.clicks = 3
  exercise(g.play(p))
  assert.equal(g.runner.clicks, 0)
  assert.equal(g.runner.credits, 30 - p.card.cost! + 10)
})

test("Playing I've Had Worse draws three without taking any damage", () => {
  const g = runner(),
    cards = g.runner.deck.slice(0, 3)
  exercise(g.play(add(g, 'ive_had_worse')))
  assert.deepEqual(g.runner.hand, cards)
})

test('Mars for Martians counts installed clans for cards and tags for credits independently', () => {
  const g = runner()
  install(g, 'clan_vengeance')
  install(g, 'daily_casts')
  add(g, 'clan_vengeance')
  g.runner.tags = 3
  const p = add(g, 'mars_for_martians'),
    t = g.runner.deck[0]
  exercise(g.play(p))
  assert.equal(g.runner.credits, 33 - p.card.cost!)
  assert.equal(g.runner.hand.length, 2)
  assert.ok(g.runner.hand.includes(t))
})

test('Both Office Supplies modes apply the link discount', () => {
  for (const draw of [true, false]) {
    const g = runner(),
      p = add(g, 'office_supplies')
    install(g, 'access_to_globalsec')
    g.runner.credits = 2
    exercise(g.play(p), d => pick(d, draw ? /Draw/ : /Gain/))
    assert.equal(g.runner.credits, draw ? 0 : 4)
    assert.equal(g.runner.hand.length, draw ? 4 : 0)
  }
})

test('Executive Wiretaps reveals the whole HQ publicly and leaves it intact', () => {
  const g = runner(),
    hq = [add(g, 'project_atlas'), add(g, 'ice_wall')]
  exercise(g.play(add(g, 'executive_wiretaps')))
  for (const side of ['runner', 'corp'] as const) {
    const e = g.project(side).events?.find(o => o.kind === 'reveal')
    assert.deepEqual(
      e?.ids,
      [...hq].reverse().map(t => t.id),
    )
  }
  assert.ok(hq.every(t => t.zone === 'hand'))
})

test('Insight reveals four cards even if Corp declines to reorder R&D', () => {
  const g = runner()
  add(g, 'project_atlas', 'deck')
  const top = g.corp.deck.slice(0, 4)
  exercise(g.play(add(g, 'insight')), pass)
  const reveal = g.project('runner').events?.find(o => o.kind === 'reveal')
  assert.deepEqual(
    reveal?.ids,
    top.map(t => t.id),
  )
  assert.deepEqual(g.corp.deck.slice(0, 4), top)
})

test('Net Celebrity refills its run credit on later Runner turns', () => {
  const g = runner(),
    p = add(g, 'net_celebrity')
  exercise(g.play(p))
  assert.equal(p.counters.credit, 1)
  g.withdraw(p, 1)
  exercise(g.beginTurn('runner', g.runner), pass)
  assert.equal(p.counters.credit, 1)
  assert.equal(g.money('runner'), g.runner.credits)
  run(g)
  assert.equal(g.money('runner'), g.runner.credits + 1)
})

test('Out of the Ashes runs once from the grip and once more only after consent from the heap', () => {
  const g = runner(),
    p = add(g, 'out_of_the_ashes')
  exercise(g.play(p), hq)
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(p.zone, 'discard')
  exercise(g.emit('turnStart'), pass)
  assert.equal(p.zone, 'discard')
  exercise(g.emit('turnStart'), d => (d.options.some(o => o.server === 'hq') ? hq(d) : yes(d)))
  assert.ok(p.marks.removed)
  assert.equal(g.flags['success:hq'], 2)
})

test('Diversion of Funds transfers only credits the Corp actually loses and skips the HQ steal', () => {
  const g = runner(),
    p = add(g, 'diversion_of_funds')
  add(g, 'project_atlas')
  g.corp.credits = 3
  exercise(g.play(p), d => (d.options.some(o => o.label.startsWith('3')) ? pick(d, /^3/) : yes(d)))
  assert.equal(g.corp.credits, 0)
  assert.equal(g.runner.credits, 33 - p.card.cost!)
  assert.equal(g.runner.points, 0)
})

test('Embezzle reveals two cards but pays only for the named type and cannot steal', () => {
  const g = runner(),
    p = add(g, 'embezzle'),
    op = add(g, 'hedge_fund'),
    agenda = add(g, 'project_atlas')
  exercise(g.play(p), d => (d.options.some(o => /operation/i.test(o.label)) ? pick(d, /operation/i) : pass(d)))
  assert.equal(g.runner.credits, 34 - p.card.cost!)
  assert.equal(op.zone, 'discard')
  assert.equal(agenda.zone, 'hand')
  const reveal = g.project('runner').events?.find(o => o.kind === 'reveal')
  assert.deepEqual([...(reveal?.ids ?? [])].sort(), ['hedge_fund', 'project_atlas'])
})

test('Glut Cipher replaces the Archives access even when fewer than five cards can be returned', () => {
  const g = runner(),
    a = add(g, 'project_atlas', 'discard')
  exercise(g.play(add(g, 'glut_cipher')), pass)
  assert.equal(g.flags['success:archives'], 1)
  assert.equal(a.zone, 'discard')
  assert.equal(g.runner.points, 0)
})

test('Because I Can shuffles a remote root into R&D without accessing the agenda', () => {
  const g = runner(),
    a = install(g, 'project_atlas', 'new'),
    b = install(g, 'crisium_grid', a.server)
  exercise(g.play(add(g, 'because_i_can')), yes)
  assert.ok(g.corp.deck.includes(a) && g.corp.deck.includes(b))
  assert.equal(g.runner.points, 0)
})

test('Mad Dash scores a bonus point only for stealing during its own run', () => {
  const g = runner(),
    a = add(g, 'mad_dash'),
    b = add(g, 'mad_dash')
  const grip = add(g, 'sure_gamble')
  add(g, 'project_atlas')
  exercise(g.play(a), hq)
  assert.equal(g.runner.points, 3)
  assert.equal(a.zone, 'scored')
  exercise(g.play(b), hq)
  assert.equal(g.runner.points, 3)
  assert.equal(grip.zone, 'discard')
  assert.equal(b.zone, 'discard')
})

test('Injection Attack boosts only the selected breaker and only during its run', () => {
  const g = runner(),
    a = install(g, 'corroder'),
    b = install(g, 'mimic')
  live(g, 'ice_wall', 'hq')
  let checked = false
  exercise(g.play(add(g, 'injection_attack')), d => {
    if (g.run?.ice) {
      checked = true
      assert.equal(g.strength(a), 4)
      assert.equal(g.strength(b), 3)
    }
    return !g.run && d.options.some(o => o.card === a.uid) ? pick(d, a) : hq(d)
  })
  assert.ok(checked)
  assert.equal(g.strength(a), 2)
})

test('Cold Read pays for breaking an ETR with an empty pool and trashes the program', () => {
  const g = runner(),
    p = add(g, 'cold_read'),
    b = install(g, 'corroder')
  live(g, 'ice_wall', 'hq')
  g.runner.credits = p.card.cost!
  exercise(g.play(p), d => (d.options.some(o => /Fully break/.test(o.label)) ? pick(d, /Fully break/) : hq(d)))
  assert.equal(g.flags['success:hq'], 1)
  assert.equal(g.runner.credits, 0)
  assert.equal(b.zone, 'discard')
})

test('Compile runs into ice, installs free from the heap, then puts the program on the bottom of the stack', () => {
  const g = runner(),
    p = add(g, 'compile'),
    b = add(g, 'corroder', 'discard')
  live(g, 'ice_wall', 'hq')
  exercise(g.play(p), d =>
    d.options.some(o => o.label === 'Heap')
      ? pick(d, 'Heap')
      : !g.rig.includes(b) && d.options.some(o => o.card === b.uid)
        ? pick(d, b)
        : hq(d),
  )
  assert.equal(g.runner.deck.at(-1), b)
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

test('Leave No Trace derezzes ice even if it ended the run, leaving earlier rezzes intact', () => {
  const g = runner(),
    old = live(g, 'ice_wall', 'hq'),
    wall = install(g, 'ice_wall', 'hq')
  exercise(g.play(add(g, 'leave_no_trace')), d => {
    const i = d.options.findIndex(o => o.kind === 'rez' && o.card === wall.uid)
    return i >= 0 ? i : hq(d)
  })
  assert.equal(g.corp.credits, 29)
  assert.equal(wall.rezzed, false)
  assert.equal(old.rezzed, true)
})

test('On the Lam prevents three of four damage, leaving its host in play', () => {
  const g = runner(),
    host = install(g, 'daily_casts'),
    lam = add(g, 'on_the_lam')
  exercise(g.play(lam), d => pick(d, host))
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  exercise(g.damage(4, 'net', g.corp.identity), d => pick(d, /Prevent 3/))
  assert.equal(lam.zone, 'discard')
  assert.equal(g.runner.hand.length, 3)
  assert.equal(host.zone, 'installed')
})

test('Leverage offers two bad publicity or protection even after Rebirth until the next Runner turn', () => {
  for (const pay of [true, false]) {
    const g = runner(),
      p = add(g, 'leverage')
    exercise(g.makeRun('hq'), pass)
    exercise(g.play(p), d => pick(d, pay ? /bad publicity/ : /Prevent all damage/))
    assert.equal(g.corp.badPub, pay ? 2 : 0)
    exercise(g.play(add(g, 'rebirth')), d => pick(d, /Gabriel/))
    add(g, 'sure_gamble')
    exercise(g.damage(1, 'core', g.corp.identity))
    assert.equal(g.runner.core, pay ? 1 : 0)
    if (!pay) {
      exercise(g.beginTurn('runner', g.runner), pass)
      exercise(g.damage(1, 'core', g.corp.identity))
      assert.equal(g.runner.core, 1)
    }
  }
})

test('The Noble Path empties the grip and prevents the net damage from Yagura after Steelskin draws', () => {
  const g = runner(),
    card = add(g, 'steelskin_scarring')
  live(g, 'yagura', 'hq')
  exercise(g.play(add(g, 'the_noble_path')), d => (d.options.some(o => o.answer) ? yes(d) : hq(d)))
  assert.equal(g.runner.hand.length, 2)
  assert.equal(card.zone, 'discard')
  assert.equal(g.flags['success:hq'], 1)
})

test('Rip Deal offers recovery after Nerve Agent determines the HQ quota even under manual ordering', () => {
  const g = runner(),
    agent = install(g, 'nerve_agent'),
    p = add(g, 'rip_deal')
  g.manualWindows.runner = true
  agent.counters.virus = 2
  add(g, 'project_atlas')
  for (let i = 0; i < 3; i++) add(g, 'sure_gamble', 'discard')
  exercise(g.play(p), d => {
    if (d.options.some(o => o.card === p.uid)) return pick(d, p)
    if (d.options.some(o => o.label === 'Access +2')) return pick(d, 'Access +2')
    return yes(d)
  })
  assert.equal(g.runner.hand.length, 3)
  assert.equal(g.runner.points, 0)
  assert.ok(p.marks.removed)
})

test('Wildcat Strike pays exactly the reward the Corp selects', () => {
  for (const draw of [false, true]) {
    const g = runner(),
      p = add(g, 'wildcat_strike')
    exercise(g.play(p), d => {
      assert.equal(d.side, 'corp')
      return pick(d, draw ? /4 cards/ : /6/)
    })
    assert.equal(g.runner.credits, 30 - p.card.cost! + (draw ? 0 : 6))
    assert.equal(g.runner.hand.length, draw ? 4 : 0)
  }
})

test('Deuces Wild can remove a tag and gain money without exposing or running', () => {
  const g = runner(),
    p = add(g, 'deuces_wild')
  g.runner.tags = 2
  exercise(g.play(p), d => pick(d, /Remove 1 tag/, /Gain 3/))
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.credits, 33 - p.card.cost!)
  assert.ok(!g.flags.runs)
})

test('Bahía Bands can spend its modes removing a tag and drawing without installing', () => {
  const g = runner(),
    p = add(g, 'bahia_bands')
  g.runner.tags = 2
  exercise(g.play(p), d => {
    const i = d.options.findIndex(o => o.mode === 'remove-1-tag' || o.mode === 'draw-2-cards')
    return i < 0 ? hq(d) : i
  })
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.rig.length, 0)
})

test('In the Groove can pay a credit on a discounted install but ignores a printed zero', () => {
  const g = runner(),
    p = add(g, 'in_the_groove')
  exercise(g.play(p))
  const credits = g.runner.credits
  exercise(g.install(add(g, 'corroder'), undefined, 2), d => pick(d, /Gain/))
  assert.equal(g.runner.credits, credits + 1)
  exercise(g.install(add(g, 'sacrificial_construct')))
  assert.equal(g.runner.credits, credits + 1)
  assert.equal(g.runner.hand.length, 0)
})

test('Two passes can pay for the stack install on Into the Depths', () => {
  const g = runner(),
    p = add(g, 'into_the_depths'),
    b = add(g, 'corroder', 'deck')
  install(g, 'ice_wall', 'hq')
  install(g, 'ice_wall', 'hq')
  g.runner.credits = p.card.cost!
  exercise(g.play(p), d => {
    if (d.options.some(o => o.mode === 'gain-4-credits')) return pick(d, /Gain 4/)
    if (d.options.some(o => o.mode === 'install-a-program-from-the-stack')) return pick(d, /program/)
    return d.options.some(o => o.card === b.uid) ? pick(d, b) : hq(d)
  })
  assert.equal(b.zone, 'installed')
  assert.equal(g.runner.credits, 2)
})

test('Meeting of Minds can reveal a Virtual card without searching or revealing a Connection', () => {
  const g = runner(),
    p = add(g, 'meeting_of_minds'),
    v = add(g, 'dreamnet'),
    c = add(g, 'kati_jones')
  const top = g.runner.deck[0]
  exercise(g.play(p), d => pick(d, 'Virtual', 'No', v))
  assert.equal(g.runner.credits, 31 - p.card.cost!)
  assert.equal(g.runner.deck[0], top)
  assert.ok(g.runner.hand.includes(c))
  assert.deepEqual(g.project('corp').events?.find(e => e.kind === 'reveal')?.ids, [v.id])
})

test('Successful traces deny rewards on the Runner’s three trace events', () => {
  const g = runner()
  exercise(g.makeRun('archives'), pass)
  add(g, 'project_atlas')
  exercise(g.play(add(g, 'white_hat')), pass)
  assert.ok(!g.project('runner').events?.some(e => e.kind === 'reveal'))
  exercise(g.play(add(g, 'black_hat')), pass)
  exercise(g.play(add(g, 'another_day_another_paycheck')))
  add(g, 'project_atlas')
  const credits = g.runner.credits
  exercise(g.makeRun('hq'), d => {
    if (d.side === 'corp' && d.options.some(o => o.label.startsWith('3'))) return pick(d, /^3/)
    return pass(d)
  })
  assert.equal(g.runner.points, 2)
  assert.equal(g.runner.credits, credits)
})

// An installed condition counter is no longer a card (CR 1.9.5j, 10.1.4).
test('Navi Mumbai City Grid blocks Plascrete but leaves the On the Lam counter available', () => {
  const g = runner(),
    host = install(g, 'daily_casts'),
    armor = install(g, 'plascrete_carapace')
  const lam = add(g, 'on_the_lam')
  exercise(g.play(lam), d => pick(d, host))
  const grip = add(g, 'sure_gamble')
  live(g, 'navi_mumbai_city_grid', 'hq')
  live(g, 'checkpoint', 'hq')
  exercise(g.makeRun('hq'), d => {
    assert.notEqual(d.focus, armor)
    if (d.focus === lam) return pick(d, /Prevent 2/)
    return pass(d)
  })
  assert.equal(lam.zone, 'discard')
  assert.equal(grip.zone, 'discard')
  assert.equal(g.winner, undefined)
  assert.equal(armor.counters.power, 4)
  assert.equal(host.zone, 'installed')
})

test('Rebirth preserves both a Qianju PT shield and the cost of using Şifr', () => {
  const g = runner()
  install(g, 'qianju_pt')
  exercise(g.emit('turnStart'), yes)
  const console = install(g, 'sifr')
  live(g, 'ice_wall', 'hq')
  exercise(g.makeRun('hq'), d => (d.focus === console ? yes(d) : pass(d)))
  assert.equal(g.handSize('runner'), 4)
  exercise(g.play(add(g, 'rebirth')), d => pick(d, /Gabriel/))
  assert.equal(g.handSize('runner'), 4)
  exercise(g.tag(2))
  assert.equal(g.runner.tags, 1)
  exercise(g.tag(1))
  assert.equal(g.runner.tags, 2)
})

test('Leverage bars both core damage costs, but Planned Assault can still find Finality with that cost waived', () => {
  const g = runner()
  exercise(g.makeRun('hq'), pass)
  exercise(g.play(add(g, 'leverage')), d => pick(d, 'Prevent all damage'))
  const run = add(g, 'finality')
  for (const p of [run, add(g, 'running_hot')]) {
    assert.equal(g.canPlay(p), false)
    exercise(g.play(p), pass)
    assert.equal(p.zone, 'hand')
  }
  g.move(run, 'deck')
  const a = add(g, 'project_atlas', 'deck')
  add(g, 'hedge_fund', 'deck')
  exercise(g.play(add(g, 'planned_assault')), d => (d.options.some(o => o.card === run.uid) ? pick(d, run) : pass(d)))
  assert.equal(a.zone, 'scored')
  assert.equal(run.zone, 'discard')
  assert.equal(g.runner.core, 0)
})

test('Mandatory damage prevention blocks paying the net damage costs on Obokata and Ben Musashi', () => {
  for (const protect of ['guru_davinder', 'leverage', 'the_noble_path']) {
    const g = runner()
    if (protect === 'guru_davinder') install(g, protect)
    if (protect === 'leverage') {
      exercise(g.makeRun('hq'), pass)
      exercise(g.play(add(g, 'leverage')), d => pick(d, 'Prevent all damage'))
    }
    if (protect === 'the_noble_path') {
      for (let i = 0; i < 3; i++) add(g, 'steelskin_scarring')
    } else {
      for (let i = 0; i < 6; i++) add(g, 'sure_gamble')
    }
    live(g, 'ben_musashi', 'hq')
    const a = add(g, 'obokata_protocol')
    exercise(protect === 'the_noble_path' ? g.play(add(g, protect)) : g.makeRun('hq'), d => {
      if (d.phase === 'access') return pick(d, /Steal/, /Leave/)
      if (d.focus?.id === 'steelskin_scarring') return yes(d)
      return hq(d)
    })
    assert.equal(g.runner.hand.length, 6, protect)
    assert.equal(a.zone, 'hand', protect)
    assert.equal(g.runner.points, 0, protect)
  }
})

test('The Shadow Net replays Spec Work without a program while normal plays cannot prevent the trash cost', () => {
  const g = runner(),
    net = install(g, 'the_shadow_net'),
    a = add(g, 'project_atlas')
  g.addToScore(a, 'runner')
  const event = add(g, 'spec_work', 'discard')
  use(g, net, d => pick(d, a, event))
  assert.equal(g.runner.credits, 34)
  assert.equal(g.runner.hand.length, 2)
  assert.equal(g.runner.points, 0)
  const b = install(g, 'corroder'),
    safe = install(g, 'sacrificial_construct')
  exercise(g.play(add(g, 'spec_work')), d => pick(d, b, safe, 'Yes'))
  assert.equal(b.zone, 'discard')
  assert.equal(safe.zone, 'installed')
  assert.equal(g.runner.hand.length, 4)
})
