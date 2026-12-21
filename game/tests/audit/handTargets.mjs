// Both operations play immediately. Touch adjustment near their overlap
// must never play the neighbor or start dragging it.
import assert from 'node:assert/strict'
import { add, fixture, start } from '../rulings/corpRulingsHelpers.ts'
import { locales, tablePage, walkTableProfiles } from './browserTable.mjs'

const game = fixture(true)
const other = add(game, 'hedge_fund')
const first = add(game, 'accelerated_diagnostics')
game.corp.credits = 30
start(game)
const view = game.project('corp')
const play = card => view.actions.find(a => a.card === card.uid && a.kind === 'play').key
const key = play(first)

function exposed(button, edge) {
  button.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'instant' })
  const r = button.getBoundingClientRect()
  const y = r.y + (edge ? .85 : .5) * r.height
  const hits = x => button.contains(document.elementFromPoint(x, y))
  if (edge) {
    const x = r.x + r.width / 2
    if (!hits(x)) throw Error('The overlap fixture no longer hits the first card')
    return [x, y]
  }
  // Find the center of the visible strip, excluding the cards on top.
  let left = r.left, right = r.right
  while (left < right && !hits(left)) left++
  while (right > left && !hits(right)) right--
  if (right <= left) throw Error('No visible portion of the first card')
  return [(left + right) / 2, y]
}

async function testHand({ p, sent, touch }, { layout, engine, label, mixedPrimary }) {
  const show = () => p.evaluate(v => window.show(v, crypto.randomUUID()), view)
  const face = p.locator('.hand [data-action="' + key + '"]')
  await show()
  const overlap = ['820-1180', '660-659'].includes(layout.join('-'))
  if (overlap && engine === 'chromium') {
    const [x, y] = await face.evaluate(exposed, true)
    await p.touchscreen.tap(x, y)
    // A browser that doesn't adjust the press may play the intended card.
    assert((await sent()).every(move => move.key === key), label)
    await show()
    const cdp = await p.context().newCDPSession(p)
    for (const edge of [true, false]) {
      const [x, y] = await face.evaluate(exposed, edge)
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y - 50 }] })
      const dragged = p.locator('.hand [data-dragging]')
      if (!edge) await dragged.waitFor()
      if (await dragged.count()) assert.equal(await dragged.getAttribute('data-uid'), first.uid, label)
      await cdp.send('Input.dispatchTouchEvent', { type: 'touchCancel', touchPoints: [] })
      assert.deepEqual(await sent(), [], label)
    }
    await cdp.detach()
    await show()
  }
  const [x, y] = await face.evaluate(exposed, false)
  if (mixedPrimary) {
    const cdp = await p.context().newCDPSession(p)
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] })
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
    await cdp.detach()
  } else if (touch) await p.touchscreen.tap(x, y)
  else await p.mouse.click(x, y)
  assert.deepEqual((await sent()).map(m => m.key), [key], label)
  await show()
  await p.locator('.hand [data-action="' + play(other) + '"]').press('Enter')
  assert.deepEqual((await sent()).map(m => m.key), [play(other)], label)
}

await walkTableProfiles('Hand targets', async profile => {
  const [width, height] = profile.layout
  const table = await tablePage(width, height, false, { ...profile, locale: locales[profile.index % locales.length] })
  try {
    await testHand(table, profile)
    assert.deepEqual(table.errors, [])
  } finally {
    await table.p.close()
  }
})
