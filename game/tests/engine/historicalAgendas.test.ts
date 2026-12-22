import { choiceValue } from '../../engine/api.ts'
import { reopen, save } from './restore.ts'
import test from 'node:test'
import assert from 'node:assert/strict'
import { registry } from '../../registry.ts'
import { advanceReason } from '../../engine/actions.ts'
import { cardSets, cards, rebootIds, printedInfluence, validate, workshopCards } from '../../catalog.ts'
import { library } from '../../lists.ts'
import { resolvePrinting } from '../../ui/deckPrintings.ts'
import { add, agenda, exercise, fixture, identity, install, live, pick, run, scored, start, step, use } from '../rulings/corpRulingsHelpers.ts'
import { purge } from '../../engine/purge.ts'

test('Unlimited admits the constructed archive and keeps special products out of deck imports', () => {
  const excluded = ['terminal_directive_campaign', 'draft', 'napd_multiplayer']
  for (const c of Object.values(workshopCards)) {
    if (rebootIds.has(c.id)) {
      assert.ok(!c.formats.includes('unlimited'), c.id)
    } else if (excluded.includes(c.set)) {
      assert.deepEqual(c.formats, [], c.id)
      assert.equal(resolvePrinting(c.code), undefined, c.id)
    } else if (!['the_catalyst_convention_breaker','the_syndicate_profit_over_principle'].includes(c.id)) {
      assert.ok(c.formats.includes('unlimited') && registry[c.id], c.id)
      assert.equal(resolvePrinting(c.code), cards[c.id], c.id)
    }
  }
})

test('The original faction decks resolve core reprints and are restricted to Unlimited', () => {
  for (const [id, deck] of Object.entries(library)) if (id.startsWith('original-')) {
    assert.deepEqual(validate(deck), [])
    assert.ok(validate({ ...deck, format: 'open' }).length)
    for (const key of [deck.identity, ...Object.keys(deck.cards)])
      assert.ok(cardSets(cards[key]).includes('core_set'))
  }
  assert.equal(resolvePrinting('01050'), cards.sure_gamble)
  assert.equal(resolvePrinting('01001'), cards.noise_hacker_extraordinaire)
  for (const c of Object.values(workshopCards)) if (!registry[c.id])
    assert.equal(resolvePrinting(c.code), undefined)
  const d = library['original-haas-bioroid']
  assert.ok(validate({ ...d, identity: 'custom_biotics_engineered_for_success',
    cards: { ...d.cards, snare: 1 } }).some(s => s.includes('Snare!')))
})

test('The pet project installs from both piles into one new server and ignores the second ice cost', () => {
  const g = fixture(), p = agenda(g,'director_haas_pet_project')
  const targets = [add(g,'ice_wall'),add(g,'tollbooth','discard'),add(g,'adonis_campaign')]
  g.corp.credits = 0
  exercise(g.score(p), d => pick(d, ...targets.filter(t => t.zone !== 'installed'), 'Decline'))
  assert.ok(targets.every(t => t.zone === 'installed' && t.server === targets[0].server))
  assert.equal(g.corp.credits,0)
})

test('Committee purchases extra clicks but forbids advancing, while placement still works', () => {
  const g = fixture(), p = agenda(g,'efficiency_committee')
  exercise(g.score(p))
  g.corp.clicks = 2
  use(g,p)
  assert.equal(g.corp.clicks,3)
  assert.equal(p.counters.agenda,2)
  const t = install(g,'ice_wall','rd')
  assert.ok(advanceReason(g,t))
  g.placeAdvancement(t,1,p)
  assert.equal(t.counters.advancement,1)
})

test('Wotan appends an end to the approached bioroid and Predictions locks only the chosen subtype', () => {
  const g = fixture(), p = scored(g,'project_wotan',3), ice = live(g,'heimdall_1_0','rd')
  const prediction = agenda(g,'unorthodox_predictions')
  exercise(g.score(prediction), d => pick(d,/barrier/i))
  assert.equal(g.mod('preventBreak',ice),1)
  const r = run(g)
  r.ice = ice
  r.phase = 'approach-ice'
  const before = g.subs(ice).length
  const options = registry[p.id].abilities!(g,p,'corp','approach-ice')
  exercise(options[0].exec!())
  assert.equal(g.subs(ice).length,before+1)
  g.run = undefined
  assert.equal(g.subs(ice).length,before)
})

test('Cleaners amplifies Corp meat damage. Sentinel responds once per core damage batch', () => {
  const g = fixture()
  scored(g,'the_cleaners')
  const sentinel = scored(g,'sentinel_defense_program')
  while (g.runner.hand.length < 9) add(g,'sure_gamble')
  const before = g.runner.hand.length
  exercise(g.damage(2,'core',sentinel))
  assert.equal(g.runner.hand.length,before-3)
  exercise(registry.vulcan_coverup.score!(g,add(g,'vulcan_coverup')))
  assert.equal(g.runner.hand.length,before-6)
})

test('Profits, retirement and the NAPD advancement requirement follow actual publicity', () => {
  const g = fixture(), p = agenda(g,'profiteering')
  const before = g.corp.credits
  exercise(g.score(p), d => d.options.length-1)
  assert.equal(g.corp.badPub,3)
  assert.equal(g.corp.credits,before+15)
  const napd = agenda(g,'napd_contract')
  assert.equal(g.advancement(napd),7)
  exercise(g.score(agenda(g,'veterans_program')),d => d.options.length-1)
  exercise(g.score(agenda(g,'clone_retirement')),d => d.options.length-1)
  assert.equal(g.advancement(napd),4)
  assert.equal(registry[napd.id].stealFee!(g,napd),4)
})

test('Scored economy actions pay clicks and counters, with bad publicity only on fracking', () => {
  const g = fixture(), fracking = scored(g,'geothermal_fracking',2), gila = scored(g,'gila_hands_arcology')
  const before = g.corp.credits
  g.corp.clicks = 3
  use(g,gila)
  use(g,fracking)
  assert.equal(g.corp.clicks,0)
  assert.equal(fracking.counters.agenda,1)
  assert.equal(g.corp.badPub,1)
  assert.equal(g.corp.credits,before+10)
})

test('Access tags make Market Research worth another point', () => {
  const g = fixture()
  run(g)
  exercise(g.access(add(g,'tgtbt','deck')))
  assert.equal(g.runner.tags,1)
  g.run = undefined
  const p = agenda(g,'market_research')
  exercise(g.score(p))
  assert.equal(g.mod('points',p),1)
})

test('Ares removes excess targets and Character Assassination trashes a resource without a tag', () => {
  const g = fixture(), a = install(g,'access_to_globalsec'), b = install(g,'armitage_codebusting')
  const p = agenda(g,'project_ares')
  p.counters.advancement = 5
  exercise(g.score(p),d => pick(d,a))
  assert.equal(a.zone,'discard')
  assert.equal(g.corp.badPub,1)
  exercise(g.score(agenda(g,'character_assassination')),d => pick(d,b))
  assert.equal(b.zone,'discard')
})

test('Pet Project keeps the new server while the Corp resolves the ice install', () => {
  const g = fixture()
  const p = agenda(g, 'director_haas_pet_project')
  const a = add(g, 'ice_wall'), b = add(g, 'tollbooth', 'discard')
  step(g, 'keep')
  step(g, 'keep')
  for (let i = 0; i < 10 && !g.project('corp').actions.some(o => o.kind === 'score'); i++) step(g, 'continue')
  step(g, 'score', p)
  for (let i = 0; i < 12 && b.zone !== 'installed'; i++) {
    const view = g.project(g.actingSeat)
    const wanted = a.zone === 'installed' ? b : a
    const action = view.actions.find(o => o.card === wanted.uid) ??
      view.actions.find(o => o.mode === 'decline' || o.kind === 'continue') ?? view.actions[0]
    g.apply(view.side, action.key)
  }
  assert.equal(a.zone, 'installed')
  assert.equal(b.server, a.server)
})

test('Medical advances both sides of the race, Philotic counts stolen agendas, and Knives refreshes each run', () => {
  const g = fixture(), first = scored(g,'medical_breakthrough')
  const second = agenda(g,'medical_breakthrough')
  assert.equal(g.advancement(second), 3)
  g.move(first, 'scored', 'runner')
  assert.equal(g.advancement(second), 3)
  const before = g.runner.hand.length
  exercise(g.score(agenda(g,'philotic_entanglement')))
  const h = agenda(g, 'house_of_knives')
  exercise(g.score(h))
  const available = () => registry[h.id].abilities!(g,h,'corp','approach-server').length
  assert.equal(available(),0)
  for (let i=0; i<2; i++) {
    run(g)
    use(g,h)
    assert.equal(available(),0)
  }
  assert.equal(h.counters.agenda,1)
  assert.equal(g.runner.hand.length,before-3)
})

test('The Future Perfect replays psi on each central access but not when installed', () => {
  const g = fixture(), p = add(g,'the_future_perfect','deck')
  run(g)
  exercise(g.access(p), d => d.psiBid && d.side === 'corp' ? 1 : 0)
  assert.equal(p.zone,'deck')
  exercise(g.access(p))
  assert.ok(g.runner.scored.includes(p))
  const h = fixture(), installed = agenda(h, 'the_future_perfect')
  exercise(h.access(installed),d => {assert.ok(!d.psiBid);return 0})
  assert.ok(h.runner.scored.includes(installed))
})

test('Fragments change only the first ice fee, the bottom of R&D and the actual advancement tax', () => {
  const g = fixture()
  scored(g,'eden_fragment')
  const wall = install(g,'ice_wall','rd')
  g.flags['install:ice'] = 0
  const a = add(g,'ice_wall'), b = add(g,'ice_wall')
  const start = g.corp.credits
  exercise(g.install(a,'rd'),d => pick(d,'Decline'))
  assert.equal(g.corp.credits,start)
  exercise(g.install(b,'rd'),d => pick(d,'Decline'))
  assert.equal(g.corp.credits,start-2)
  assert.equal(wall.zone,'installed')
  const hades = scored(g,'hades_fragment'), card = add(g,'hedge_fund','discard')
  exercise(registry[hades.id].on!.turnStart(g,hades), d => pick(d,card))
  assert.equal(g.corp.deck.at(-1),card)
  scored(g,'utopia_fragment')
  const target = agenda(g,'philotic_entanglement')
  assert.equal(g.mod('stealCost',target),2*target.counters.advancement)
})

test('The barrier and gate bonuses count only rezzed ice for payout and update strength', () => {
  for (const [id,ice] of [['superior_cyberwalls','ice_wall'],['encrypted_portals','tollbooth']]) {
    const g=fixture(), wall=live(g,ice,'rd')
    install(g,ice,'hq')
    const p=agenda(g,id), start=g.corp.credits
    exercise(g.score(p))
    assert.equal(g.mod('strength',wall),1)
    assert.equal(g.corp.credits,start+1)
  }
})

test('Helium cannot replenish scored Labyrinthine Servers, which locks further jack outs for one counter', () => {
  const g=fixture(), p=agenda(g,'labyrinthine_servers')
  exercise(g.score(p))
  const armor = install(g, 'plascrete_carapace')
  exercise(g.score(agenda(g, 'helium_3_deposit')), d => {
    assert.ok(!d.options.some(t => t.card === p.uid))
    return pick(d, armor, '2')
  })
  assert.equal(armor.counters.power, 6)
  assert.equal(p.counters.power,2)
  const r=run(g)
  exercise(g.jackOut(),d => d.options.findIndex(t=>t.answer))
  assert.equal(r.flags.noJackOut,1)
  exercise(g.jackOut())
  assert.equal(p.counters.power,1)
})

test('Bifrost repeats Chronos without rescoring it, and License installs and rezzes from Archives', () => {
  const g=fixture(), p=scored(g,'chronos_project'), a=add(g,'sure_gamble','discard')
  exercise(g.score(agenda(g,'bifrost_array')),d=>pick(d,p))
  assert.equal(a.marks.removed,1)
  const t=add(g,'adonis_campaign','discard')
  exercise(g.score(agenda(g,'license_acquisition')),d=>pick(d,t))
  assert.ok(t.rezzed)
})

test('Glenn Station holds and returns a private HQ card independently of a public condition', () => {
  const old = fixture(true)
  old.timingVersion = 11
  const host = scored(old, 'glenn_station'), secret = add(old, 'mca_informant')
  old.host(host, add(old, 'political_graffiti'))
  start(old)
  const frame = old.frame()
  for (const view of [frame.corp, frame.runner, frame.omni!, frame.spectator!]) {
    // Earlier boards kept the condition only in private engine state.
    delete view.corp.scored[0].hosted
    delete view.corp.scored[0].points
  }
  const g = save(old, frame)()
  const ability = () => g.project('corp').actions.find(a => a.card === host.uid)!
  assert.match(ability().label, /Add to HQ/)
  const previous = ability().key
  assert.ok(g.refreshCardOffer())
  assert.match(ability().label, /Host a card from HQ/)
  assert.throws(() => g.apply('corp', previous), /stale input/)
  assert.ok(!g.project('corp').actions.find(a => a.kind === 'purge')!.emptyPurge)
  step(g, 'ability', host)
  for (const h of [g, reopen(g)]) {
    step(h, 'select', secret)
    assert.equal(h.mod('additionalTags'), 0)
    for (const seat of ['corp', 'omni', 'runner', 'spectator'] as const) {
      const v = h.project(seat), agenda = v.corp.scored[0]
      const [condition, held] = agenda.hosted!
      assert.equal(agenda.points, 1)
      assert.equal(condition.hostedCondition, true)
      assert.equal(condition.pointsModifier, -1)
      assert.equal(held.hostedCondition, undefined)
      const receipt = v.boardReceipts!.find(r => r.kind === 'move' && r.uid === held.uid)!
      assert.ok(receipt.kind === 'move')
      if (seat === 'corp' || seat === 'omni') {
        assert.equal(held.id, secret.id)
        assert.equal(receipt.fromHand?.uid, secret.uid)
      } else {
        assert.equal(held.hostedSide, 'corp')
        assert.ok(!JSON.stringify(v).includes(secret.id))
        assert.ok(!JSON.stringify(v).includes(secret.uid))
      }
    }
    step(h, 'ability', host)
    assert.ok(h.corp.hand.some(p => p.id === secret.id))
    assert.equal(h.corp.points, 1)
    exercise(purge(h))
    assert.equal(h.corp.points, 2)
    assert.equal(h.project('runner').corp.scored[0].hosted, undefined)
  }
})

test('Holding a condition operation faceup does not play it or activate its text', () => {
  const g = fixture()
  const host = install(g, 'detente'), card = add(g, 'mca_informant')
  g.host(host, card)
  const held = g.project('runner').rig[0].hosted![0]
  assert.equal(held.id, card.id)
  assert.equal(held.hostedCondition, undefined)
  assert.equal(g.mod('additionalTags'), 0)
  const supplier = install(g, 'the_supplier')
  const event = add(g, 'on_the_lam')
  exercise(g.play(event), d => pick(d, supplier))
  assert.ok(g.activeCards().includes(event))
  assert.ok(g.project('corp').rig.find(f => f.uid === supplier.uid)!.hosted![0].hostedCondition)
})

test('Domestic Sleepers and Order and Chaos agenda actions pay their actual costs', () => {
  const g=fixture()
  g.corp.clicks=8
  const p=scored(g,'domestic_sleepers')
  use(g,p)
  assert.equal(g.mod('points',p),1)
  assert.equal(g.corp.clicks,5)
  const station=scored(g,'glenn_station'), target=g.corp.hand[0]
  use(g,station,d=>pick(d,target))
  assert.equal(target.host,station)
  assert.ok(!target.faceup)
  use(g,station)
  assert.ok(g.corp.hand.includes(target))
  const firmware=scored(g,'firmware_updates',3), wall=install(g,'ice_wall','rd')
  use(g,firmware,d=>pick(d,wall))
  assert.equal(wall.counters.advancement,1)
  assert.equal(registry[firmware.id].abilities!(g,firmware,'corp','action').length,0)
  const h=fixture(), investment=scored(h,'high_risk_investment',1)
  h.corp.clicks=2
  const before=h.corp.credits
  use(h,investment)
  use(h,scored(h,'government_takeover'))
  assert.equal(h.corp.credits,before+h.runner.credits+3)
  assert.equal(h.corp.clicks,0)
})

test('Each faceup renovation distinguishes advancing it from placing counters, with thresholds after the advance', () => {
  const g=fixture()
  const a=install(g,'oaktown_renovation','new'), b=install(g,'underway_renovation','new')
  const c=install(g,'hollywood_renovation','new')
  assert.ok(a.faceup && b.faceup && c.faceup)
  const credits=g.corp.credits
  g.placeAdvancement(a,5,'pool')
  assert.equal(g.corp.credits,credits)
  exercise(g.emit('advance',a))
  assert.equal(g.corp.credits,credits+3)
  const n=g.runner.deck.length
  b.counters.advancement=4
  exercise(g.emit('advance',b))
  assert.equal(g.runner.deck.length,n-2)
  c.counters.advancement=6
  exercise(g.emit('advance',c),d=>pick(d,a))
  assert.equal(a.counters.advancement,7)
  assert.equal(g.corp.credits,credits+3)
})

test('Grant can score an unadvanced copy, and Gene replenishes a different scored agenda', () => {
  const g=fixture(), a=agenda(g,'research_grant'), b=install(g,a.id,'new')
  exercise(g.score(a),d=>pick(d,b))
  assert.ok(g.corp.scored.includes(b))
  const h=fixture(), counter=scored(h,'house_of_knives',2)
  exercise(h.score(agenda(h,'genetic_resequencing')),d=>pick(d,counter))
  assert.equal(counter.counters.agenda,3)
  const chosen=h.corp.deck[0]
  exercise(h.score(agenda(h,'the_future_is_now')),d=>pick(d,chosen))
  assert.ok(h.corp.hand.includes(chosen))
})

test('Revealed access effects advance, pay, or move a tagged access into the Corp score area', () => {
  const g=fixture(), t=install(g,'ice_wall','hq')
  exercise(g.access(add(g,'award_bait','deck')),d=>d.options[2]?.label==='2' ? 2 : pick(d,t))
  assert.equal(t.counters.advancement,2)
  const n=g.corp.credits
  exercise(g.access(add(g,'explode_a_palooza','deck')),d=>pick(d,/Gain/))
  assert.equal(g.corp.credits,n+5)
  const p=add(g,'quantum_predictive_model','deck')
  g.runner.tags=1
  exercise(g.access(p))
  assert.ok(g.corp.scored.includes(p))
})

test('Points, trace strength, subtypes and hand limits respond to the current score area', () => {
  const g=fixture(), t=add(g,'15_minutes','deck')
  exercise(g.access(t))
  g.corp.clicks=1
  use(g,t)
  assert.ok(g.corp.deck.includes(t))
  const food=add(g,'global_food_initiative')
  exercise(g.access(food))
  assert.equal(g.runner.points,2)
  scored(g,'self_destruct_chips')
  assert.equal(g.handSize('runner'),4)
  scored(g,'rebranding_team')
  assert.ok(g.subtype(add(g,'pad_campaign'),'advertisement'))
  scored(g,'improved_tracers')
  assert.equal(g.mod('strength',add(g,'data_raven')),1)
  assert.equal(g.mod('subTraceStrength',add(g,'shadow')),1)
  assert.equal(cards.vanity_project.points,4)
})

test('Ancestral Imager responds to an actual jack out, including after declining prevention', () => {
  const g=fixture(), n=g.runner.hand.length
  scored(g,'ancestral_imager')
  run(g)
  exercise(g.jackOut())
  assert.equal(g.runner.hand.length,n-1)
})

test('Biotech privately chooses one of three sites after redraw and reveals it only on activation', () => {
  for(let choice=0;choice<3;choice++) {
    let g=fixture()
    identity(g,'jinteki_biotech_life_imagined')
    step(g,'keep')
    step(g,'keep')
    const actions = g.project('corp').actions
    assert.equal(actions.length,3)
    g.apply('corp',actions[choice].key)
    assert.ok(!g.project('runner').choices?.some(t=>t.id===g.corp.identity.id))
    assert.ok(g.project('corp').choices?.some(t=>t.id===g.corp.identity.id))
    g=reopen(g)
    const p=g.corp.identity
    const card=add(g,'hedge_fund','discard')
    const target=install(g,'ice_wall','rd')
    const n=g.runner.hand.length
    g.corp.clicks=3
    use(g,p,d=>pick(d,target))
    assert.equal(p.marks.face,choice+1)
    assert.equal(g.corp.clicks,0)
    assert.equal(g.runner.hand.length,n-(choice===0 ? 2:0))
    assert.equal(card.zone,choice===1 ? 'deck':'discard')
    assert.equal(target.counters.advancement||0,choice===2 ? 4:0)
    assert.equal(g.project('runner').corp.identity.face,choice+1)
  }
})

test('Alliance influence uses copies in the deck and the four printed exceptions', () => {
  const cost=(key:string,counts:Record<string,number>)=>printedInfluence(workshopCards[key],counts)
  assert.equal(cost('mumba_temple',{ice_wall:15}),0)
  assert.ok(cost('mumba_temple',{ice_wall:16})>0)
  assert.equal(cost('museum_of_history',{hedge_fund:50}),0)
  assert.ok(cost('museum_of_history',{hedge_fund:49})>0)
  assert.equal(cost('pad_factory',{pad_campaign:3}),0)
  assert.equal(cost('mumbad_virtual_tour',{pad_campaign:3,adonis_campaign:3,snare:1}),0)
  assert.equal(cost('jeeves_model_bioroids',{adonis_campaign:3,heimdall_1_0:3}),0)
  assert.ok(cost('jeeves_model_bioroids',{adonis_campaign:3,jeeves_model_bioroids:3})>0)
})

test('SYNC prices only basic actions. The back offers both prices even under Wireless Net Pavilion',async()=>{
  const {basics}=await import('../../engine/actions.ts')
  const g=fixture(), id=identity(g,'sync_everything_everywhere')
  g.runner.tags=2
  g.runner.clicks=4
  g.runner.credits=2
  assert.equal(g.project('runner').runner.tagPrice,3)
  assert.ok(!basics(g,'runner',[]).some(o=>o.kind==='remove-tag'))
  g.runner.credits++
  exercise(basics(g,'runner',[]).find(o=>o.kind==='remove-tag')!.exec!())
  assert.equal(g.runner.credits,0)
  const t=install(g,'daily_casts')
  g.corp.clicks=3
  use(g,id)
  const offers=()=>basics(g,'corp',[]).filter(o=>o.kind==='trash-resource'&&o.card===t.uid)
  assert.deepEqual(offers().map(o=>o.creditCost),[0,2])
  assert.notEqual(offers()[0][choiceValue], offers()[1][choiceValue])
  install(g,'wireless_net_pavilion')
  assert.deepEqual(offers().map(o=>o.creditCost),[2,4])
  use(g,id)
  assert.deepEqual(offers().map(o=>o.creditCost),[4])
})

test('NRDB 187 · Corp selection after the Neural Net psi game uses a distinct HQ card for each access',()=>{
  const g=fixture(),r=run(g)
  r.server='hq'
  const neural=scored(g,'dedicated_neural_net')
  exercise(registry[neural.id].on!.success(g,neural),d=>+(d.side==='corp'))
  assert.equal(r.flags.corpChoosesHQ,1)
  const a=add(g,'hedge_fund'), b=add(g,'project_atlas')
  install(g,'hq_interface')
  let seen=0
  exercise(g.breach('hq'),d=>{
    if(d.side==='corp' && d.options.some(o=>o.card===b.uid)){
      if(seen){
        assert.equal(r.accessed,1)
        assert.ok(!d.options.some(o=>o.card===a.uid))
      }
      return pick(d,seen++ ? b : a)
    }
    return 0
  })
  assert.equal(b.zone,'scored')
  assert.ok(seen)
})

test('NRDB 156 · New Construction builds a remote on advancement and only pays for a rez at the threshold',()=>{
  const g=fixture(),p=agenda(g,'new_construction'),wall=add(g,'ice_wall')
  for(const n of [4,5]){
    const t=add(g,'pad_campaign')
    p.counters.advancement=n
    exercise(g.emit('advance',p),d=>{
      assert.ok(!d.options.some(o=>o.card===wall.uid))
      return pick(d,t)
    })
    assert.equal(t.zone,'installed')
    assert.equal(!!t.rezzed,n>=5)
    assert.ok(!g.servers.some(s=>s.root.includes(t)&&s.root.includes(p)))
  }
  const puppet=scored(g,'puppet_master')
  exercise(registry[puppet.id].on!.success(g,puppet),d=>pick(d,p))
  assert.equal(p.counters.advancement,6)
})

test('The first run offers income. Voting Machine spends finite counters, and Sales Team pays on both turns',()=>{
  const g=fixture(),hopper=scored(g,'advanced_concept_hopper')
  const start=g.corp.credits
  g.flags.runs=1
  exercise(g.emit('runStart'),d=>pick(d,/Gain 1/))
  g.flags.runs=2
  exercise(g.emit('runStart'),()=>assert.fail('offered twice'))
  assert.equal(g.corp.credits,start+1)
  const sales=scored(g,'corporate_sales_team')
  exercise(registry[sales.id].score!(g,sales))
  for(const side of ['corp','runner'] as const){g.active=side;exercise(g.emit('turnStart'))}
  assert.equal(sales.counters.credit,8)
  const vote=scored(g,'voting_machine_initiative',1)
  g.runner.clicks=4
  exercise(registry[vote.id].on!.turnStart(g,vote))
  assert.equal(g.runner.clicks,3)
  assert.ok(!vote.counters.agenda)
  assert.equal(hopper.zone,'scored')
})

test('Kusanagi adds the last subroutine, and a Sensor Net bioroid derezzes at turn end',()=>{
  const g=fixture(), ice=install(g,'heimdall_1_0','hq')
  install(g,'ichi_1_0','archives')
  const sensor=scored(g,'sensor_net_activation',1)
  use(g,sensor,d=>pick(d,ice))
  assert.ok(ice.rezzed)
  const k=scored(g,'project_kusanagi',1),r=run(g)
  use(g,k,d=>pick(d,ice))
  assert.equal(r.gainedSubs?.[ice.uid].length,1)
  exercise(g.emit('turnEnd'))
  assert.ok(!ice.rezzed)
})

test('Personality Profiles distinguishes a stack search and a heap install from ordinary shuffles',()=>{
  const g=fixture()
  scored(g,'personality_profiles')
  const tutor=add(g,'special_order'), card=add(g,'corroder','deck')
  const n=g.runner.hand.length
  g.shuffle('runner')
  assert.equal(g.runner.hand.length,n)
  exercise(registry[tutor.id].play!(g,tutor),d=>pick(d,card))
  assert.equal(g.runner.hand.length,n)
  const hardware=add(g,'access_to_globalsec','discard')
  exercise(g.install(hardware,undefined,Infinity))
  assert.equal(g.runner.hand.length,n-1)
  const target=add(g,'mimic','deck')
  const code=install(g,'self_modifying_code')
  g.runner.credits=12
  use(g,code,d=>pick(d,target))
  assert.equal(target.zone,'installed')
  assert.equal(g.runner.hand.length,n-2)
})

test('NRDB 53 · Two copies of Personality Profiles resolve before Hostage adds the connection',()=>{
  const g=fixture()
  scored(g,'personality_profiles')
  scored(g,'personality_profiles')
  const hostage=add(g,'hostage')
  g.move(hostage,'other')
  for(const p of [...g.runner.hand])g.move(p,'discard')
  add(g,'sure_gamble')
  const connection=add(g,'kati_jones','deck')
  exercise(registry[hostage.id].play!(g,hostage),d=>d.options.some(o=>o.card===connection.uid) && connection.zone==='deck'
    ? pick(d,connection) : Math.max(0,d.options.findIndex(o=>o.mode==='decline')))
  assert.equal(connection.zone,'hand')
  assert.deepEqual(g.runner.hand,[connection])
})

test('Vanity Project gives four points on steal while a scored Data Farm adds hand capacity only for the Corp', () => {
  const g = fixture()
  exercise(g.score(agenda(g, 'remote_data_farm')))
  exercise(g.access(add(g, 'vanity_project')), d => pick(d, /Steal/))
  assert.equal(g.runner.points, 4)
  assert.equal(g.handSize('corp'), 7)
  assert.equal(g.handSize('runner'), 5)
})

test('Improved Protein Source rewards the Runner regardless of who claims it', () => {
  const g = fixture(), before = g.runner.credits
  exercise(g.score(agenda(g, 'improved_protein_source')))
  assert.equal(g.runner.credits, before + 4)
  exercise(g.access(add(g, 'improved_protein_source')), d => pick(d, /Steal/))
  assert.equal(g.runner.credits, before + 8)
})

test('Fly on the Wall activates Crisis Management on the next Corp turn, while Show of Force damages immediately', () => {
  const g = fixture(), before = g.runner.hand.length
  scored(g, 'crisis_management')
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, before)
  exercise(g.score(agenda(g, 'fly_on_the_wall')))
  assert.equal(g.runner.tags, 1)
  exercise(g.emit('turnStart'))
  assert.equal(g.runner.hand.length, before - 1)
  exercise(g.score(agenda(g, 'show_of_force')))
  assert.equal(g.runner.hand.length, before - 3)
})

test('Elective Upgrade refunds two clicks for one counter and one click once per turn', () => {
  const g = fixture(), upgrade = agenda(g, 'elective_upgrade')
  exercise(g.score(upgrade))
  g.corp.clicks = 1
  use(g, upgrade)
  assert.equal(g.corp.clicks, 2)
  assert.equal(upgrade.counters.agenda, 1)
  assert.ok(registry[upgrade.id].abilities!(g, upgrade, 'corp', 'action').every(a => !a.exec))
})

test('AR-Enhanced Security tags the first Runner trash, and Escalate Vitriol pays once per tag', () => {
  const g = fixture(), one = live(g, 'ice_wall', 'rd'), two = live(g, 'ice_wall', 'hq')
  scored(g, 'ar_enhanced_security')
  const income = scored(g, 'escalate_vitriol')
  g.runner.tags = 1
  exercise(g.trashMany([one, two], 'runner'))
  assert.equal(g.runner.tags, 2)
  g.corp.clicks = 3
  const before = g.corp.credits
  use(g, income)
  assert.equal(g.corp.credits, before + 2)
  assert.equal(g.corp.clicks, 2)
})

test('Water Monopoly excludes virtual resources and CFC counts only rezzed bioroids', () => {
  const g = fixture()
  scored(g, 'water_monopoly')
  assert.equal(g.mod('installCost', add(g, 'data_leak_reversal')), 0)
  assert.equal(g.mod('installCost', add(g, 'kati_jones')), 1)
  live(g, 'eli_1_0', 'rd')
  live(g, 'ice_wall', 'hq')
  install(g, 'eli_1_0', 'archives')
  const before = g.corp.credits
  exercise(g.score(agenda(g, 'cfc_excavation_contract')))
  assert.equal(g.corp.credits, before + 2)
})

test('City Works Project is public and damages on access only when installed', () => {
  for (const remote of [false, true]) {
    const g = fixture(), before = g.runner.hand.length
    const works = remote ? install(g, 'city_works_project', 'new') : add(g, 'city_works_project')
    if (remote) {
      assert.ok(works.faceup)
      works.counters.advancement = 2
    }
    exercise(g.access(works), d => pick(d, /Steal/))
    assert.equal(g.runner.points, 3)
    assert.equal(g.runner.hand.length, before - (remote ? 4 : 0))
  }
})
