// Capture real paid windows for the virus breakers and their support cards.
import { add, agenda, fixture, identity, install, live, start, step } from '../rulings/corpRulingsHelpers.ts'

function choose(g, match) {
  const actions = g.project(g.actingSeat).actions
  const choice = actions.find(match)
  if (!choice) throw Error('Missing action in ' + actions.map(a => a.label).join(' / '))
  g.apply(g.actingSeat, choice.key)
}

for (const [breaker, ice] of [['dvesha', 'wall_of_static'], ['moha', 'enigma'], ['raga', 'neural_katana']]) {
  const g = fixture()
  g.active = 'runner'
  start(g)
  live(g, ice, 'rd')
  const p = install(g, 'reboot_' + breaker)
  install(g, 'cyberfeeder')
  g.manualFunding.runner = true
  step(g, 'credit')
  choose(g, a => a.kind === 'run' && a.server === 'rd')
  choose(g, a => a.card === p.uid && a.kind === 'ability' && !a.dynamic)
  choose(g, () => true)
}

{
  const g = fixture()
  g.active = 'runner'
  start(g)
  identity(g, 'noise_hacker_extraordinaire')
  install(g, 'district_99')
  live(g, 'wall_of_static', 'rd')
  const p = install(g, 'reboot_p3tri')
  step(g, 'credit')
  choose(g, a => a.card === p.uid && a.kind === 'ability')
  choose(g, () => true)
}

{
  const g = fixture()
  start(g)
  add(g, 'reboot_vipaka', 'discard')
  const p = agenda(g, 'project_atlas')
  step(g, 'credit')
  choose(g, a => a.card === p.uid && a.kind === 'score')
}
