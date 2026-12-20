// Prepared score and action windows for Reboot abilities that own new
// selections. Capture Match.apply boundaries, including nested reactions.
import { add, agenda, fixture, identity, install, live, scored, step } from '../rulings/corpRulingsHelpers.ts'

function capture(setup, kind) {
  const g = fixture()
  const card = setup(g)
  step(g, 'keep')
  step(g, 'keep')
  for (let i = 0; i < 40; ++i) {
    const view = g.project(g.actingSeat)
    const wanted = kind && view.actions.find(a => a.kind === kind && a.card === card.uid)
    if (wanted) kind = undefined
    else if (view.phase === 'action') {
      if (kind) throw Error('Missing ' + kind + ' for ' + card.id)
      return g
    }
    const choice = wanted ?? view.actions.find(a => a.kind === 'continue') ??
      view.actions.find(a => a.answer === true) ?? view.actions[0]
    g.apply(g.actingSeat, choice.key)
  }
  throw Error('Unfinished Corp window')
}

for (const id of ['veterans_program', 'character_assassination', 'priority_requisition',
  'license_acquisition', 'genetic_resequencing', 'the_future_is_now']) {
  capture(g => {
    if (id === 'veterans_program') g.corp.badPub = 3
    if (id === 'character_assassination') {
      install(g, 'daily_casts')
      install(g, 'liberated_account')
    }
    if (id === 'priority_requisition') {
      install(g, 'ice_wall', 'rd')
      install(g, 'ice_wall', 'hq')
    }
    if (id === 'license_acquisition') {
      add(g, 'red_herrings')
      add(g, 'red_herrings', 'discard')
    }
    return agenda(g, 'reboot_' + id)
  }, 'score')
}
capture(g => {
  install(g, 'ice_wall', 'rd').installed = -1
  install(g, 'ice_wall', 'hq').installed = -1
  return scored(g, 'reboot_astroscript_pilot_program', 1)
}, 'ability')
capture(g => {
  identity(g, 'jemison_astronautics_sacrifice_audacity_success')
  install(g, 'ice_wall', 'rd')
  for (const id of ['domestic_sleepers', 'hostile_takeover', 'project_beale', 'reboot_breaking_news']) scored(g, id)
  return add(g, 'reboot_24_7_news_cycle')
}, 'play')
capture(g => {
  add(g, 'hedge_fund', 'discard')
  add(g, 'ice_wall', 'discard')
  scored(g, 'reboot_hades_fragment')
})
capture(g => {
  install(g, 'ice_wall', 'rd').counters.advancement = 3
  install(g, 'ice_wall', 'hq')
  install(g, 'ice_wall', 'archives')
  live(g, 'reboot_constellation_protocol')
})

const negotiation = capture(g => {
  add(g, 'reboot_aggressive_negotiation')
  return agenda(g, 'domestic_sleepers')
}, 'score')
step(negotiation, 'play', negotiation.corp.hand.find(p => p.id === 'reboot_aggressive_negotiation'))
