import assert from 'node:assert/strict'
import test from 'node:test'
import { add, fixture, play, rez } from '../rulings/rigCases.ts'
import { hardPilot } from './pilot.ts'

test('A tagged Runner avoids a lethal success unless the breach removes the threat or wins first', () => {
  for (const mode of ['empty Archives', 'winning steal', 'payable trash', 'short one credit']) {
    const g = fixture()
    const team = rez(g, 'reboot_dedicated_response_team', 'new')
    rez(g, 'encryption_protocol', 'new')
    add(g, 'sure_gamble')
    if (mode === 'winning steal') add(g, 'project_atlas', 'discard').faceup = true
    else add(g, 'project_atlas', 'deck')
    g.runner.tags = 1
    g.runner.credits = mode === 'short one credit' ? 4 : 5
    g.runner.clicks = 0
    g.runner.extraPoints = g.goal - 2
    g.check()
    const site = mode === 'empty Archives' || mode === 'winning steal' ? 'archives' : team.server!
    const pilot = hardPilot(g, 'runner', {
      project_atlas: 1, hedge_fund: 8, reboot_dedicated_response_team: 1, encryption_protocol: 1,
    })
    try {
      play(g.makeRun(site), pilot)
    } catch (error) {
      if (!g.winner) throw error
    }
    assert.equal(g.winner, mode === 'winning steal' ? 'runner' : undefined, mode)
    assert.equal(Boolean(g.flags.success), mode === 'winning steal' || mode === 'payable trash', mode)
    assert.equal(team.zone === 'discard', mode === 'payable trash', mode)
  }
})
