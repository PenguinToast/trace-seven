// Additional prepared tables for Reboot decisions that need an enclosing
// run or score. The recorder watches real Match.apply calls.
import { Match } from '../../engine.ts'
import { puzzleDecks } from '../../puzzles/setup.ts'

const runnerCards = ['sure_gamble', 'daily_casts', 'unity', 'mantle']
function drive(side, prepare, action, prefer = () => false) {
  const p = {
    title: 'Reboot practice', side, clicks: side === 'corp' ? 3 : 4,
    corp: {
      identity: 'the_syndicate_profit_over_principle', credits: 10, hand: ['hedge_fund'],
      deck: ['ice_wall', 'pad_campaign', 'hedge_fund', 'tithe'],
    },
    runner: {
      identity: 'the_catalyst_convention_breaker', credits: 10, hand: runnerCards, deck: runnerCards,
    },
    servers: [], rig: [],
  }
  prepare(p)
  const { corp, runner } = puzzleDecks(p)
  const g = new Match('reboot', corp, runner, undefined, { position: p, restore() {} })
  let started = false
  for (let i = 0; !g.winner && i < 50; i++) {
    const { phase, actions } = g.project(g.actingSeat)
    if (phase === 'action' && started) return
    const first = !started && actions.find(action)
    if (first) started = true
    else if (!started && phase === 'action') throw Error('Missing prepared action')
    const next = first || actions.find(prefer) || actions.find(a => a.kind === 'continue') || actions[0]
    g.apply(g.actingSeat, next.key)
  }
}

for (const id of ['reboot_bowstring', 'reboot_mastiff', 'reboot_red_carpet', 'reboot_talent_scout', 'reboot_thicket']) {
  drive('runner', p => {
    p.servers = [{ id: 'hq', ice: [{ id, rezzed: true }] }]
  }, a => a.kind === 'run' && a.server === 'hq', a => a.kind === 'ability' && a.id === id)
}

drive('corp', p => {
  p.servers = [{ id: 'remote1', root: [{ id: 'reboot_psychomagnetic_pulse', counters: { advancement: 6 } }] }]
  p.rig = ['unity', 'cleaver']
}, a => a.kind === 'score')
