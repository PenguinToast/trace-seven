// Keep the table mounted and animations enabled across decisions. Only use
// real engine commands from the UI, and check where the chosen copies end up.
import assert from 'node:assert/strict'
import { cards } from '../../catalog.ts'
import { owns, raid, start } from './nativeTable.mjs'
import { deal } from './browserDeals.mjs'

export async function walkthrough(p, press, sent, touch) {
  const button = name => p.getByRole('button', { name, exact: true })
  const face = piece => p.locator('.face[data-uid="' + piece.uid + '"]')
  const confirm = p.locator('[data-commit-picks]:visible').last()
  {
    const g = raid('hq', {
      rig: ['e3_feedback_implants'], servers: [{ id: 'hq', ice: ['ansel_1_0'] }],
    })
    const ice = g.ice, id = crypto.randomUUID()
    const click = g.project('runner').actions.find(a => a.breakQuote)
    g.apply('runner', click.key, { breakPlan: { ice: ice.uid, subs: [2] } })
    const credits = g.runner.credits
    const render = revision => p.evaluate(s => window.show(s.view, s.id, s.revision),
      { view: g.project('runner'), id, revision })
    const rows = p.locator('.paidSubScroll .subRow')
    const paid = async index => {
      const commands = await sent()
      assert.equal(commands.length, 1)
      const [{key, plan}] = commands
      assert.deepEqual(plan.breakPlan.subs, [index])
      g.apply('runner', key, plan)
    }
    await render(0)
    await p.evaluate(() => document.fonts.ready)
    await rows.nth(1).scrollIntoViewIfNeeded()
    const box = await rows.nth(1).boundingBox()
    const x = box.x + box.width / 2, y = box.y + box.height / 2
    const here = () => touch ? p.touchscreen.tap(x, y) : p.mouse.click(x, y)
    await here()
    await paid(1)
    await render(1)
    // A repeated tap must land on the broken row, never the next payment.
    await here()
    assert.deepEqual(await sent(), [])
    assert.deepEqual(await rows.nth(1).boundingBox(), box)
    assert.equal(g.runner.credits, credits - 1)
    // On short screens scrolling the next row into view puts its center
    // under the previous tap. Aim elsewhere for a deliberate new payment.
    const first = rows.first()
    const size = await first.boundingBox()
    await first[touch ? 'tap' : 'click']({ position: { x: size.width / 4, y: size.height / 2 } })
    await paid(0)
    assert.equal(g.runner.credits, credits - 2)
    assert.ok(g.ice.subs.every(s => s.broken))
  }
  // Both buttons pass now. Only one may remember the pass. Check the
  // rendered emphasis too, including CSS applied by tooltip wrappers.
  for (const keep of [false, true]) {
    const g = start({
      side: 'corp', servers: [{ id: 'remote1', root: ['nico_campaign'] }],
    }, { timing: { corp: { stops: { response: 'always' } } } })
    const render = async shortcut => {
      const view = g.project('corp')
      await p.mouse.move(0, 0)
      await p.evaluate(v => window.show(v), view)
      const commands = p.locator('.task .commands')
      const pass = p.locator('.progressDock [data-kind=continue]')
      const other = commands.locator('[data-shortcut-command=' + shortcut + ']')
      const emphasis = button => button.evaluate(el => {
        const s = getComputedStyle(el)
        return [s.fontFamily, s.fontSize, s.fontWeight, s.textAlign, s.justifyContent,
          s.textTransform, s.color, s.backgroundColor, s.backgroundImage, s.borderColor, s.minHeight]
      })
      assert.deepEqual(await emphasis(other), await emphasis(pass), shortcut)
      return { pass, other }
    }
    const { pass, other } = await render('keep')
    await press(keep ? other : pass)
    const moves = await sent()
    assert.equal(moves.length, 1)
    const { key, plan } = moves[0]
    assert.equal(key, g.project('corp').actions.find(a => a.keepTurnPass).key)
    assert.equal(!!plan?.keepTurnPass, keep)
    g.apply('corp', key, plan)
    assert.equal(!!g.project('corp').turnPasses?.length, keep)
    await press((await render('plan')).other)
    assert.deepEqual(await sent(), [], 'Opening a private plan must not pass priority')
    await press(button('Cancel planning'))
  }
  async function play({g, target}) {
    const side = target.owner, id = crypto.randomUUID()
    let revision = 0
    const render = () => p.evaluate(s => window.show(s.view, s.id, s.revision),
      {view: g.project(side), id, revision: revision++})
    async function move(control) {
      await press(control)
      const commands = await sent()
      assert.equal(commands.length, 1, target.id)
      g.apply(side, commands[0].key, commands[0].plan)
      await render()
    }
    await render()
    await move(face(target))
    return move
  }
  {
    const state = deal('cultivate', {
      corp: { deck: ['nico_campaign', 'palisade', 'whitespace', 'offworld_office', 'palisade'] },
    }), { g } = state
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
    assert.equal(g.corp.deck, 3)
    assert.equal(g.corp.hand.filter(f => f.id === 'offworld_office').length, 2)
    assert(g.corp.discard.some(f => f.id === 'nico_campaign'))
    // Draw from the reordered deck through ordinary choices.
    g.pick(a => a.kind === 'draw')
    assert.equal(g.corp.hand.at(-1).id, 'palisade')
    g.pick(a => a.kind === 'draw')
    assert.equal(g.corp.hand.at(-1).id, 'whitespace')
  }
  {
    const state = deal('realloc', { servers: [
      { id: 'remote2', ice: ['palisade'] }, { id: 'rd', ice: ['karuna'] },
    ] }), { g } = state
    const a = g.server('remote2').ice[0], b = g.server('rd').ice[0]
    const move = await play(state)
    await press(face(a))
    await press(face(b))
    await press(button('Deselect Palisade'))
    assert(!await confirm.isEnabled())
    await press(face(a))
    assert.deepEqual(await sent(), [])
    const credits = g.corp.credits
    await move(confirm)
    assert(!g.server('remote2').ice[0].rezzed && !g.server('rd').ice[0].rezzed)
    assert.equal(g.corp.credits, credits + 7)
  }
  {
    const state = deal('simulation_reset', { corp: { discard: ['karuna'] } }), { g } = state
    const [old] = g.corp.discard
    const [a, b] = ['offworld_office', 'hedge_fund'].map(id => g.corp.hand.find(t => t.id === id))
    const move = await play(state)
    const size = g.corp.hand.length
    await press(face(a))
    await press(face(b))
    assert.deepEqual(await sent(), [])
    await move(confirm)
    assert(owns(g.corp.discard, a) && owns(g.corp.discard, b))
    // The next instruction opens Archives with an empty draft, including
    // the two new copies. Either shuffled card might be drawn right back.
    assert(!await confirm.isEnabled())
    for (const piece of [a, old]) await press(p.locator('.pickCard').filter({hasText: cards[piece.id].title}))
    await move(confirm)
    assert.deepEqual(g.corp.discard.map(f => f.uid), [b.uid])
    assert.equal(g.corp.hand.length, size)
    assert(owns(g.corp.other, state.target))
  }
  {
    const state = deal('red_level_clearance', { corp: { deck: ['palisade', 'ice_wall'] } }), { g } = state
    const move = await play(state)
    const clicks = g.corp.clicks
    const effect = mode => {
      const a = g.project('corp').actions.find(a => a.mode === mode)
      return p.locator('.task .abilityUse[data-action="' + a.key + '"]')
    }
    await move(effect('draw-2-cards'))
    assert(g.corp.hand.some(f => f.id === 'palisade'))
    await move(effect('gain-1-click'))
    assert.equal(g.corp.clicks, clicks + 1)
    assert(owns(g.corp.discard, state.target))
  }
}
