import assert from 'node:assert/strict'
import { responsive } from './responsive.mjs'

responsive('Format help never takes over a deck selection', async ({ open, press, choose, touch, mixedPrimary }) => {
  const page = await open('/decks')
  const button = page.locator('.myDeck .formatTrigger')
  const menu = page.locator('.formatMenu')
  const standard = menu.locator('[data-family=standard]')
  const tip = menu.locator('[data-family=standard] + .statTip:popover-open')
  async function selected(expected) {
    await menu.waitFor({ state: 'hidden' })
    assert.equal(await button.locator('strong').innerText(), expected)
  }

  // Reproduce a lost native popover on a real menu item. Both its click
  // and the subsequent blur must work without the optional description.
  await press(button)
  const startup = menu.locator('[data-family=startup]')
  await startup.evaluate(el => el.nextElementSibling.removeAttribute('popover'))
  await press(startup)
  await selected('Startup')

  await press(button)
  if (touch || mixedPrimary) {
    const finger = { pointerType: 'touch', isPrimary: true }
    await standard.dispatchEvent('pointerdown', finger)
    await tip.waitFor()
    await standard.dispatchEvent('pointerup', finger)
    await standard.dispatchEvent('click', { detail: 1 })
    assert.equal(await button.locator('strong').innerText(), 'Startup')
    assert(await menu.isVisible())
    await choose(standard)
  } else {
    await standard.hover()
    await tip.waitFor()
    await press(standard)
  }
  await selected('Standard')

  // Escape dismisses keyboard help first and leaves the focused row usable.
  await button.press('ArrowDown')
  await page.keyboard.press('ArrowDown')
  await menu.locator('[data-family=startup] + .statTip:popover-open').waitFor()
  await page.keyboard.press('Escape')
  assert(await startup.evaluate(el => el === document.activeElement))
  await page.keyboard.press('Enter')
  await selected('Startup')

  // Lose the attribute between the state check and the native call.
  await button.press('ArrowDown')
  await tip.waitFor()
  await tip.evaluate(el => {
    el.hidePopover = () => {
      el.removeAttribute('popover')
      HTMLElement.prototype.hidePopover.call(el)
    }
  })
  await page.keyboard.press('Enter')
  await selected('Standard')
})
