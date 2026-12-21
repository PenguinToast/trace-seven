import assert from 'node:assert/strict'
import { cardRows } from '../../ui/table/board.ts'

// Clicking a breaker can invoke a different shortcut (and a different
// payment). Open the card's commands to pay for a single activation.
export async function breakInput({ p, press, touch }, { view, key, plan }) {
  const a = view.actions.find(a => a.key === key)
  // A direct paid row answers Yes and selects a subroutine in one move.
  if (a.paidSub && !plan) plan = { breakPlan: { ice: a.paidSub.ice, subs: [a.paidSub.eligible[0]] } }
  const breaks = plan?.breakPlan
  const pump = a.dynamic === 'pump' || a.terms?.effect?.key === '+{0} strength'
  const shortcut = a.kind === 'ability' &&
    view.actions.some(o => o.card === a.card && o.dynamic === 'auto-pump-and-break')
  if (!breaks && !a.breakCount && !pump && !shortcut && a.exceptSub === undefined) return false
  const sent = () => p.evaluate(() => window.moved)
  const submit = p.locator('.task button[data-action="' + key + '"]:visible').last()
  if (a.exceptSub !== undefined) {
    await press(p.locator('.face[data-uid="' + a.card + '"]:visible').first())
    const picker = p.locator('.exceptionPicker')
    const leave = picker.locator('button[data-sub="' + a.exceptSub + '"]')
    if (touch) await leave.tap({ position: { x: 18, y: 18 } })
    else await press(leave)
    assert.equal(await leave.getAttribute('aria-pressed'), 'true')
    assert.equal(await picker.locator('.subRow[aria-pressed=true]').count(), 1)
    assert.deepEqual(await sent(), [], 'Previewing the exception must not trash the breaker')
    await press(submit)
  } else if (breaks) {
    const quote = a.paidSub ?? a.breakQuote
    assert.equal(quote.ice, breaks.ice)
    for (const i of breaks.subs) {
      assert(quote.eligible.includes(i))
      const row = p.locator('.task button.subRow[data-sub="' + i + '"]')
      // On short screens the scroll to Pay can put its center exactly
      // where the last row was. Tap the row number, then the payment.
      if (touch) await row.tap({ position: { x: 18, y: 18 } })
      else await press(row)
      if (!a.paidSub) {
        assert.equal(await row.getAttribute('aria-pressed'), 'true')
        assert.deepEqual(await sent(), [])
      }
    }
    if (!a.paidSub) await press(submit)
  } else if (await submit.isVisible()) await press(submit)
  else {
    const face = p.locator('.face[data-uid="' + a.card + '"]:visible').first()
    if (touch) await face.press('Shift+F10')
    else await face.click({ button: 'right' })
    assert.deepEqual(await sent(), [], 'Opening the command menu must not pay')
    const live = cardRows(view.actions.filter(o => o.card === a.card && o.kind === a.kind), [])
    const buttons = p.locator('.cardQuickMenu .quickMove[data-kind="' + a.kind + '"]')
    await buttons.first().waitFor()
    assert.equal(await buttons.count(), live.length)
    await press(buttons.nth(live.indexOf(a)))
  }
  // A grip boost reviews the payment before submitting either action.
  // The manual boost scenario trashes the first card in hand.
  if (a.gripPump && !breaks) {
    assert.deepEqual(await sent(), [])
    const uid = plan?.gripBreak?.cards[0] ?? view.runner.hand[0].uid
    await press(p.locator('.pickCard[data-action="' + uid + '"]'))
    plan ??= { gripBreak: { subs: [], cards: [uid] } }
  }
  const commands = await sent()
  assert.equal(commands.length, 1)
  assert.equal(commands[0].key, key)
  assert.deepEqual(commands[0].plan ?? {}, plan ?? {})
  return true
}
