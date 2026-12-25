import assert from 'node:assert/strict'
import { seededRoom } from './choiceMatch.mjs'
import { responsive, reachable } from './responsive.mjs'

// A real archived action window with six points on each side. The first
// report, the final board and a returning seat must all identify the draw.
async function exchange(server, t) {
  const format = 'unlimited'
  const position = {
    id: 'exchange', title: 'Exchange of Information', side: 'corp', clicks: 3,
    corp: { identity: 'nbn_making_news', credits: 5, hand: ['exchange_of_information'],
      scored: ['project_atlas', 'project_atlas', 'merger'] },
    runner: { identity: 'noise_hacker_extraordinaire', credits: 5, tags: 1,
      scored: ['project_vitruvius', 'project_vitruvius', 'global_food_initiative'] },
  }
  const deck = (side, cards) => ({ name: side, format, side, identity: position[side].identity, cards })
  const { id, corp, runner, move, watch } = await seededRoom(server, t, 'Agenda exchange', {
    corp: deck('corp', { exchange_of_information: 1, merger: 1, global_food_initiative: 1,
      project_atlas: 2, project_vitruvius: 2 }),
    runner: deck('runner', {}),
  }, { format, seed: 'exchange', position })
  await move(corp, 'play')
  for (const id of ['merger', 'global_food_initiative']) {
    const { view } = await watch(corp)
    const option = view.actions.find(a => a.id === id)
    assert.ok(option, id)
    await move(corp, option.key)
  }
  for (const peer of [corp, runner]) {
    const { brief, view } = await watch(peer)
    assert.equal(brief.winner, 'draw')
    assert.equal(view.corp.points, 7)
    assert.equal(view.runner.points, 7)
  }
  return { corp, runner, id }
}

responsive('Simultaneous agenda wins', async ({ server, t, open, press }) => {
  const { runner, id } = await exchange(server, t)
  const page = await open('/match/' + id, runner)
  const result = page.locator('.matchEnd')
  await reachable(result.getByRole('heading', { name: 'Game drawn' }))
  const board = result.locator('[data-review=board]')
  await reachable(board)
  await press(board)
  await page.locator('.task').getByText(/Game drawn/i).first().waitFor()
})
