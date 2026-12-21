import assert from 'node:assert/strict'
import { amountOffers } from '../../ui/table/amountOffers.ts'
import { traceOffers } from '../../ui/table/traceBids.ts'

// Only bids and offers recognized by the board are amounts. Numeric modes
// elsewhere may be positions in a list or subroutine numbers.
export async function amountInput({ p: page, press }, { view, key }) {
  if (view.funding) {
    // With two sources, the first amount determines the whole payment.
    const { cost, sources } = view.funding
    if (sources.length !== 2 || sources.some(s => s.suggested == null || s.assigned != null)) return false
    const amount = view.actions.find(a => a.key === key).mode
    const fundingPlan = sources.map((s, i) => ({ source: s.uid ?? s.kind, amount: i ? cost - amount : amount }))
    const steps = page.locator('.fundingRow .fundingStep')
    const delta = amount - sources[0].suggested
    for (let i = 0; i < Math.abs(delta); i++) await press(steps.first().locator('button').nth(delta > 0 ? 1 : 0))
    assert.deepEqual(await steps.locator('input').evaluateAll(nodes => nodes.map(n => Number(n.value))),
      fundingPlan.map(s => s.amount))
    assert.deepEqual(await page.evaluate(() => window.moved), [])
    await press(page.locator('.fundingFooter button[data-action="' + key + '"]'))
    assert.deepEqual(await page.evaluate(() => window.moved), [{ key, plan: { fundingPlan } }])
    return true
  }
  const menu = amountOffers(view, view.actions)
  if (!menu && !view.traceBid && !view.psiBid) return false

  const submit = page.locator('button[data-action="' + key + '"]:visible').last()
  let typed = false
  // Secret bids, quick responses, decline and the suggested amount already
  // have their own buttons. Adjust only when the requested answer needs it.
  if (!(await submit.isVisible())) {
    if (view.traceBid) {
      const panel = page.locator('.traceBid')
      const { spends } = traceOffers(view.traceBid, view.actions)
      const index = spends.findIndex(a => a.key === key)
      if (index < 0 || !(await panel.isVisible())) return false
      const step = panel.locator('.traceStep')
      if (!(await step.isVisible())) await press(panel.locator('fieldset > button.bare'))
      const select = step.locator('select')
      const current = Number(await select.inputValue())
      const delta = index - spends.findIndex(a => a.mode === current)
      const change = step.locator(':scope > button').nth(delta > 0 ? 1 : 0)
      for (let i = 0; i < Math.abs(delta); i++) await press(change)
    } else if (menu) {
      const panel = page.locator('.amountChoices')
      const index = menu.indices.get(key)
      if (index === undefined || !(await panel.isVisible())) return false
      const segment = panel.locator('.amountSegments button').nth(index)
      if (await segment.isVisible()) await press(segment)
      else if (index === 0 || index === menu.options.length - 1) {
        await panel.getByRole('slider').press(index === 0 ? 'Home' : 'End')
      } else {
        const entry = panel.locator('.amountEntry')
        await entry.press('ControlOrMeta+a')
        await entry.pressSequentially(String(menu.options[index].amount))
        await entry.press('Enter')
        typed = true
      }
    } else return false

    assert.equal(await page.evaluate(() => window.moved.length), 0, 'Adjusting a bid or amount must not submit')
  }
  if (typed) {
    assert.ok(await submit.evaluate(button => document.activeElement === button))
    await page.keyboard.press('Enter')
  } else await press(submit)
  return true
}
