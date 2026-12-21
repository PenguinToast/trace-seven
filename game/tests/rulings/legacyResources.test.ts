import { EncounterRow } from '../../engine/encounterSubs.ts'
import { registry } from '../../registry.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import type { Decision } from '../../engine/api.ts'
import { reopen } from '../engine/restore.ts'
import { add, exercise, fixture, identity, install, live, pass, pick, run, start, step, use } from './corpRulingsHelpers.ts'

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

test('NRDB 288 · Two copies of No One Home separately prevent Snare’s tag and net damage', () => {
  for (const tagFirst of [true, false]) {
    const g = runner()
    const homes = [install(g, 'no_one_home'), install(g, 'no_one_home')]
    const snare = add(g, 'snare')
    let bids = 0,
      choices = 0
    exercise(registry.snare.ambush!(g, snare), d => {
      if (d.traceBid) {
        bids++
        return 0
      }
      if (d.options.some(o => /3 net damage/.test(o.label))) {
        choices++
        assert.equal(bids, 2)
        return pick(d, tagFirst ? /1 tag/ : /3 net damage/)
      }
      return 0
    })
    assert.equal(choices, 1)
    assert.equal(bids, 4)
    assert.ok(homes.every(p => p.zone === 'discard'))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.winner, undefined)
    const later = install(g, 'no_one_home')
    exercise(g.tag(1))
    assert.equal(later.zone, 'installed')
    assert.equal(g.runner.tags, 1)
  }
})

test('NRDB 289 · Marathon checks success at run end and blocks the final server even on failure', () => {
  for (const server of ['rd', 'remote1'])
    for (const successful of [true, false]) {
      const g = runner(),
        p = add(g, 'marathon'),
        r = run(g)
      g.move(p, 'other')
      r.source = p
      r.server = server
      r.successful = successful
      exercise(registry[p.id].on!.runEnd(g, p))
      assert.equal(g.runner.clicks, 4 + Number(successful))
      assert.equal(p.zone, successful ? 'hand' : 'other')
      assert.ok(g.flags['noRun:' + server])
    }
})

test('NRDB 295 · Glut Cipher replaces access even with fewer than five, and the Corp trashes', () => {
  for (const n of [4, 5]) {
    const g = runner(),
      p = add(g, 'glut_cipher')
    live(g, 'hostile_infrastructure')
    const original = Array.from({ length: n }, () => add(g, 'hedge_fund', 'discard'))
    const r = run(g)
    r.server = 'archives'
    exercise(registry[p.id].on!.replaceBreach(g, p))
    assert.ok(r.flags.noBreach)
    assert.equal(g.corp.discard.length, n)
    assert.equal(g.winner, undefined)
    assert.ok(original.every(c => !c.marks.runnerTrash))
    if (n === 5) assert.ok(original.every(c => c.marks.fromHand))
  }
})

test('NRDB 305 · Contaminate resolves without placing counters when Hivemind supplies every virus', () => {
  const g = runner(),
    hive = install(g, 'hivemind'),
    ds = install(g, 'datasucker'),
    p = add(g, 'contaminate')
  assert.equal(hive.counters.virus, 1)
  exercise(g.play(p))
  assert.equal(p.zone, 'discard')
  assert.ok(!ds.counters.virus)
  assert.equal(hive.counters.virus, 1)
})

test('NRDB 306 · Slipstream counts ice from the server and requires the passed ice still be rezzed', () => {
  const g = runner(),
    p = install(g, 'slipstream'),
    inner = live(g, 'ice_wall')
  const remote = inner.server!
  live(g, 'enigma', remote)
  const outer = live(g, 'wall_of_static', remote)
  live(g, 'ice_wall', 'hq')
  const r = run(g)
  r.server = remote
  r.position = 3
  const legal = registry[p.id].when!.passIce!
  assert.equal(legal(g, p, outer), false)
  r.position = 1
  assert.equal(legal(g, p, inner), true)
  exercise(g.trash(inner))
  assert.equal(legal(g, p, inner), false)
})

test('NRDB 309 · Compile shuffles the remaining stack before installing the selected program', () => {
  const g = runner(),
    p = add(g, 'compile'),
    before = [...g.runner.deck],
    t = add(g, 'corroder', 'deck')
  run(g).source = p
  exercise(registry[p.id].on!.encounter(g, p), d => pick(d, 'Stack', t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.deck.length, before.length)
  assert.notDeepEqual(g.runner.deck, before)
})

test('NRDB 310 319 · Logic Bomb bypasses at zero clicks without clearing broken subroutines', () => {
  const g = runner(),
    p = install(g, 'logic_bomb'),
    t = live(g, 'enigma', 'rd'),
    r = run(g)
  r.ice = t
  r.subs = g.subs(t).map(s => new EncounterRow(s))
  for (const s of r.subs) s.broken = true
  g.runner.clicks = 0
  exercise(registry[p.id].abilities!(g, p, 'runner', 'encounter-ice')[0].exec!())
  assert.ok(r.flags.bypass)
  assert.ok(r.subs.length && r.subs.every(s => s.broken))
  assert.equal(p.zone, 'discard')
})

test('NRDB 311 326 · A non-stolen Kasi String triggers Jackpot and allows a second unique copy', () => {
  const g = runner(),
    k = install(g, 'kasi_string'),
    j = install(g, 'jackpot')
  exercise(registry[j.id].on!.turnStart(g, j))
  k.counters.power = 3
  const n = g.runner.credits
  exercise(registry[k.id].on!.runEnd(g, k))
  exercise(g.payments.settle(g), d => pick(d, '1'))
  assert.equal(g.runner.credits, n + 1)
  assert.equal(install(g, 'kasi_string').zone, 'installed')
  assert.equal(k.zone, 'scored')
})

test('NRDB 324 · PAD Tap sees the Corp take hosted credits from Adonis Campaign', () => {
  const g = runner(),
    p = live(g, 'adonis_campaign')
  install(g, 'pad_tap')
  g.active = 'corp'
  const n = g.runner.credits
  exercise(registry[p.id].on!.turnStart(g, p))
  exercise(g.payments.settle(g), yes)
  assert.equal(g.runner.credits, n + 1)
})

test('NRDB 329 · Guinea Pig works alone and Dadiana damages the grip before the payout', () => {
  for (const count of [0, 2, 3]) {
    const g = runner()
    if (count) install(g, 'dadiana_chacon')
    for (let i = 0; i < count; i++) add(g, 'sure_gamble')
    g.runner.credits = 4
    const play = () => exercise(g.play(add(g, 'guinea_pig')))
    if (count === 2) assert.throws(play, () => g.winCondition === 'flatline')
    else {
      play()
      assert.equal(g.runner.credits, 10)
      assert.equal(g.runner.hand.length, 0)
      assert.equal(g.winner, undefined)
    }
  }
})

test('NRDB 332 · District 99 counts hardware lost to damage but not a discard', () => {
  const g = runner(),
    p = install(g, 'district_99')
  g.move(add(g, 'corroder'), 'discard')
  assert.ok(!p.counters.power)
  add(g, 'desperado')
  exercise(g.damage(1, 'net'))
  assert.equal(p.counters.power, 1)
})

test('NRDB 339 · Blanking DJ Fenris leaves the guest in place, removing Fenris removes the guest', () => {
  const g = runner(),
    p = add(g, 'dj_fenris'),
    base = g.maxMemory()
  exercise(g.install(p, undefined, Infinity), d => pick(d, /Chaos Theory/))
  const guest = g.hosted(p)[0]
  assert.equal(g.maxMemory(), base + 1)
  p.marks.muted = g.serial
  assert.equal(g.maxMemory(), base)
  assert.equal(g.hosted(p)[0], guest)
  delete p.marks.muted
  assert.equal(g.maxMemory(), base + 1)
  p.faceup = false
  assert.equal(g.maxMemory(), base)
  exercise(g.uninstall(p, 'hand'))
  assert.ok(guest.marks.removed)
  exercise(g.install(p, undefined, Infinity), d => pick(d, /Chaos Theory/))
  assert.equal(g.hosted(p)[0].id, guest.id)
})

test('NRDB 328 592 868 911 · Divide and Conquer breaches three times, skips central roots, and counts bonuses by server', () => {
  for (const bonus of ['none', 'eru', 'black', 'mercury']) {
    const g = runner(),
      p = install(g, 'aumakua')
    for (let i = 0; i < 4; i++) add(g, 'hedge_fund')
    install(g, 'intake', 'hq')
    install(g, 'intake', 'rd')
    if (bonus === 'eru') {
      g.move(add(g, 'priority_requisition'), 'scored')
      install(g, 'eru_ayase_pessoa')
    }
    if (bonus === 'mercury') identity(g, 'mercury_chrome_libertador')
    if (bonus === 'black') exercise(registry.black_hat.traces!.play!.failure!(g, add(g, 'black_hat')))
    const accesses = { hq: 0, rd: 0 }
    exercise(g.play(add(g, 'divide_and_conquer')), d => {
      if (d.phase === 'access') {
        if (g.run!.flags['breaching:hq']) accesses.hq++
        if (g.run!.flags['breaching:rd']) accesses.rd++
      }
      if (bonus === 'mercury' && g.run?.flags['breaching:hq']) return yes(d)
      return pass(d)
    })
    assert.equal(p.counters.virus, 3)
    assert.deepEqual(
      accesses,
      { hq: bonus === 'black' ? 3 : bonus === 'mercury' ? 2 : 1, rd: bonus === 'black' ? 3 : bonus === 'eru' ? 2 : 1 },
      bonus,
    )
  }
})

test('NRDB 515 · The Corp finishes Longevity Serum before Spoilers trashes the top card', () => {
  const g = runner()
  install(g, 'spoilers')
  g.active = 'corp'
  const p = install(g, 'longevity_serum', 'new')
  p.counters.advancement = g.advancement(p)
  const pool = g.corp.deck.slice()
  exercise(g.score(p), d => {
    assert.ok(!d.options.some(o => pool.some(t => t.uid === o.card)))
    return pass(d)
  })
  assert.equal(g.corp.discard.length, 1)
  assert.ok(pool.includes(g.corp.discard[0]))
})

test('NRDB 560 · Ice Carver reduces Ice Wall to zero before Chisel checks strength', () => {
  const g = runner(),
    ice = live(g, 'ice_wall', 'hq')
  install(g, 'ice_carver')
  install(g, 'chisel')
  exercise(g.makeRun('hq'), pass)
  assert.equal(ice.zone, 'discard')
})

test('NRDB 565 · Inside Job bypass ignores the first encounter toll', () => {
  for (const ice of ['funhouse', 'tollbooth']) {
    const g = runner(),
      p = add(g, 'inside_job')
    live(g, ice, 'hq')
    exercise(g.play(p), d => (d.options.some(o => o.label === 'HQ') ? pick(d, 'HQ') : pass(d)))
    assert.equal(g.runner.tags, 0)
    assert.equal(g.runner.credits, 30 - p.card.cost!)
    assert.ok(g.flags['success:hq'])
  }
})

test('NRDB 566 · Networking returned to the grip is not trashed for Aniccam', () => {
  const g = runner()
  install(g, 'aniccam')
  g.runner.tags = 1
  const p = add(g, 'networking')
  exercise(g.play(p), yes)
  assert.equal(g.runner.tags, 0)
  assert.deepEqual(g.runner.hand, [p])
})

test('NRDB 593 · Citadel Sanctuary removes a tag at turn end, Thunder Art Gallery installs and Autoscripter grants a click', () => {
  const g = runner()
  install(g, 'autoscripter')
  install(g, 'thunder_art_gallery')
  install(g, 'citadel_sanctuary')
  g.runner.tags = 1
  g.runner.clicks = 0
  const t = add(g, 'corroder')
  exercise(g.emit('turnEnd'), d => (d.traceBid ? (d.side === 'runner' ? 3 : 0) : pick(d, t)))
  assert.equal(g.runner.tags, 0)
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.clicks, 1)
})

test('NRDB 855 · Labor Rights can recycle Strike Fund after receiving its trash reward', () => {
  const g = runner(),
    p = add(g, 'labor_rights'),
    t = add(g, 'strike_fund', 'deck')
  exercise(g.play(p), d => (d.options.some(o => o.card === t.uid) ? pick(d, t) : yes(d)))
  assert.equal(g.runner.credits, 32 - p.card.cost!)
  assert.notEqual(t.zone, 'discard')
  assert.equal(g.runner.hand.length, 1)
  assert.ok(p.marks.removed)
})

test('NRDB 950 · Slipstream redirection does not erase Kakugo’s pending pass damage', () => {
  const g = runner(),
    ice = live(g, 'kakugo', 'rd'),
    target = live(g, 'ice_wall', 'hq')
  const p = install(g, 'slipstream'),
    t = add(g, 'sure_gamble'),
    r = run(g)
  r.ice = ice
  exercise(g.emit('passIce', ice), d => (d.options.some(o => o.card === target.uid) ? pick(d, target) : pass(d)))
  assert.equal(p.zone, 'discard')
  assert.equal(r.server, 'hq')
  assert.equal(t.zone, 'discard')
})

test('NRDB 963 · Career Fair reduces payment but not the chosen X on Angel Arena', () => {
  const g = runner(),
    t = add(g, 'angel_arena')
  exercise(g.play(add(g, 'career_fair')), d => pick(d, t, '5₡'))
  assert.equal(t.counters.power, 5)
  assert.equal(g.runner.credits, 28)
})

test('NRDB 1099 · Film Critic cancels Fetal AI damage and only hosts one agenda', () => {
  const g = runner(),
    p = install(g, 'film_critic'),
    t = add(g, 'fetal_ai')
  exercise(g.makeRun('hq'), yes)
  assert.equal(t.host, p)
  assert.ok(!g.flags.steal)
  const other = add(g, 'hostile_takeover')
  exercise(g.makeRun('hq'), yes)
  assert.equal(t.host, p)
  assert.equal(other.zone, 'scored')
  const stolen = g.flags.steal
  use(g, p)
  assert.equal(t.zone, 'scored')
  assert.equal(g.flags.steal, stolen)
})

test('NRDB 1115 · The Supplier installs Daily Casts too late to pay out at that turn start', () => {
  const g = runner(),
    p = install(g, 'the_supplier'),
    t = add(g, 'daily_casts')
  use(g, p, d => pick(d, t))
  exercise(g.emit('turnStart'), d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 29)
  g.serial += 2
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.credits, 31)
})

test('NRDB 1116 · Order of Sol rewards an empty pool while paying for Sure Gamble', () => {
  const g = runner()
  install(g, 'order_of_sol')
  g.runner.credits = 5
  exercise(g.play(add(g, 'sure_gamble')))
  assert.equal(g.runner.credits, 10)
})

test('NRDB 1127 · Recon still offers jack out after passing an unrezzed outer ice', () => {
  const g = runner(),
    inner = live(g, 'enigma', 'hq')
  install(g, 'ice_wall', 'hq')
  let chose = false
  exercise(g.play(add(g, 'recon')), d => {
    if (d.options.some(o => o.label === 'HQ')) return pick(d, 'HQ')
    if (g.run?.ice === inner && g.run.phase === 'encounter-ice' && d.options.some(o => o.answer)) {
      chose = true
      return yes(d)
    }
    return pass(d)
  })
  assert.ok(chose)
  assert.ok(!g.flags['success:hq'])
})

test('NRDB 1129 · Eureka can install Unity even though the discount exceeds its cost', () => {
  const g = runner(),
    t = add(g, 'unity', 'deck'),
    p = add(g, 'eureka')
  exercise(g.play(p), d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(g.runner.credits, 30 - p.card.cost!)
})

test('NRDB 1273 · Scavenge can reinstall the same Devadatta Drone with fresh counters', () => {
  const g = runner(),
    t = install(g, 'devadatta_drone')
  t.counters.power = 0
  exercise(g.play(add(g, 'scavenge')), d => pick(d, t))
  assert.equal(t.zone, 'installed')
  assert.equal(t.counters.power, 2)
})

test('NRDB 1274 · Same Old Thing excludes priority events even as the first action', () => {
  const g = runner(),
    p = install(g, 'same_old_thing'),
    t = add(g, 'peace_in_our_time', 'discard')
  add(g, 'sure_gamble', 'discard')
  use(g, p, d => {
    assert.ok(!d.options.some(o => o.card === t.uid))
    return 0
  })
  assert.equal(g.runner.credits, 34)
})

test('NRDB 1280 · Personal Workshop trashes an impossible Parasite and uninstalled hosted cards', () => {
  const g = runner(),
    p = install(g, 'personal_workshop'),
    t = add(g, 'parasite')
  use(g, p, d => pick(d, t))
  assert.equal(t.host, p)
  assert.equal(t.counters.power, 2)
  for (let i = 0; i < 2; i++) use(g, p, d => pick(d, t), 1)
  assert.equal(t.zone, 'discard')
  const hardware = add(g, 'desperado')
  use(g, p, d => pick(d, hardware))
  assert.equal(hardware.host, p)
  exercise(g.trash(p))
  assert.equal(hardware.zone, 'discard')
  assert.ok(!hardware.counters.power)
})

test('NRDB 1336 · Perfect Recall cannot protect unseen HQ cards from Clan Vengeance', () => {
  const g = runner(),
    p = install(g, 'clan_vengeance'),
    t = add(g, 'pad_campaign')
  run(g).protectedTitles = new Map([[t.id, 'perfect_recall']])
  p.counters.power = 1
  use(g, p)
  assert.equal(t.zone, 'discard')
})

test('NRDB 1397 · Account Siphon can be declined and is unavailable on a redirected run', () => {
  const g = runner(),
    p = add(g, 'account_siphon'),
    t = add(g, 'hostile_takeover')
  exercise(g.play(p), pass)
  assert.equal(t.zone, 'scored')
  assert.equal(g.runner.tags, 0)
  const r = run(g)
  r.source = p
  r.successful = true
  assert.ok(!registry[p.id].when!.replaceBreach!(g, p))
})

test('NRDB 1398 · Bank Job pays a successful run on a remote with an empty root', () => {
  const g = runner(),
    p = install(g, 'bank_job'),
    ice = install(g, 'ice_wall', 'new')
  exercise(g.makeRun(ice.server!), d => (d.options[0].mode === 'breach' ? d.options.findIndex(o => o.mode === 8) : pass(d)))
  assert.equal(g.runner.credits, 38)
  assert.equal(p.zone, 'discard')
})

test('NRDB 1399 · Demolition Run can trash an agenda instead of stealing it', () => {
  const g = runner(),
    t = add(g, 'hostile_takeover')
  exercise(g.play(add(g, 'demolition_run')), d => {
    if (d.options.some(o => o.label === 'HQ')) return pick(d, 'HQ')
    const i = d.options.findIndex(o => o.access === 'trash')
    return i < 0 ? pass(d) : i
  })
  assert.equal(t.zone, 'discard')
  assert.equal(g.runner.scored.length, 0)
})

test('NRDB 288 · During a live HQ access the Runner can prevent net damage and keep the tag', () => {
  const g = fixture()
  start(g)
  for (const p of [...g.corp.hand]) g.move(p, 'deck')
  add(g, 'snare')
  install(g, 'no_one_home')
  const e = add(g, 'account_siphon')
  g.corp.credits = 20
  g.corp.clicks = 1
  step(g, 'credit')
  step(g, 'end-turn')
  for (let i = 0; i < 15 && (g.active !== 'runner' || g.project('runner').phase !== 'action'); i++) {
    const v = g.project(g.actingSeat)
    g.apply(v.side, v.actions[0].key)
  }
  const before = g.runner.hand.length
  step(g, 'play', e)
  let choice = false
  for (let i = 0; i < 30 && g.run; i++) {
    const v = g.project(g.actingSeat)
    const damage = v.actions.find(o => /3 net damage/.test(o.label))
    if (damage) choice = true
    const action = damage ?? v.actions.find(o => o.kind === 'continue' || /Breach HQ/.test(o.label)) ?? v.actions[0]
    g.apply(v.side, action.key)
  }
  assert.ok(choice)
  assert.equal(g.run, undefined)
  assert.equal(g.runner.tags, 1)
  assert.equal(g.runner.hand.length, before - 1)
})

test('NRDB 593 · After Forger avoids the tag, a new Network interrupts Snare but Sports Hopper has no draw window', () => {
  for (const id of ['bio_modeled_network', 'sports_hopper']) {
    const g = runner()
    const f = install(g, 'forger')
    install(g, 'thunder_art_gallery')
    const t = add(g, id)
    add(g, 'sure_gamble')
    const snare = add(g, 'snare')
    const access = () => exercise(registry.snare.ambush!(g, snare), d => pick(d, t))
    if (id === 'sports_hopper') {
      assert.throws(access, () => g.winCondition === 'flatline')
      assert.equal(t.zone, 'installed')
    } else {
      access()
      assert.equal(t.zone, 'discard')
      assert.equal(g.runner.hand.length, 0)
    }
    assert.equal(f.zone, 'discard')
    assert.equal(g.runner.tags, 0)
  }
})

test('NRDB 593 · Saving after avoiding Snare’s tag preserves the Gallery choice and pending net damage', () => {
  for (const accept of [true, false]) {
    const g = fixture(true)
    g.active = 'runner'
    const forger = install(g, 'forger')
    install(g, 'thunder_art_gallery')
    start(g)
    for (const p of [...g.corp.hand, ...g.runner.hand]) g.move(p, 'deck')
    add(g, 'snare')
    const network = add(g, 'bio_modeled_network')
    add(g, 'sure_gamble')
    const credits = g.corp.credits
    g.apply('runner', g.project('runner').actions.find(o => o.label === 'Run HQ')!.key)
    for (let n = 0; n < 10 && g.decisionState().choice.card !== 'snare'; n++) step(g, 'continue')
    for (const card of ['snare', 'forger']) {
      assert.equal(g.decisionState().choice.card, card)
      g.apply(g.actingSeat, g.project(g.actingSeat).actions.find(o => o.answer)!.key)
    }
    assert.equal(forger.zone, 'discard')
    assert.equal(g.decisionState().choice.card, 'thunder_art_gallery')
    const restored = reopen(g)
    const key = g.project('runner').actions.find(o => accept ? o.card === network.uid : o.kind === 'choice')!.key
    for (const game of [g, restored]) {
      game.apply('runner', key)
      if (accept) {
        assert.equal(game.decisionState().choice.card, 'bio_modeled_network')
        game.apply('runner', game.project('runner').actions.find(o => o.answer)!.key)
        assert.equal(game.runner.hand.length, 0)
        assert.ok(game.runner.discard.some(p => p.uid === network.uid))
        assert.equal(game.winner, undefined)
        assert.equal(game.decisionState().choice.choose, 'access-card')
      } else {
        assert.equal(game.winCondition, 'flatline')
      }
      assert.equal(game.runner.tags, 0)
      assert.equal(game.corp.credits, credits - 4)
    }
    assert.deepEqual(restored.frame(), g.frame())
  }
})

test('NRDB 328 · Installing Hades Shard instead of breaching Archives skips Divide and Conquer’s extra breaches', () => {
  const g = runner()
  const shard = add(g, 'hades_shard')
  add(g, 'hostile_takeover')
  add(g, 'hostile_takeover', 'deck')
  exercise(g.play(add(g, 'divide_and_conquer')), yes)
  assert.equal(shard.zone, 'installed')
  assert.ok(g.flags['success:archives'])
  for (const server of ['hq', 'rd', 'archives']) assert.ok(!g.flags['breach:' + server])
  assert.equal(g.runner.points, 0)
})

test('NRDB 339 · DJ Fenris hosting Smoke gains a non-stealth icebreaker credit starting next turn', () => {
  const g = runner()
  const p = add(g, 'dj_fenris')
  const breaker = install(g, 'corroder')
  exercise(g.install(p, undefined, Infinity), d => pick(d, /Smoke/))
  assert.equal(g.hosted(p)[0].id, 'ele_smoke_scovak_cynosure_of_the_net')
  assert.ok(!p.counters.credit)
  assert.ok(!g.subtype(p, 'stealth'))
  exercise(g.beginTurn('runner', g.runner), pass)
  assert.equal(p.counters.credit, 1)
  assert.ok(!g.hosted(p)[0].counters.credit)
  assert.equal(g.money('runner', 'ability', breaker), g.runner.credits + 1)
  assert.equal(g.money('runner', 'stealth', breaker), 0)
})
