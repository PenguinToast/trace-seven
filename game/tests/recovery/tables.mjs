// Play the catalog in prepared action windows. The same placement routine
// as puzzles supplies inventories, pieces and balances. Only decisions
// actually issued by Match.apply are candidates for the full-match tests.
import { cards } from '../../catalog.ts'
import { Match } from '../../engine.ts'
import { planHeist } from '../../heist/model.ts'
import { registry } from '../../registry.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'

const corpCards = ['offworld_office', 'tithe', 'nico_campaign', 'hedge_fund', 'spin_doctor']
const runnerCards = ['cleaver', 'sure_gamble', 'daily_casts', 'unity', 'mantle']
const pick = (id, rezzed = true, counters = {}) => ({ id, rezzed, counters })
const corp = {
  credits: 23, identity: 'the_syndicate_profit_over_principle', hand: corpCards, scored: ['offworld_office', 'offworld_office'],
  deck: [...corpCards, ...corpCards], discard: ['palisade', 'hedge_fund', 'nico_campaign'],
}
const runner = {
  credits: 23, identity: 'the_catalyst_convention_breaker', hand: runnerCards, tags: 1,
  deck: [...runnerCards, ...runnerCards], discard: ['unity', 'sure_gamble', 'daily_casts'],
}

function table(side, edit, restore = () => {}, scenario) {
  const p = {
    title: 'Practice', side, clicks: side === 'corp' ? 3 : 4,
    flags: { lastSuccess: 1, lastHQ: 1, lastTrash: 1, lastSteal: 1 },
    corp: { ...corp }, runner: { ...runner }, rig: ['cleaver', 'daily_casts', 'mantle'],
    servers: [{ id: 'hq', ice: ['tithe'] }, { id: 'rd', ice: ['palisade'] },
      { id: 'remote1', root: ['offworld_office'] }, { id: 'remote2', root: [pick('nico_campaign', true, { credit: 3 })] }],
  }
  edit(p)
  const decks = puzzleDecks(p)
  return new Match('prepared', decks.corp, decks.runner, scenario, { position: p, restore })
}

const play = id => a => a.kind === 'play' && a.id === id
const use = id => a => a.kind === 'ability' && a.id === id
const run = site => a => a.kind === 'run' && a.server === site
const end = a => a.kind === 'end-turn'
const pass = a => a.kind === 'continue'
const recurring = () => pick('mantle', false, { credit: 1 })
const airblade = () => pick('airbladex_jsrf_ed', false, { power: 3 })

// Start from a late turn, including only counters that the printed card
// supports. The power and virus samples model previously earned counters.
function counters(id) {
  const result = {}
  const rule = registry[id]
  const { text } = cards[id]
  if (rule.advanceable) result.advancement = 2
  if (rule.recurring || /load [0-9]+\[credit\]/i.test(text)) result.credit = 1
  if (/power counter/i.test(text)) result.power = 1
  if (/virus counter/i.test(text)) result.virus = 1
  if (id === 'superdeep_borehole') result.badPub = 3
  return result
}

function drive(g, target, branch = 0, prefer = () => false) {
  let started = false
  for (let i = 0; !g.winner && i < 35; i++) {
    const side = g.actingSeat, view = g.project(side)
    const actions = view.actions
    if (view.phase === 'action' && started) return
    const initial = !started && actions.find(target)
    if (view.phase === 'action' && !initial) {
      if (!started && target === end && actions.some(a => a.kind === 'credit')) {
        g.apply(side, actions.find(a => a.kind === 'credit').key)
        continue
      }
      return
    }
    if (initial) started = true
    // On a later turn, end the action after resolving start-of-turn triggers.
    const top = actions.find(pass) ?? actions.find(a => a.answer === true) ?? actions[0]
    const a = initial || actions.find(prefer) || (!actions.some(pass) && branch && actions.length > 1 ? actions[1] : top)
    g.apply(side, a.key)
  }
}

// All six printed ice trash restrictions, including both choices on a
// successful Winchester trace and the optional Trojan trash when Bumi rezzes.
for (const id of ['tyr', 'hammer', 'winchester', 'bumi_1_0', 'attini']) {
  const g = table('runner', p => {
    p.servers[0].ice = [pick(id, id !== 'bumi_1_0')]
    p.corp.scored = []
    p.rig = ['cleaver', 'daily_casts', 'mantle', 'hermes', 'buffer_drive', 'leech', 'monkeywrench']
  }, g => { g.rig.at(-1).host = g.servers.find(s => s.id === 'hq').ice[0] })
  drive(g, run('hq'), 0, a => a.kind === 'rez')
}

for (const [id, rule] of Object.entries(registry)) {
  const card = cards[id]
  if (!card || card.replayOnly) continue
  const { side, type } = card
  if (type === 'operation' || type === 'event') {
    for (const branch of [0, 1]) drive(table(side, p => {
      p[side].hand = [id, ...p[side].hand.slice(0, 4)]
      if (side === 'runner') {
        p.rig = ['the_class_act', 'cleaver', 'daily_casts', 'mantle']
        p.runner.tags = branch
      } else {
        p.corp.identity = 'the_zwicky_group_invisible_hands'
        p.rig.push('buffer_drive')
      }
    }), play(id), branch)
  } else if (type === 'ice') {
    for (const branch of [0, 1]) drive(table('runner', p => {
      p.servers[0].ice = [pick(id, true, counters(id))]
      if (branch) p.servers.push({ id: 'remote3', root: [pick('prana_condenser')] })
    }), run('hq'), branch)
  } else if (type === 'agenda') {
    drive(table('corp', p => {
      p.corp.scored = []
      p.servers[2].root = [pick(id, false, { advancement: 6 })]
    }), a => a.kind === 'score' && a.id === id)
    drive(table('runner', p => { p.servers[2].root = [id] }), run('remote1'))
  } else if (type === 'asset' || type === 'upgrade') {
    const available = counters(id)
    const site = type === 'upgrade' ? 2 : 3
    if (rule.abilities) drive(table('corp', p => {
      p.corp.identity = 'ob_superheavy_logistics_extract_export_excel'
      if (type === 'asset') p.servers[site].root = []
      p.servers[site].root.push(pick(id, true, available))
    }), use(id))
    if (rule.on?.turnStart) drive(table('runner', p => {
      p.corp.identity = 'ob_superheavy_logistics_extract_export_excel'
      if (type === 'asset') p.servers[site].root = []
      p.servers[site].root.push(pick(id, true, available))
    }), end)
    drive(table('runner', p => {
      if (type === 'asset') p.servers[site].root = []
      p.servers[site].root.push(pick(id, !rule.access, available))
    }), run('remote' + (site - 1)))
  } else if (type === 'identity') {
    const setup = p => { p[side].identity = id }
    if (rule.abilities) drive(table(side, setup), use(id))
    if (rule.on?.turnStart) drive(table(side === 'corp' ? 'runner' : 'corp', setup), end)
    if (rule.on?.turnEnd) drive(table(side, setup), end)
    if (rule.on?.install) drive(table(side, setup), play(side === 'corp' ? 'nico_campaign' : 'unity'))
    if (rule.on?.score) drive(table('corp', p => {
      setup(p)
      p.corp.scored = []
      p.servers[2].root = [pick('offworld_office', false, { advancement: 4 })]
    }), a => a.kind === 'score')
    if (rule.on?.success || rule.on?.steal || rule.on?.breach || rule.on?.access)
      drive(table('runner', setup), run('remote1'))
  } else if (side === 'runner') {
    const setup = p => { p.rig = [pick(id, false, counters(id)), 'unity', 'daily_casts'].filter((q, i) => !i || q !== id) }
    if (rule.install || rule.hostIce) drive(table('runner', p => { p.runner.hand = [id, ...runnerCards.slice(0, 4)] }), play(id))
    if (rule.abilities) drive(table('runner', setup), use(id))
    if (rule.on?.turnStart) drive(table('corp', setup), end)
    if (rule.on?.success || rule.on?.breach || rule.on?.access || rule.on?.encounter || rule.on?.approachIce || rule.on?.runStart)
      drive(table('runner', setup), run('hq'))
    if (rule.on?.steal || rule.on?.access || rule.on?.success || rule.on?.breach || rule.accessAbilities)
      drive(table('runner', setup), run('remote1'))
    if (rule.on?.score) drive(table('corp', p => {
      setup(p)
      p.corp.scored = []
      p.servers[2].root = [pick('offworld_office', false, { advancement: 4 })]
    }), a => a.kind === 'score')
    if (rule.on?.turnEnd) drive(table('runner', setup), end)
  }
}

// Natural child interruptions that a single-card sample cannot trigger.
for (const [id, server] of [['airbladex_jsrf_ed', 'konjin'], ['airbladex_jsrf_ed', 'tithe'],
  ['stick_and_poke', 'palisade'], ['umbrella', 'diviner']]) {
  const g = table('runner', p => {
    p.servers[0].ice = [server]
    // The duplicate prevention sources stress separate allocations.
    p.rig = id === 'umbrella' ? [id, 'monkeywrench']
      : id === 'stick_and_poke' ? [id, 'buffer_drive'] : [airblade(), airblade()]
  }, g => {
    if (id === 'umbrella') g.rig[1].host = g.servers.find(s => s.id === 'hq').ice[0]
  })
  drive(g, run('hq'), 0, a => a.kind === 'dynamic-ability')
}

for (const id of ['afterimage', 'banner', 'mu_safecracker', 'lampades', 'prognostic_q_loop', 'baker']) {
  for (const branch of [0, 1]) {
    const g = table('runner', p => {
      p.rig = [pick(id, false, counters(id)), recurring(), recurring(), recurring()]
      p.servers[0].ice = [id === 'banner' ? 'palisade' : 'tithe']
    })
    g.apply('runner', 'funding')
    drive(g, ['prognostic_q_loop', 'baker'].includes(id) ? use(id) :
      run(id === 'lampades' ? 'remote2' : 'hq'), branch, use(id))
  }
}

for (const id of ['world_tree', 'dreamnet', 'carnivore', 'gourmand', 'rotary']) {
  drive(table('runner', p => {
    p.rig = id === 'world_tree' ? [id, 'hermes', 'unity', 'unity', 'unity'] : [id, 'the_class_act']
    if (id === 'gourmand') p.corp.scored = ['aggressive_trendsetting']
    if (id === 'rotary') p.corp.identity = 'nbn_reality_plus'
  }), run(['carnivore', 'gourmand'].includes(id) ? 'remote2' : id === 'rotary' ? 'hq' : 'archives'))
}

for (const id of ['virtual_intelligence_p_i_you_can_call_me_vic', 'esa_afontov_eco_insurrectionist',
  'hoshiko_shiro_untold_protagonist', 'topan_ormas_leader']) {
  const damage = id === 'esa_afontov_eco_insurrectionist', start = id === 'hoshiko_shiro_untold_protagonist'
  drive(table(damage || start ? 'corp' : 'runner', p => {
    p.runner.identity = id
    p.rig = ['the_class_act', 'buffer_drive']
    if (damage) p.corp.hand = ['hypoxia']
  }, g => { if (start) g.runner.identity.marks.face = 1 }), damage ? play('hypoxia') : start ? end : use(id))
}

for (const id of ['vulture_fund', 'superdeep_borehole']) {
  drive(table(id === 'vulture_fund' ? 'corp' : 'runner', p => {
    p.corp.identity = 'editorial_division_ad_nihilum'
    p.corp.deck = ['hypoxia', ...corpCards]
    if (id === 'vulture_fund') p.corp.hand = [id]
    else p.servers[3].root = [pick(id, true, counters(id))]
  }), id === 'vulture_fund' ? play(id) : end)
}

for (const id of ['byte', 'nihilo_agent', 'witch_hunt']) {
  drive(table(id === 'byte' ? 'runner' : 'corp', p => {
    p.corp.identity = 'nbn_reality_plus'
    if (id === 'witch_hunt') p.corp.scored = [id]
    else p.servers[3].root = [pick(id, id !== 'byte')]
  }, g => { if (id === 'witch_hunt') g.corp.scored[0].marks.scored = g.serial }),
  id === 'byte' ? run('remote2') : end)
}

drive(table('runner', p => {
  p.corp.identity = 'nbn_reality_plus'
  p.servers[0].ice = ['lamplighter']
}, undefined, { mission: 'receipt', setup: {} }), run('hq'), 1)

drive(table('runner', p => {
  p.servers[2].root = ['bellona', pick('shackleton_grid')]
}, g => { g.corp.badPub = 1 }), run('remote1'))

{
  const first = planHeist('swift', 1, 1)
  const heist = { ...first, job: 'hq', stage: 4, sites: [{ ...first.sites[0], system: 'backup' }] }
  drive(table('runner', p => { p.rig = [airblade(), airblade()] }, undefined, { heist, setup: {} }), run('remote1'))
}

drive(table('runner', p => {
  p.rig = ['hermes', 'world_tree', 'unity', 'unity', 'unity']
  p.runner.hand = ['rejig', 'unity']
}), play('rejig'))

for (const [id, rule] of Object.entries(registry)) {
  if (cards[id]?.type === 'ice' && (rule.payRez || rule.additionalRezCost)) {
    drive(table('runner', p => {
      p.servers[0].ice = [pick(id, false)]
    }), run('hq'), 0, a => a.kind === 'rez')
  }
}

// Last costs, pass windows and simultaneous reactions have distinct
// resumption rules even when the same card supplies the final prompt.
drive(table('runner', p => {
  p.rig = ['lucky_charm']
  p.flags['success:hq'] = 1
  p.servers[1].ice = ['funhouse']
}), run('rd'))

drive(table('runner', p => {
  p.corp.identity = 'editorial_division_ad_nihilum'
  p.servers[3].root = [pick('luana_campos', true, { hostedBadPub: 1 })]
  p.corp.deck = ['hypoxia', ...corpCards]
}), run('remote2'), 1)

for (const id of ['carnivore', 'gourmand', 'lampades']) {
  const g = table('runner', p => {
    p.rig = [pick(id, false, counters(id)), recurring(), recurring(), recurring()]
    if (id === 'gourmand') p.corp.scored = ['aggressive_trendsetting']
  })
  g.apply('runner', 'funding')
  drive(g, run('remote2'), 0, a => a.accessSource === id)
}

for (const id of ['digital_rights_management', 'meeting_of_minds', 'complete_image', 'the_price',
  'illumination', 'transfer_of_wealth', 'muse']) {
  const { side } = cards[id]
  drive(table(side, p => {
    p[side].hand = [id, ...p[side].hand.slice(0, 4)]
    p.corp.identity = 'nbn_reality_plus'
    p.runner.deck = ['steelskin_scarring', 'strike_fund', 'the_class_act', 'leech', ...runnerCards]
    p.servers[1].ice = []
    p.flags.lastHQ = 0
    if (id === 'complete_image') {
      p.runner.scored = ['offworld_office', 'offworld_office']
      p.runner.hand = ['steelskin_scarring']
    }
    if (id === 'muse') p.rig = ['unity', 'unity', 'unity', 'unity']
  }), play(id))
}

drive(table('corp', p => {
  p.rig = ['lago_paranoa_shelter']
  p.runner.deck = ['strike_fund', ...runnerCards]
}), play('nico_campaign'))

drive(table('runner', p => {
  p.corp.identity = 'bangun_when_disaster_strikes'
  p.rig = ['buffer_drive']
}, g => { g.servers.find(s => s.id === 'remote1').root[0].faceup = true }), run('remote1'))

drive(table('runner', p => {
  p.corp.identity = 'ob_superheavy_logistics_extract_export_excel'
  p.servers[0].ice = [pick('stavka', false)]
}), run('hq'), 0, a => a.kind === 'rez')

drive(table('runner', p => {
  p.servers[2].root.push(pick('zato_city_grid'))
  p.servers[2].ice = ['tithe']
  p.rig = [airblade()]
}), run('remote1'))

for (const id of ['audrey_v2', 'pressure_spike']) {
  const g = table('runner', p => {
    p.runner.hand = ['strike_fund']
    p.rig = [id, recurring(), recurring()]
    p.servers[0].ice = ['palisade']
  })
  g.apply('runner', 'funding')
  drive(g, run('hq'), 0, use(id))
}

// Install reactions nested in an ice swap belong to that particular swap.
drive(table('runner', p => {
  p.corp.identity = 'a_teia_ip_recovery'
  p.servers[2].ice = ['tatu_bola']
}), run('remote1'), 0, a => a.kind === 'dynamic-ability')

drive(table('runner', p => {
  p.corp.scored = ['project_yagi_uda']
  p.servers[3].root.push(pick('tranquility_home_grid'))
}, g => { g.corp.scored[0].counters.agenda = 1 }), run('remote2'), 0, use('project_yagi_uda'))

// Second accesses, extra costs and optional hosts require specific hands,
// legal alternatives or prior successes at more than one central server.
drive(table('runner', p => {
  p.flags = { 'success:hq': 1, 'success:rd': 1, 'success:archives': 1 }
  p.runner.hand = ['deep_dive']
}), play('deep_dive'))

drive(table('runner', p => {
  p.servers[1].ice = []
  p.rig = [pick('wake_implant_v2a_jrj', false, { power: 2 })]
}), run('rd'))

drive(table('runner', p => {
  p.runner.hand = ['dr_nuka_vrolyck']
  p.rig = ['hackerspace']
}), play('dr_nuka_vrolyck'))

drive(table('runner', p => {
  p.servers[1].ice = []
  p.corp.identity = 'poetri_luxury_brands_all_the_rage'
  p.corp.hand = ['manegarm_skunkworks']
}), run('rd'), 0, a => a.server === 'rd')

drive(table('runner', p => {
  p.runner.hand = ['bravado']
  p.clicks = 2
  p.servers = [{ id: 'remote1', ice: ['palisade'], root: [pick('cold_site_server', true, { power: 2 })] }]
}), play('bravado'))

drive(table('corp', p => {
  p.corp.hand = ['flood_the_market']
  p.servers[2].ice = ['tree_line']
}), play('flood_the_market'))

drive(table('corp', p => {
  p.corp.discard = ['piranhas', 'tithe']
  p.corp.hand = ['reanimation_protocol']
}), play('reanimation_protocol'))

// These runs reach their next decision only with a particular second
// card or opposing answer (forced encounters, copied arrows and rez costs).
for (const id of ['hafrun', 'lycian_multi_munition', 'bloop', 'konjin', 'mycoweb', 'tithe']) {
  const g = table('runner', p => {
    p.servers[0].ice = [pick(id, ['konjin', 'mycoweb'].includes(id))]
    if (id === 'bloop') p.servers[1].ice = ['echo', 'bloop']
    if (id === 'mycoweb') p.servers[1].ice = [pick('tithe', false), 'tithe', 'diviner']
    if (id === 'tithe') p.corp.identity = 'thunderbolt_armaments_peace_through_power'
  })
  drive(g, run('hq'), 0, a => a.kind === 'rez' ||
    (g.decisionState().choice.choose === 'install-ice-from-archives' && a.mode === 'decline') ||
    (g.actingSeat === 'runner' && a.mode === 1))
}

for (const id of ['letheia_nisei', 'ganked', 'nanisivik_grid']) {
  const g = table('runner', p => {
    p.servers[2].root.push(pick(id, id !== 'ganked'))
    p.servers[2].ice = ['tithe']
  }, g => {
    if (id === 'nanisivik_grid') g.corp.discard[0].faceup = false
  })
  drive(g, run('remote1'), 0, a => a.id === id || (g.actingSeat === 'runner' && a.mode === 1))
}

for (const id of ['mystic_maemi', 'paladin_poemu', 'trickster_taka']) {
  drive(table('runner', p => {
    p.rig = [pick(id, false, { credit: 3 }), 'daily_casts']
  }), end)
}

drive(table('corp', p => {
  p.corp.hand = ['business_as_usual']
  p.rig = [pick('leech', false, { virus: 3 }), pick('fermenter', false, { virus: 1 })]
}), play('business_as_usual'), 1)

drive(table('runner', p => {
  p.rig = ['cookbook']
  p.runner.hand = ['leech']
}), play('leech'))

drive(table('corp', p => {
  p.rig = ['the_nihilist', pick('leech', false, { virus: 2 }), pick('fermenter', false, { virus: 2 })]
}), end)

drive(table('corp', p => {
  p.corp.hand = ['unleash']
  p.servers[0].ice = [pick('tithe', false), pick('palisade', false)]
}), play('unleash'))
