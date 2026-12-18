import test from 'node:test'
import assert from 'node:assert/strict'
import { plans, probe } from './tag_probe.ts'

const seb = 'sebastiao_souza_pessoa_activist_organizer', event = 'privileged_access'
const draw = 'amanuensis', gain = 'valentina_ferreira_carvalho'

test('Privileged Access and the identity can resolve in either order before the Corp reward', () => {
  for (const index of [0, 1]) {
    const steps = probe(plans[index]).filter(r => r.type === 'step')
    const tag = steps.find(r => r.actions[0].trigger === 'tag')!
    assert.deepEqual(tag.actions.map(a => a.id), [seb, event])
    assert.equal(tag.actions[tag.choice].id, index ? event : seb)
    assert.equal(tag.view.runner.tags, 1)
    assert.equal(tag.view.run?.phase, 'success')
    const offer = steps[tag.step + 1], reward = steps[tag.step + 2]
    assert.equal(offer.side, 'runner')
    assert.equal(offer.actions[0].pickPurpose, 'install')
    assert.equal(reward.side, 'corp')
    assert.equal(reward.actions[reward.choice].mode, index ? 'draw' : 'gain')
    assert.equal(steps[reward.step + 1].phase, 'response')
  }
})

test('Runner removal orders optional draw and payment before Synapse, Corp removal does neither', () => {
  for (const index of [2, 3, 4]) {
    const steps = probe(plans[index]).filter(r => r.type === 'step')
    const order = steps.find(r => r.actions[0].trigger === 'removeTag')
    const last = steps.at(-1)!
    const install = steps.find(r => r.side === 'corp' && r.actions[0].pickPurpose === 'install')!
    assert.equal(install.view.runner.tags, 0)
    assert.equal(last.phase, 'response')
    if (index === 4) {
      assert.equal(order, undefined)
      assert.equal(last.state.runner.credits, 1)
      assert.equal(last.state.corp.credits, install.state.corp.credits + 2)
      continue
    }
    assert.deepEqual(order!.actions.map(a => a.id), [draw, gain])
    assert.equal(order!.actions[order!.choice].id, index === 2 ? draw : gain)
    const answer = steps[order!.step + 1]
    assert.equal(answer.actions[answer.choice].answer, index === 2)
    assert.equal(install.step, answer.step + 1)
    assert.equal(install.state.runner.credits, order!.state.runner.credits + 1)
    assert.equal(install.state.runner.hand.length, order!.state.runner.hand.length + (index === 2 ? 2 : 0))
    assert.equal(last.state.servers.some(s => s.id === 'remote1'), index === 2)
  }
})
