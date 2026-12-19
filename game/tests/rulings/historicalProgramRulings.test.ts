import { derez } from "../../engine/cards/shared/extras.ts"
import assert from 'node:assert/strict'
import test from 'node:test'
import { registry } from '../../registry.ts'
import { cardAbilities } from '../../engine/actions.ts'
import { add, dynamic, fixture, fire, next, options, play, put, rez, run, use } from './rigCases.ts'
import { pick, scored, agenda } from './corpRulingsHelpers.ts'

test('NRDB 2 3 4 567 · Femme bypasses stronger ice with Cyberfeeder but both installations must still match', () => {
  for (const reinstalled of ['none', 'ice', 'program']) {
    const g = fixture(), ice = rez(g, 'tollbooth'), alt = rez(g, 'bastion', 'rd')
    put(g, 'cyberfeeder')
    const p = put(g, 'femme_fatale', undefined, d => pick(d, ice))
    if (reinstalled === 'ice') {
      play(g.uninstall(ice, 'hand')); play(g.install(ice, 'hq', Infinity)); play(g.rez(ice, Infinity))
    } else if (reinstalled === 'program') {
      play(g.uninstall(p, 'hand')); play(g.install(p, undefined, Infinity), d => pick(d, alt))
    }
    g.runner.credits = 0
    play(g.makeRun('hq'))
    assert.equal(!!g.flags.success, reinstalled === 'none')
  }
})

test('NRDB 6 7 583 · Tollbooth forces full payment or ends the run except on bypass', () => {
  for (const n of [2, 3, 4]) {
    const g = fixture()
    rez(g, 'tollbooth'); g.runner.credits = n
    play(g.makeRun('hq'))
    assert.equal(g.runner.credits, n < 3 ? n : n - 3)
    assert.ok(!g.flags.success)
  }
  for (const id of ['tollbooth', 'funhouse']) {
    const g = fixture(), job = add(g, 'inside_job')
    rez(g, id)
    play(g.play(job))
    assert.equal(g.runner.credits, 30 - job.card.cost!)
    assert.equal(g.runner.tags, 0)
    assert.ok(g.flags.success)
  }
})

test('NRDB 13 · Unrezzed Mother Goddess only has Mythic', () => {
  const g = fixture(), p = put(g, 'mother_goddess', 'hq')
  rez(g, 'vanilla', 'rd')
  assert.ok(g.subtype(p, 'mythic'))
  assert.ok(!g.subtype(p, 'barrier'))
  play(g.rez(p, Infinity))
  assert.ok(g.subtype(p, 'barrier'))
})

test('NRDB 24 · Wormhole resolves Data Raven’s trace on Data Raven', () => {
  const g = fixture(), w = rez(g, 'wormhole'), r = rez(g, 'data_raven', 'rd')
  run(g, w)
  fire(g, w)
  assert.equal(r.counters.power, 1)
  assert.ok(!w.counters.power)
})

test('NRDB 30 967 · Eater still flips Archives and triggers Aumakua without stealing', () => {
  const g = fixture(), agenda = add(g, 'hostile_takeover', 'discard')
  agenda.faceup = false
  const p = put(g, 'eater'), a = put(g, 'aumakua')
  rez(g, 'vanilla', 'archives')
  play(g.makeRun('archives'), d => d.options.some(o => o.card === p.uid && o.kind === 'dynamic-ability') ? dynamic(d) : next(d))
  assert.equal(a.counters.virus, 1)
  assert.ok(agenda.faceup)
  assert.equal(agenda.zone, 'discard')
})

test('NRDB 121 · Fester taxes a successful Macrophage purge even if there are no viruses', () => {
  const g = fixture(), m = rez(g, 'macrophage')
  put(g, 'fester'); run(g, m); fire(g, m)
  assert.equal(g.corp.credits, 28)
})

test('NRDB 1080 1085 1093 164 165 166 · A Deva may swap with another copy at capacity, trashing its hardware', () => {
  for (const id of ['sadyojata', 'vamadeva', 'aghora']) {
    const g = fixture(), a = put(g, id), b = add(g, id), touch = put(g, 'the_personal_touch')
    while (g.memory() < g.maxMemory()) put(g, 'mimic')
    const count = g.rig.length
    use(g, a)
    assert.equal(a.zone, 'hand'); assert.equal(b.zone, 'installed')
    assert.equal(touch.zone, 'discard')
    assert.equal(g.rig.length, count - 1)
  }
})

test('NRDB 165 164 166 · Devas count broken subs, distinct subtypes and printed rez cost', () => {
  for (const [id, target, identity] of [
    ['vamadeva', 'tyrant', 'reina_roja_freedom_fighter'],
    ['sadyojata', 'viper', 'rielle_kit_peddler_transhuman'],
    ['aghora', 'bastion', 'reina_roja_freedom_fighter'],
  ]) {
    const g = fixture(undefined, identity), p = put(g, id), ice = rez(g, target)
    ice.counters.advancement = 2
    const r = run(g, ice); r.phase = 'encounter-ice'; r.boosts[p.uid] = 10
    if (id === 'vamadeva') r.subs[0].broken = true
    if (id === 'sadyojata') r.boosts['type:code gate'] = 1
    assert.ok(!cardAbilities(g, 'runner', { phase: r.phase }).some(o => o.card === p.uid && o.breakCount))
  }
})

test('NRDB 154 · Harvester discards even with an empty stack and a negative hand size', () => {
  const g = fixture(), ice = rez(g, 'harvester')
  g.runner.deck = []; add(g, 'sure_gamble')
  g.runner.core = 6
  run(g, ice); fire(g, ice)
  assert.equal(g.runner.hand.length, 0)
  assert.ok(!g.winner)
})

test('NRDB 231 1267 · Jesminder cannot bypass Authenticator until mandatory tag avoidance is spent', () => {
  const g = fixture(undefined, 'jesminder_sareen_girl_behind_the_curtain'), ice = rez(g, 'authenticator')
  const r = run(g, ice)
  play(g.encounterIce(ice))
  assert.ok(!r.flags.bypass)
  const fresh = run(g, ice)
  play(g.tag(1))
  assert.equal(g.runner.tags, 0)
  play(g.encounterIce(ice))
  assert.equal(g.runner.tags, 1)
  assert.ok(fresh.flags.bypass)
})

test('NRDB 251 · Flashbang cannot derez a stronger sentry', () => {
  const g = fixture(), p = put(g, 'flashbang'), r = run(g, rez(g, 'janus_1_0'))
  r.phase = 'encounter-ice'
  assert.ok(!options(g, p, r.phase).length)
  r.boosts[p.uid] = 10; use(g, p, r.phase)
  assert.ok(!r.ice!.rezzed)
})

test('NRDB 331 · Negative strength still must match the ice', () => {
  const g = fixture(), ice = rez(g, 'quandary'), p = put(g, 'cradle')
  for (let n = 0; n < 6; n++) add(g, 'sure_gamble')
  assert.equal(g.strength(p), -1)
  const r = run(g, ice); r.phase = 'encounter-ice'
  const allowed = () => cardAbilities(g, 'runner', { phase: r.phase }).some(o => o.card === p.uid && o.breakCount)
  assert.ok(!allowed())
  r.boosts[ice.uid] = -1
  assert.ok(allowed())
})

test('NRDB 203 338 · Lovegood blanks Mammon at turn end but cannot cancel Algernon’s delayed effect', () => {
  for (const id of ['algernon', 'mammon']) {
    const g = fixture(), p = put(g, id), dr = put(g, 'dr_lovegood')
    play(registry[id].on!.turnStart(g, p), () => id === 'mammon' ? 2 : 0)
    play(registry[dr.id].on!.turnStart(g, dr), d => pick(d, p))
    play(g.emit('turnEnd'))
    if (id === 'mammon') assert.equal(p.counters.power, 2)
    else assert.equal(p.zone, 'discard')
  }
})

test('NRDB 249 · God of War’s two counters cost an unavoidable tag', () => {
  const g = fixture(), war = put(g, 'god_of_war'), decoy = put(g, 'decoy')
  play(g.emit('turnStart'))
  assert.equal(war.counters.virus, 2)
  assert.equal(g.runner.tags, 1)
  assert.equal(decoy.zone, 'installed')
})

test('NRDB 257 284 · Data Loop moves the only grip card, whereas Jua needs two installed cards', () => {
  const g = fixture(), ice = rez(g, 'data_loop'), one = add(g, 'sure_gamble'), p = put(g, 'mimic')
  run(g, ice); play(g.encounterIce(ice))
  assert.equal(g.runner.deck[0], one)
  fire(g, rez(g, 'jua'))
  assert.equal(p.zone, 'installed')
})

test('NRDB 274 301 · Mganga trashes itself on either bid and Sadaka does so even without HQ', () => {
  for (const bid of [0, 1]) {
    const g = fixture(), ice = rez(g, 'mganga')
    add(g, 'sure_gamble'); add(g, 'sure_gamble')
    run(g, ice)
    fire(g, ice, 0, d => d.side === 'corp' ? bid : 0)
    assert.equal(g.runner.hand.length, 1 - bid)
    assert.equal(ice.zone, 'discard')
    const s = rez(g, 'sadaka')
    fire(g, s, 1)
    assert.equal(s.zone, 'discard')
  }
})

test('NRDB 303 317 · Oduduwa counts its new advancement. Unrezzed Masvingo adds no Cortez tax', () => {
  const g = fixture(), a = rez(g, 'oduduwa'), b = put(g, 'masvingo', 'rd')
  put(g, 'hernando_cortez')
  a.counters.advancement = 2
  run(g, a)
  play(g.encounterIce(a), d => d.options.some(o => o.card === b.uid) ? pick(d, b) : next(d))
  assert.equal(b.counters.advancement, 3)
  const pool = g.corp.credits
  play(g.rez(b))
  assert.equal(g.corp.credits, pool - b.card.cost!)
})

test('NRDB 359 · Mlinzi needs the full stack payment to avoid damage', () => {
  const g = fixture(), ice = rez(g, 'mlinzi')
  g.runner.deck.length = 3
  for (let n = 0; n < 3; n++) add(g, 'sure_gamble')
  run(g, ice); fire(g, ice, 2)
  assert.equal(g.runner.deck.length, 3)
  assert.equal(g.runner.hand.length, 0)
})

test('NRDB 570 942 943 · Magnet mutes Saci on rez but Saci and Egret work on unrezzed ice', () => {
  const g = fixture(), ice = put(g, 'magnet', 'hq')
  put(g, 'saci')
  const before = g.runner.credits
  play(g.rez(ice, Infinity))
  assert.equal(g.runner.credits, before)
  put(g, 'egret')
  play(derez(g, ice))
  assert.equal(g.runner.credits, before + 3)
  for (const s of ['sentry', 'barrier', 'code gate']) assert.ok(g.subtype(ice, s))
})

test('NRDB 192 1400 1401 · Parasite needs ice, still grows on a derezzed host and is muted upon moving to Magnet', () => {
  const g = fixture(), w = rez(g, 'bastion'), m = put(g, 'magnet', 'rd')
  const existing = put(g, 'datasucker'), djinn = put(g, 'djinn')
  const paras = put(g, 'parasite', undefined, d => {
    assert.ok(!d.options.some(o => o.card === djinn.uid)); return pick(d, w)
  })
  assert.ok(!existing.host)
  play(derez(g, w))
  paras.counters.virus = 3
  play(g.emit('turnStart'))
  assert.equal(paras.counters.virus, 4)
  assert.equal(w.zone, 'installed')
  play(g.rez(m, Infinity), d => pick(d, paras))
  assert.equal(paras.host, m)
  assert.equal(m.zone, 'installed')
  assert.equal(g.strength(m), m.card.strength)
})

test('NRDB 464 1263 · During Archangel access Leech can weaken the ice but Datasucker needs it rezzed', () => {
  const g = fixture(), leech = put(g, 'leech'), sucker = put(g, 'datasucker')
  leech.counters.virus = sucker.counters.virus = 1
  const ice = add(g, 'archangel', 'deck')
  run(g, undefined, 'rd')
  let tested = false
  play(g.access(ice), d => {
    if (d.phase === 'encounter-ice' && d.side === 'runner' && !tested) {
      tested = true
      assert.ok(d.options.some(o => o.card === leech.uid))
      assert.ok(!d.options.some(o => o.card === sucker.uid))
      return pick(d, leech)
    }
    return next(d)
  })
  assert.ok(tested)
  assert.equal(sucker.counters.virus, 1)
})

test('NRDB 588 589 590 591 · Sneakdoor survives trash, checks Crisium twice and starts on Archives', () => {
  for (const grid of ['hq', 'archives', 'none']) {
    const g = fixture(), sneak = put(g, 'sneakdoor_beta')
    put(g, 'red_team')
    if (grid !== 'none') rez(g, 'crisium_grid', grid)
    rez(g, 'grim', 'archives')
    use(g, sneak)
    assert.equal(sneak.zone, 'discard')
    assert.equal(!!g.flags.success, grid === 'none')
    assert.ok(g.flags['breach:' + (grid === 'archives' ? 'archives' : 'hq')])
    assert.ok(g.flags['ran:archives'])
    assert.ok(!g.flags['ran:hq'])
  }
})

test('NRDB 1404 · A second Net Shield cannot prevent a later hit in the same turn', () => {
  const g = fixture()
  put(g, 'net_shield'); put(g, 'net_shield'); add(g, 'sure_gamble')
  play(g.damage(1, 'net'))
  assert.equal(g.runner.hand.length, 1)
  play(g.damage(1, 'net'))
  assert.equal(g.runner.hand.length, 0)
})

test('NRDB 298 · Consume empties Hivemind too, then gains virus counters before Apocalypse turns it facedown', () => {
  const g = fixture(), c = put(g, 'consume'), h = put(g, 'hivemind')
  c.counters.virus = h.counters.virus = 2
  use(g, c)
  assert.equal(g.runner.credits, 38)
  assert.ok(!c.counters.virus && !h.counters.virus)
  rez(g, 'vanilla')
  play(registry.apocalypse.play!(g, add(g, 'apocalypse')))
  assert.equal(c.counters.virus, 1)
  assert.ok(!c.faceup)
})

test('NRDB 270 · Puffer cannot remain on Omni-drive after increasing memory cost', () => {
  const g = fixture(), h = put(g, 'omni_drive'), p = put(g, 'puffer', undefined, d => pick(d, h))
  assert.equal(p.host, h)
  use(g, p)
  assert.equal(p.zone, 'discard')
})

test('NRDB 336 · Moving Ika with Flame-out credits leaves nothing there to trash at turn end', () => {
  const g = fixture(), h = put(g, 'flame_out'), ice = rez(g, 'tithe')
  const p = put(g, 'ika', undefined, d => pick(d, h))
  assert.equal(p.host, h)
  g.runner.credits = 0
  use(g, p)
  play(g.emit('turnEnd'))
  assert.ok(h.counters.credit < 9)
  assert.equal(p.host, ice)
})

test('NRDB 1121 572 1248 · Pawn alone may share a Magnet, Knight cannot step only one position inward', () => {
  const g = fixture(), a = rez(g, 'vanilla'), m = rez(g, 'magnet'), b = rez(g, 'vanilla')
  const k = put(g, 'knight'), r = put(g, 'rook'), p = put(g, 'pawn')
  use(g, k, 'action', d => pick(d, b))
  use(g, k, 'action', d => {
    assert.ok(!d.options.some(o => o.card === m.uid))
    return pick(d, a)
  })
  assert.equal(k.host, a)
  use(g, r, 'action', d => pick(d, m))
  use(g, p, 'action', d => pick(d, b))
  play(g.makeRun('rd'))
  assert.equal(p.host, m)
  assert.equal(r.host, m)
  const another = put(g, 'bishop'); g.runner.clicks = 1
  use(g, another, 'action', d => {
    assert.ok(!d.options.some(o => o.card === m.uid))
    return pick(d, b)
  })
  assert.equal(another.host, b)
})

test('NRDB 1255 · Keyhole still replaces the breach after Grim trashes it and trashes the card faceup', () => {
  const g = fixture(), p = put(g, 'keyhole'), t = g.corp.deck[0]
  rez(g, 'grim', 'rd')
  use(g, p, 'action', d => d.focus === p ? pick(d, t) : next(d))
  assert.equal(p.zone, 'discard')
  assert.equal(t.zone, 'discard')
  assert.equal(t.faceup, true)
})

test('NRDB 1261 · Endless Hunger cannot break a conditional end-the-run', () => {
  for (const id of ['diviner', 'ballista', 'quandary']) {
    const g = fixture(), p = put(g, 'endless_hunger'), r = run(g, rez(g, id))
    r.phase = 'encounter-ice'; r.boosts[p.uid] = 20
    assert.equal(!!options(g, p, r.phase).length, id === 'quandary')
  }
})

test('NRDB 1284 · Sensei adds one final subroutine per piece of ice', () => {
  const g = fixture()
  rez(g, 'spiderweb'); rez(g, 'spiderweb'); rez(g, 'sensei')
  put(g, 'corroder')
  play(g.makeRun('hq'), dynamic)
  assert.ok(g.flags.success)
  assert.equal(g.runner.credits, 22)
})

test('NRDB 1393 · Chum has no target after jack out and punishes only an incompletely broken next encounter', () => {
  for (const choice of ['jack', 'stop', 'break']) {
    const g = fixture(), p = put(g, 'corroder')
    rez(g, 'wall_of_static'); rez(g, 'chum')
    for (let i = 0; i < 3; i++) add(g, 'sure_gamble')
    play(g.makeRun('hq'), d => {
      if (choice === 'jack' && d.options.some(o => /^Jack out/.test(o.label))) return pick(d, /^Jack out/)
      return choice === 'break' && d.options.some(o => o.card === p.uid && o.kind === 'dynamic-ability') ? dynamic(d) : next(d)
    })
    assert.equal(g.runner.hand.length, choice === 'stop' ? 0 : 3)
    assert.equal(g.runner.credits, choice === 'break' ? 26 : 30)
  }
})

test('NRDB 571 · Paricia loads two recurring credits usable for trashing assets only', () => {
  const g = fixture(), p = put(g, 'paricia'), a = put(g, 'pad_campaign', 'new')
  g.runner.credits = 0
  assert.equal(g.money('runner', 'trash', a), 2)
  assert.equal(g.money('runner', 'trash', put(g, 'crisium_grid', 'hq')), 0)
  play(g.fund('runner', 2, { purpose: 'trash', target: a }))
  assert.ok(!p.counters.credit)
})

test('NRDB 287 · RNG Key pays on the first central success, not the next other central', () => {
  const g = fixture()
  put(g, 'rng_key')
  add(g, 'hedge_fund')
  for (const site of ['rd', 'hq']) play(g.makeRun(site), d => d.options.some(o => o.label === '5') ? pick(d, '5') : next(d))
  assert.equal(g.runner.credits, 33)
})

test('NRDB 827 · Gatekeeper must shuffle even when drawing and returning nothing', () => {
  const g = fixture(), p = rez(g, 'gatekeeper'), order = [...g.corp.deck]
  fire(g, p)
  assert.equal(g.corp.hand.length, 0)
  assert.notDeepEqual(g.corp.deck, order)
})

test('NRDB 347 467 · Zahya counts a zero-counter Otoroshi access even on a failed HQ run', () => {
  const g = fixture(undefined, 'zahya_sadeghi_versatile_smuggler')
  const target = put(g, 'hostile_takeover', 'new')
  rez(g, 'vanilla'); rez(g, 'otoroshi')
  play(g.makeRun('hq'), d => d.options.some(o => o.card === target.uid || o.label === 'Access')
    ? pick(d, target, 'Access') : next(d))
  assert.equal(target.zone, 'scored')
  assert.ok(!g.flags.success)
  assert.equal(g.runner.credits, 31)
})

test('NRDB 290 931 · Bypassed Anansi does encounter-end damage unless Capybara derezzes it first', () => {
  for (const cap of [false, true]) {
    const g = fixture(), ice = rez(g, 'anansi')
    put(g, 'hunting_grounds')
    if (cap) put(g, 'capybara')
    for (let n = 0; n < 4; n++) add(g, 'sure_gamble')
    play(g.play(add(g, 'inside_job')))
    assert.equal(g.runner.hand.length, cap ? 4 : 1)
    assert.equal(ice.rezzed, !cap)
  }
})

test('NRDB 241 · Loki freezes copied subroutines before becoming NEXT and cannot copy a separate definition of X', () => {
  for (const id of ['next_gold', 'next_silver', 'next_opal']) {
    const g = fixture(), loki = rez(g, 'loki'), donor = rez(g, id, 'rd'), p = put(g, 'mimic')
    const r = run(g, loki); r.phase = 'encounter-ice'
    play(registry.loki.encounter!(g, loki))
    assert.ok(g.subtype(loki, 'next'))
    if (id === 'next_gold') {
      fire(g, loki, 0); fire(g, loki, 1)
      assert.ok(!g.winner)
      assert.equal(p.zone, 'installed')
    } else {
      assert.equal(g.subs(loki).length, 2)
      assert.equal(g.subs(donor).length, 2)
      rez(g, 'next_bronze')
      assert.equal(g.subs(loki).length, 2)
    }
  }
  for (const stack of [1, 2]) {
    const g = fixture(), ice = rez(g, 'loki'), r = run(g, ice)
    g.runner.deck.length = stack
    fire(g, ice)
    assert.equal(!!r.ended, stack === 1)
  }
})

test('NRDB 320 · Copied Mausolus tests Loki’s own advancement', () => {
  for (const n of [0, 3]) {
    const g = fixture(), l = rez(g, 'loki'), m = rez(g, 'mausolus', 'rd')
    l.counters.advancement = n; m.counters.advancement = 3 - n
    const r = run(g, l); r.phase = 'encounter-ice'
    play(registry.loki.encounter!(g, l))
    fire(g, l, 2)
    assert.equal(g.runner.tags, 1)
    assert.equal(!!r.ended, n === 3)
  }
})

test('NRDB 342 594 · Wormhole resolves Meridian but Loki copies it, changing which ice scores', () => {
  for (const id of ['wormhole', 'loki']) {
    const g = fixture(), a = rez(g, id), b = rez(g, 'meridian', 'rd')
    const r = run(g, a); r.phase = 'encounter-ice'
    if (id === 'loki') play(registry.loki.encounter!(g, a))
    fire(g, a)
    assert.ok(g.runner.scored.includes(id === 'loki' ? a : b))
    assert.equal(g.corp.credits, 30)
    assert.ok(!r.ended)
  }
})

test('NRDB 860 866 · Banner allows declining a subroutine cost while leaving the other effects intact', () => {
  for (const id of ['meridian', 'endless_eula']) {
    const g = fixture(), b = put(g, 'banner'), ice = rez(g, id), r = run(g, ice)
    r.phase = 'encounter-ice'
    use(g, b, r.phase)
    for (const s of g.subs(ice)) play(g.fireSub(ice, s), () => 1)
    assert.equal(ice.zone, 'installed')
    assert.equal(g.corp.credits, id === 'meridian' ? 34 : 30)
    assert.equal(g.runner.credits, 28)
    assert.ok(!r.ended)
  }
})

test('NRDB 49 · Wormhole installs inward of Bloom on Bloom’s server', () => {
  const g = fixture(), w = rez(g, 'wormhole'), b = rez(g, 'bloom', 'rd'), t = add(g, 'ice_wall')
  run(g, w)
  fire(g, w, 0, d => pick(d, t, /inward|inner/, 'Decline'))
  assert.deepEqual(g.servers.find(s => s.id === 'rd')!.ice.map(q => q.id), [t.id, b.id])
})

test('NRDB 113 970 · Wormhole’s Mind Game can move to Mind Game’s server and permits a paid jack out', () => {
  const g = fixture(), w = rez(g, 'wormhole'), m = rez(g, 'mind_game', 'rd'), t = put(g, 'mimic')
  const r = run(g, w)
  fire(g, w, 0, d => d.options[0].pickPurpose === 'psiBid' ? +(d.side === 'corp') : pick(d, m, /R&D/, t, 'Yes'))
  assert.ok(r.ended)
  assert.equal(r.server, 'rd')
  assert.equal(g.runner.deck.at(-1), t)
})

test('NRDB 256 972 · Metamorph cannot swap Bamboo Dome out of R&D', () => {
  const g = fixture(), m = rez(g, 'metamorph'), d = put(g, 'bamboo_dome', 'rd')
  put(g, 'prisec', 'hq')
  run(g, m)
  fire(g, m, 0, q => { assert.ok(!q.options.some(o => o.card === d.uid)); return next(q) })
  assert.equal(d.server, 'rd')
})

test('NRDB 243 · Declining Mirāju’s draw still shuffles one HQ card', () => {
  const g = fixture(), ice = rez(g, 'miraju'), q = add(g, 'hedge_fund')
  run(g, ice); fire(g, ice, 0, d => pick(d, q, 'No'))
  assert.equal(q.zone, 'deck')
  assert.equal(g.corp.hand.length, 0)
})

test('NRDB 307 938 · Laamb paints stronger ice too late to trigger Curupira or Paperclip', () => {
  const g = fixture(), ice = rez(g, 'lotus_field'), c = put(g, 'curupira')
  c.counters.power = 3
  put(g, 'laamb'); const h = add(g, 'paperclip', 'discard'), r = run(g, ice)
  play(g.encounterIce(ice))
  assert.equal(g.runner.credits, 28)
  assert.equal(h.zone, 'discard')
  assert.equal(c.counters.power, 3)
  assert.ok(r.ended)
})

test('NRDB 1257 · Paintbrush expires when a new turn begins even without a run', () => {
  const g = fixture(), ice = rez(g, 'quandary'), p = put(g, 'paintbrush')
  use(g, p, 'action', d => pick(d, ice, /barrier/i))
  assert.ok(g.subtype(ice, 'barrier'))
  g.serial++
  assert.ok(!g.subtype(ice, 'barrier'))
})

test('NRDB 1391 549 577 · Archer keeps Braintrust’s discount when forfeiting it. Send a Message ignores all costs', () => {
  const g = fixture(), ice = put(g, 'archer', 'hq')
  scored(g, 'braintrust').counters.agenda = 1
  play(g.rez(ice))
  assert.ok(ice.rezzed)
  assert.equal(g.corp.credits, 27)
  const other = put(g, 'archer', 'rd')
  play(g.score(agenda(g, 'send_a_message')), d => pick(d, other))
  assert.ok(other.rezzed)
  assert.equal(g.corp.scored.length, 1)
  assert.equal(g.corp.credits, 27)
})

test('NRDB 925 · Forfeiting an agenda on Archer rez drops the threat below S-Dobrado’s threshold', () => {
  const g = fixture(), ice = put(g, 'archer', 'hq')
  scored(g, 'braintrust'); scored(g, 'braintrust')
  rez(g, 'vanilla')
  play(g.play(add(g, 's_dobrado')), d => {
    if (d.side === 'corp' && d.options.some(o => o.card === ice.uid)) return pick(d, ice)
    return next(d)
  })
  assert.ok(ice.rezzed && !g.flags.success)
  assert.equal(g.corp.scored.length, 1)
})

test('NRDB 1388 · TMI can be rezzed again in the same approach after a tied trace', () => {
  const g = fixture(), ice = put(g, 'tmi', 'hq')
  let rezzes = 0
  play(g.makeRun('hq'), d => {
    const i = d.options.findIndex(o => o.card === ice.uid && o.kind === 'rez')
    if (i >= 0 && rezzes < 2) { rezzes++; return i }
    return d.side === 'runner' && d.options.length > 10 && rezzes === 1 ? 2 : next(d)
  })
  assert.equal(rezzes, 2)
  assert.ok(ice.rezzed && !g.flags.success)
})

test('NRDB 145 · Panchatantra offers real subtypes but excludes sentry, code gate and barrier', () => {
  const g = fixture(), ice = rez(g, 'ice_wall')
  put(g, 'panchatantra')
  run(g, ice)
  play(g.emit('encounter', ice), d => {
    assert.ok(d.options.every(o => !/^(sentry|code gate|barrier|unicorn)$/i.test(o.label)))
    return pick(d, /bioroid/i)
  })
  assert.ok(g.subtype(ice, 'bioroid'))
})

test('NRDB 475 · With Hivemind sharing one virus, ordering Cookbook first derezzes Tranquilizer’s host', () => {
  for (const first of ['cookbook', 'tranquilizer']) {
    const g = fixture(), ice = rez(g, 'vanilla')
    put(g, 'hivemind').counters.virus = 1
    put(g, 'cookbook')
    put(g, 'tranquilizer', undefined, d => d.prompt === 'Resolve which ability first?'
      ? d.options.findIndex(o => o.id === first) : next(d))
    assert.equal(ice.rezzed, first === 'tranquilizer')
  }
})

test('NRDB 173 · Brahman can save Faerie at encounter end when both broke subroutines', () => {
  const g = fixture(), b = put(g, 'brahman'), f = put(g, 'faerie'), ice = rez(g, 'cobra')
  const r = run(g, ice)
  r.subs.forEach((s, i) => { s.broken = true; s.by = i ? f : b })
  play(g.emit('encounterEnd', ice), d => d.prompt === 'Resolve which ability first?' ? pick(d, b) : pick(d, f))
  assert.equal(g.runner.deck[0], f)
})

test('NRDB 222 · Persephone mills one stack card for two R&D cards after two subroutines fire', () => {
  const g = fixture()
  rez(g, 'zed_1_0')
  put(g, 'persephone')
  play(g.makeRun('hq'))
  assert.deepEqual([g.runner.deck.length, g.corp.deck.length], [7, 6])
})

test('NRDB 239 · Breaking one of three suppressed Janus subroutines leaves the fourth live', () => {
  const g = fixture(), mass = put(g, 'mass_driver'), ice = rez(g, 'janus_1_0')
  add(g, 'sure_gamble')
  run(g, ice)
  play(g.emit('fullBreak', mass))
  play(g.encounterIce(ice), d => {
    const i = d.options.findIndex(o => o.card === ice.uid && o.breakCount)
    return i >= 0 && g.runner.clicks === 4 ? i : next(d)
  })
  assert.equal(g.runner.clicks, 3)
  assert.equal(g.runner.core, 1)
})

test('NRDB 354 · Passing one Formicary creates another approach for a second Formicary', () => {
  const g = fixture(), a = put(g, 'formicary', 'rd'), b = put(g, 'formicary', 'archives')
  for (let i = 0; i < 4; i++) add(g, 'sure_gamble')
  play(g.makeRun('hq'), d => d.options.some(o => /^Yes|suffer/i.test(o.label)) ? pick(d, /^Yes|suffer/i) : next(d))
  assert.ok(a.rezzed && b.rezzed)
  assert.ok(g.flags.success)
  assert.equal(g.runner.hand.length, 0)
})

test('NRDB 976 · Information Sifting replaces the breach, so SYNC BRE cannot omit the chosen pile’s last access', () => {
  const g = fixture(), a = add(g, 'hostile_takeover')
  add(g, 'hedge_fund')
  rez(g, 'sync_bre')
  play(g.play(add(g, 'information_sifting')), d => pick(d, a, /Finish|Decline|Stop/, /Pile 1/))
  assert.equal(a.zone, 'scored')
  assert.equal(g.runner.tags, 1)
})

test('NRDB 217 · Holmegaard only prevents the attacked breach and its replacement on a successful trace', () => {
  for (const tied of [false, true]) {
    const g = fixture(), ice = rez(g, 'holmegaard'), r = run(g, ice)
    fire(g, ice, 0, d => d.side === 'runner' && tied ? 4 : 0)
    assert.equal(!!r.flags.noBreach, !tied)
    assert.equal(!!r.flags.noAccess, !tied)
  }
})

test('NRDB 1128 · Afterimage bypass still passes the sentry and permits Copycat’s redirect', () => {
  const g = fixture(), p = put(g, 'copycat')
  put(g, 'ghost_runner'); put(g, 'afterimage'); rez(g, 'cobra'); rez(g, 'cobra', 'rd')
  play(g.makeRun('hq'))
  assert.equal(p.zone, 'discard')
  assert.ok(g.flags['success:rd'])
})

test('NRDB 1278 · Snitch can jack out at the outer ice even after Zaibatsu prevents the expose', () => {
  const g = fixture(), z = rez(g, 'zaibatsu_loyalty', 'new')
  put(g, 'vanilla', 'hq'); put(g, 'snitch')
  play(g.makeRun('hq'), d => d.focus === z ? pick(d, /Pay 1/) : next(d))
  assert.ok(!g.flags.success)
  assert.ok(g.corp.credits === 29 || z.zone === 'discard')
})

test('NRDB 356 348 828 964 965 · Only the original ice triggers pass abilities even when swapped away', () => {
  for (const id of ['thimblerig', 'quandary']) {
    const g = fixture(), ice = rez(g, id), b = rez(g, id === 'quandary' ? 'thimblerig' : 'vanilla', 'rd')
    const k = rez(g, 'kakugo', 'archives'), spare = add(g, 'kakugo'), p = put(g, 'inversificator')
    const r = run(g, ice)
    add(g, 'sure_gamble')
    r.subs[0].broken = true; r.subs[0].by = p
    play(g.emit('passIce', ice), d => {
      assert.ok(!d.options.some(o => o.card === spare.uid))
      return pick(d, d.side === 'runner' ? b : k)
    })
    assert.equal(g.runner.hand.length, 1)
    assert.equal(b.server, 'hq')
    assert.equal(ice.server, id === 'thimblerig' ? 'archives' : 'rd')
  }
})

test('NRDB 559 · Clot present before the final advancements blocks a newly installed agenda', () => {
  for (const withClot of [false, true]) {
    const g = fixture()
    g.active = 'corp'
    const t = put(g, 'hostile_takeover', 'new')
    if (withClot) put(g, 'clot')
    g.placeAdvancement(t, 2, t)
    assert.equal(g.canScore(t), !withClot)
  }
})

test('NRDB 221 · Berserker counts Galahad before or after it gains subroutines according to turn order', () => {
  for (const active of ['runner', 'corp'] as const) {
    const g = fixture(), ice = rez(g, 'galahad'), p = put(g, 'berserker')
    g.active = active
    const q = add(g, 'lancelot')
    run(g, ice)
    let strength = 0
    play(g.encounterIce(ice), d => {
      if (d.phase === 'encounter-ice') strength = Math.max(strength, g.strength(p))
      return d.options.some(o => o.card === q.uid) ? pick(d, q) : next(d)
    })
    assert.equal(strength, p.card.strength! + (active === 'runner' ? 1 : 2))
    assert.equal(g.strength(p), p.card.strength)
  }
})

test('NRDB 259 · Rezzing Tithonium trashes hosted Pawn, but Oversight AI can stay as a condition', () => {
  const g = fixture(), ice = put(g, 'tithonium', 'hq'), p = put(g, 'pawn')
  use(g, p)
  assert.equal(p.host, ice)
  g.active = 'corp'
  const op = add(g, 'oversight_ai')
  play(g.play(op))
  assert.ok(ice.rezzed)
  assert.equal(p.zone, 'discard')
  assert.equal(op.host, ice)
})

test('NRDB 75 · Cloak cannot install Paperclip and a small boost alone breaks nothing', () => {
  const g = fixture(), ice = rez(g, 'curtain_wall'), clip = add(g, 'paperclip', 'discard')
  put(g, 'cloak')
  run(g, ice); g.runner.credits = clip.card.cost! - 1
  play(g.emit('encounter', ice))
  assert.equal(clip.zone, 'discard')
  g.runner.credits++
  play(g.emit('encounter', ice))
  assert.equal(clip.zone, 'installed')
  g.run!.phase = 'encounter-ice'
  use(g, clip, g.run!.phase)
  assert.ok(g.strength(clip) > clip.card.strength!)
  assert.ok(!g.run!.subs.some(s => s.broken))
})

test('NRDB 259 · Blackguard requires Tithonium’s credit cost even when an agenda could be forfeited', () => {
  for (const credits of [0, 15]) {
    const g = fixture(), ice = put(g, 'tithonium', 'hq')
    put(g, 'blackguard'); scored(g, 'braintrust')
    g.corp.credits = credits
    play(g.emit('expose', ice))
    assert.equal(g.corp.scored.length, 1)
    assert.equal(ice.rezzed, credits > 0)
    assert.equal(g.corp.credits, Math.max(0, credits - ice.card.cost!))
  }
})

test('NRDB 75 · Paperclip trashed by Null was not in the heap when the encounter began', () => {
  const g = fixture(undefined, 'null_whistleblower'), ice = rez(g, 'ice_wall'), clip = add(g, 'paperclip')
  run(g, ice)
  play(g.encounterIce(ice), d => d.options.some(o => o.card === clip.uid) ? pick(d, clip) : next(d))
  assert.equal(clip.zone, 'discard')
})
