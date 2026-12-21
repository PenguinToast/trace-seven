import test from 'node:test'
import assert from 'node:assert/strict'
import { add, fixture, install, live } from '../rulings/corpRulingsHelpers.ts'
import { actions } from './driver.ts'
import { opt, target, mode, label, decline, choose, proceed, answer, attack, finish, begin, branch, rezRoot, during, start, pending } from './roots.ts'

for (const id of ['jinja_city_grid', 'political_dealings', 'raman_rai', 'daily_business_show', 'open_forum'])
  test(id + ' preserves its selected card during the mandatory draw', () => {
    for (const accept of [true, false]) {
      const g = fixture(true), root = live(g, id)
      const other = add(g, 'palisade', 'discard')
      const top = add(g, id === 'political_dealings' ? 'project_atlas' : 'ice_wall', 'deck'), second = g.corp.deck[1]
      begin(g)
      if (id === 'daily_business_show' || id === 'open_forum') {
        answer(g, root, target(accept ? top : second))
        finish(g)
        const index = id === 'open_forum' ? 0 : -1
        assert.equal(g.corp.deck.at(index), accept ? top : second)
      } else if (id === 'raman_rai') {
        answer(g, root, accept ? target(other) : decline)
        finish(g)
        assert.equal(g.corp.hand.includes(other), accept)
        assert.equal(g.corp.clicks, 3 - +accept)
      } else {
        answer(g, root, opt(accept))
        if (id === 'political_dealings' && actions(g).some(label(/^New remote/))) choose(g, label(/New remote/))
        finish(g)
        assert.equal(top.zone, accept ? 'installed' : 'hand')
      }
    }
  })

for (const id of ['vera_ivanovna_shuyskaya', 'amani_senai', 'phat_gioan_baotixita', 'arella_salvatore',
  'malapert_data_vault', 'tucana', 'reboot_thistle']) test(id + ' score reaction resolves once and preserves the chosen beneficiary', () => {
    const search = id === 'malapert_data_vault' || id === 'tucana'
    for (const result of search ? ['accept', 'fail', 'decline'] : ['accept', 'decline']) {
      const g = fixture(true), yes = result === 'accept'
      const root = id === 'reboot_thistle' ? add(g, id, 'discard') : live(g, id)
      const agenda = install(g, 'project_atlas', root.card.type === 'upgrade' ? root.server : 'new')
      agenda.counters.advancement = 3
      if (id === 'phat_gioan_baotixita') root.counters.power = 2
      const leech = install(g, 'leech'), victim = g.runner.hand[0]
      install(g, 'cleaver')
      const pad = add(g, 'pad_campaign')
      const ice = add(g, 'palisade', 'deck')
      add(g, 'ice_wall', 'deck')
      start(g)
      const count = g.corp.deck.length
      choose(g, a => a.kind === 'score' && a.card === agenda.uid)
      choose(g, label(/Project Atlas/))
      if (id === 'arella_salvatore') answer(g, root, yes ? target(pad) : decline)
      else if (id === 'phat_gioan_baotixita') answer(g, root, mode(yes ? 2 : 0))
      else answer(g, root, opt(result !== 'decline'))
      if (id === 'amani_senai') {
        proceed(g)
        if (pending(g, root, 'grip')) answer(g, root, target(leech))
      }
      if (pending(g, root, 'grip-card-to-trash')) answer(g, root, a => a.label === victim.card.title)
      if (pending(g, root, 'non-agenda-to-reveal') || pending(g, root, 'install-and-rez-ice'))
        answer(g, root, result === 'fail' ? decline : target(ice))
      if (['tucana', 'arella_salvatore', 'reboot_thistle'].includes(id) && actions(g).some(label(/^New remote/)))
        choose(g, label(/^New remote/))
      finish(g)
      assert.equal(g.corp.points, 2)
      if (id === 'malapert_data_vault') assert.equal(g.corp.hand.length, yes ? 8 : 7)
      if (search) assert.equal(g.corp.deck.length, count - +yes)
      if (search) assert.equal(ice.zone, !yes ? 'deck' : id === 'tucana' ? 'installed' : 'hand')
      if (id === 'amani_senai') assert.equal(g.runner.hand.includes(leech), yes)
      if (id === 'vera_ivanovna_shuyskaya') assert.equal(g.runner.discard.includes(victim), yes)
      if (id === 'phat_gioan_baotixita') assert.equal(g.runner.hand.length, yes ? 2 : 4)
      if (id === 'arella_salvatore') {
        assert.equal(g.corp.hand.length, 7 - +yes)
        assert.equal(pad.counters.advancement || 0, +yes)
      }
      if (id === 'reboot_thistle') assert.equal(root.zone, yes ? 'installed' : 'discard')
    }
  })

test('Reduced Service buys zero to four counters with a separate payment after rez', () => {
  for (let n = 0; n <= 4; n++) {
    const g = fixture(true), root = install(g, 'reduced_service', 'new')
    g.corp.credits = 20
    start(g)
    rezRoot(g, root)
    answer(g, root, mode(n))
    finish(g)
    assert.equal(root.counters.power || 0, n)
    assert.equal(g.corp.credits, 20 - root.card.cost! - n)
  }
})

for (const id of ['corporate_town', 'ibrahim_salem', 'oberth_protocol', 'plutus'])
  test(id + ' keeps the chosen additional rez cost', () => {
    for (const forfeit of id === 'plutus' ? [true, false] : [true]) {
      const g = fixture(true), root = install(g, id, 'new')
      const keep = add(g, 'project_atlas'), lose = add(g, 'hostile_takeover')
      for (const p of [keep, lose]) g.addToScore(p, 'corp')
      g.corp.credits = 20
      start(g)
      rezRoot(g, root)
      if (id === 'plutus') answer(g, root, opt(forfeit))
      if (id !== 'plutus' || pending(g, root, 'agenda-to-forfeit')) answer(g, root, target(lose))
      else for (const p of g.corp.hand.slice(0, 3)) answer(g, root, target(p))
      finish(g)
      assert.ok(root.rezzed)
      assert.deepEqual([g.corp.points, g.corp.hand.length], forfeit ? [2, 6] : [3, 3])
      assert.ok(g.corp.scored.includes(keep))
    }
  })

for (const id of ['trieste_model_bioroids', 'malia_z0l0k4', 'reboot_acheron']) test(id + ' rez affects the selected copies', () => {
  const g = fixture(true), root = install(g, id, 'new')
  const make = () => id === 'trieste_model_bioroids' ? live(g, 'eli_1_0', 'rd') :
    id === 'malia_z0l0k4' ? install(g, 'daily_casts') : add(g, 'hedge_fund', 'discard')
  const first = make(), second = make(), last = make()
  g.corp.credits = 20
  start(g)
  rezRoot(g, root)
  answer(g, root, target(second))
  if (id === 'reboot_acheron') answer(g, root, target(last))
  finish(g)
  if (id === 'reboot_acheron') assert.deepEqual([first.zone, second.zone, last.zone], ['discard', 'deck', 'deck'])
  else assert.equal(root.marks[(id === 'malia_z0l0k4' ? 'malia:' : 'trieste:') + second.uid], 1)
})

for (const id of ['amazon_industrial_zone', 'tranquility_home_grid', 'technoco', 'nasx', 'surat_city_grid'])
  test(id + ' resolves the chosen reward of its install, rez or income trigger', () => {
    for (const yes of [true, false]) {
      const g = fixture(true), root = live(g, id)
      const pad = install(g, 'pad_campaign', id === 'surat_city_grid' ? root.server : 'new')
      const rezzable = install(g, 'ice_wall', 'archives')
      const card = add(g, id === 'technoco' ? 'leech' : id === 'nasx' ? 'hedge_fund' :
        id === 'amazon_industrial_zone' ? 'palisade' : 'pad_campaign')
      if (id === 'technoco') g.active = 'runner'
      start(g)
      const credits = g.corp.credits, hand = g.corp.hand.length
      if (id === 'surat_city_grid') rezRoot(g, pad)
      else choose(g, a => a.card === card.uid && (a.server === root.server || !a.server))
      if (g.decisionState().choice.choose === 'install-replacement') choose(g, decline)
      if (id === 'tranquility_home_grid') branch(g, root, yes ? 'gain' : 'draw')
      else if (id === 'surat_city_grid') answer(g, root, yes ? target(rezzable) : decline)
      else if (id === 'nasx') answer(g, root, mode(yes ? 2 : 0))
      else answer(g, root, opt(yes))
      finish(g)
      if (id === 'tranquility_home_grid') assert.deepEqual([g.corp.credits, g.corp.hand.length], [credits + 2 * +yes, hand - +yes])
      if (id === 'amazon_industrial_zone') assert.equal(!!card.rezzed, yes)
      if (id === 'surat_city_grid') assert.equal(!!rezzable.rezzed, yes)
      if (id === 'technoco') assert.deepEqual([g.corp.credits, g.runner.credits], [credits + +yes, 4 - card.card.cost!])
      if (id === 'nasx') assert.deepEqual([root.counters.power || 0, g.corp.credits], [2 * +yes, credits + 4 - 2 * +yes])
    }
  })

for (const id of ['calvin_b4l3y', 'nanoetching_matrix', 'overseer_matrix', 'warroid_tracker', 'vaporframe_fabricator'])
  test(id + ' resolves its reaction to being trashed during access', () => {
    for (const result of id === 'warroid_tracker' ? ['accept'] :
      id === 'vaporframe_fabricator' ? ['skip', 'protect', 'root'] : ['skip', 'accept']) {
      const g = fixture(true), root = live(g, id)
      const pad = add(g, 'pad_campaign'), ice = add(g, 'ice_wall')
      install(g, 'ice_wall', 'new')
      const rig = [0, 1, 2].map(() => install(g, 'cyberfeeder'))
      attack(g, root)
      during(g, a => a.access === 'trash')
      if (id === 'vaporframe_fabricator') {
        answer(g, root, result === 'skip' ? decline : target(result === 'root' ? pad : ice))
        if (pending(g, root, 'install-server')) answer(g, root, label(/New remote/i))
      } else if (id === 'warroid_tracker') {
        for (const p of rig.slice(1)) answer(g, root, target(p))
      } else answer(g, root, opt(result === 'accept'))
      finish(g)
      assert.equal(root.zone, 'discard')
      const yes = result === 'accept'
      if (id === 'calvin_b4l3y') assert.equal(g.corp.hand.length, yes ? 9 : 7)
      if (id === 'nanoetching_matrix') assert.equal(g.corp.credits, yes ? 7 : 5)
      if (id === 'overseer_matrix') assert.deepEqual([g.runner.tags, g.corp.credits], [+yes, 5 - +yes])
      if (id === 'warroid_tracker') assert.deepEqual(rig.map(p => p.zone), ['installed', 'discard', 'discard'])
      if (id === 'vaporframe_fabricator') assert.equal(g.corp.hand.length, result === 'skip' ? 7 : 6)
      if (id === 'vaporframe_fabricator')
        assert.deepEqual([pad.zone === 'installed', ice.zone === 'installed'], [result === 'root', result === 'protect'])
    }
  })

for (const id of ['tori_hanzo', 'prana_condenser', 'reconstruction_contract'])
  test(id + ' keeps optional damage replacement or advancement', () => {
    for (const yes of [true, false]) {
      const g = fixture(true), root = live(g, id)
      const meat = id === 'reconstruction_contract'
      const source = meat ? install(g, 'prisec', 'new') : live(g, 'bathynomus', root.server)
      attack(g, source)
      if (meat) answer(g, source, opt(true))
      answer(g, root, opt(yes))
      finish(g)
      if (meat) assert.equal(root.counters.advancement || 0, +yes)
      else if (id === 'tori_hanzo') assert.deepEqual([g.runner.core, g.runner.hand.length], yes ? [1, 4] : [0, 2])
      else assert.deepEqual([root.counters.power || 0, g.runner.hand.length], [+yes, 2 + +yes])
    }
  })

test('Zaibatsu Loyalty can decline to rez or choose how to prevent exposure', () => {
  for (const result of ['skip', 'no', 'pay', 'trash']) {
    const g = fixture(true), root = install(g, 'zaibatsu_loyalty', 'new')
    const p = install(g, 'project_atlas', 'new'), event = add(g, 'infiltration')
    g.active = 'runner'
    start(g)
    choose(g, target(event))
    choose(g, label(/Expose/))
    choose(g, target(p))
    answer(g, root, opt(result !== 'skip'))
    assert.equal(!!root.rezzed, result !== 'skip')
    if (result !== 'skip') branch(g, root, result)
    finish(g)
    assert.equal(g.corp.credits, 5 - (result === 'skip' ? 0 : root.card.cost!) - +(result === 'pay'))
    assert.equal(root.zone === 'discard', result === 'trash')
    assert.equal(g.project('runner').log.some(s => s.includes(p.card.title)), ['no', 'skip'].includes(result))
  }
})
