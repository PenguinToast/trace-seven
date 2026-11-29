// Keep the table mounted and animations enabled across decisions. Only use
// real engine commands from the UI, and check where the chosen copies end up.
import assert from 'node:assert/strict'
import { privateBoard } from '../../server/model.ts'
import { add, rez } from '../rulings/rigCases.ts'
import { deal } from './browserDeals.mjs'

export async function walkthrough(p, press, sent, touch) {
  const button = name => p.getByRole('button', { name, exact: true })
  const face = piece => p.locator('.face[data-uid="' + piece.uid + '"]')
  const confirm = p.locator('[data-commit-picks]:visible').last()
  async function play({g, target}) {
    const side = target.owner, id = crypto.randomUUID()
    let revision = 0
    const render = () => p.evaluate(s => window.show(s.view, s.id, s.revision),
      {view: privateBoard(g.project(side), side), id, revision: revision++})
    async function move(control) {
      await press(control)
      const commands = await sent()
      assert.equal(commands.length, 1, target.id)
      g.record(side, commands[0].key, commands[0].plan)
      await render()
    }
    await render()
    await move(face(target))
    return move
  }
  {
    const state = deal('cultivate'), {g} = state
    const [last, draw, mid, first, trash] = ['palisade','offworld_office','whitespace','palisade','nico_campaign']
      .map(id => add(g, id, 'deck'))
    const move = await play(state)
    await move(p.locator('.pickCard').filter({ hasText: 'Nico Campaign' }))
    await move(p.locator('.pickCard').filter({ hasText: 'Offworld Office' }))
    const rows = p.locator('.deckOrder li')
    if (touch) {
      await press(rows.last().locator('.orderArrows button').first())
      await press(rows.nth(1).locator('.orderArrows button').first())
    } else {
      const handle = await rows.last().locator('.orderNumber').boundingBox()
      const to = await rows.first().boundingBox()
      await p.mouse.move(handle.x + 12, handle.y + 15)
      await p.mouse.down()
      await p.mouse.move(to.x + 12, to.y + 15, {steps: 12})
      await p.mouse.up()
    }
    await press(button('View board'))
    await press(p.getByRole('button', { name: /Arrange R&D/ }))
    await press(rows.last().locator('.orderFace'))
    await press(rows.nth(1).locator('.orderFace'))
    assert.deepEqual(await sent(), [])
    await move(confirm)
    assert.deepEqual(g.corp.deck.slice(0, 3), [last, mid, first])
    assert.equal(draw.zone, 'hand')
    assert.equal(trash.zone, 'discard')
  }
  {
    const state = deal('realloc'), {g} = state
    const a = rez(g, 'palisade', 'new'), b = rez(g, 'karuna', 'rd')
    const move = await play(state)
    await press(face(a))
    await press(face(b))
    await press(button('Deselect Palisade'))
    assert(!await confirm.isEnabled())
    await press(face(a))
    assert.deepEqual(await sent(), [])
    const credits = g.corp.credits
    await move(confirm)
    assert(!a.rezzed && !b.rezzed)
    assert.equal(g.corp.credits, credits + 7)
  }
  {
    const state = deal('simulation_reset'), {g} = state
    const old = add(g, 'karuna', 'discard')
    const [a, b] = ['offworld_office', 'hedge_fund'].map(id => g.corp.hand.find(t => t.id === id))
    const move = await play(state)
    const size = g.corp.hand.length
    await press(face(a))
    await press(face(b))
    assert.deepEqual(await sent(), [])
    await move(confirm)
    assert.equal(a.zone, 'discard')
    assert.equal(a.marks.trashBatch, b.marks.trashBatch)
    // The next instruction opens Archives with an empty draft, including
    // the two new copies. Either shuffled card might be drawn right back.
    assert(!await confirm.isEnabled())
    for (const piece of [a, old]) await press(p.locator('.pickCard').filter({hasText: piece.card.title}))
    await move(confirm)
    assert.equal(b.zone, 'discard')
    assert([a, old].every(t => t.zone === 'deck' || t.zone === 'hand'))
    assert.equal(g.corp.hand.length, size)
    assert(state.target.marks.removed)
  }
  {
    const state = deal('red_level_clearance'), {g} = state
    const drawn = add(g, 'palisade', 'deck')
    const move = await play(state)
    const clicks = g.corp.clicks
    await move(button('Draw 2 cards'))
    assert.equal(drawn.zone, 'hand')
    await move(button('Gain 1 click'))
    assert.equal(g.corp.clicks, clicks + 1)
    assert.equal(state.target.zone, 'discard')
  }
}
