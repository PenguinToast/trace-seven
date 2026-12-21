import assert from 'node:assert/strict'
import { pickDraft } from '../../ui/cards/pickDraft.ts'
import { cardChoices, discardPrompt, isCardPick } from '../../ui/table/board.ts'

// Batch controls send one command for several consecutive engine decisions.
// Preserve the recorded first key, then add only the minimum legal extras.
export async function batchInput({ p: page, press }, { view, key }) {
  const first = view.actions.find(a => a.key === key)
  const pile = first.pickByTitle &&
    ['corp', 'runner'].find(side => view[side].discard.some(f => f.uid === first.card))
  if (!view.pickGroup && !first.discardCount && !pile) return false
  const discard = first.discardCount && discardPrompt(view, view.actions)
  const choices = cardChoices(view, view.actions)
  const draft = isCardPick(first) && pickDraft(view, choices)
  const groupedCopy = pile && choices?.items.some(item => item.a !== first && item.copies.includes(first))
  if (!discard && !draft && !groupedCopy) return false
  async function confirm(button, plan) {
    assert.equal(await page.evaluate(() => window.moved.length), 0, 'Batch edit already submitted')
    await press(button)
    assert.deepEqual(await page.evaluate(() => window.moved), [{ key, plan }])
    return true
  }

  if (discard) {
    const hand = view[view.side].hand.map(f => f.uid)
    const available = discard.end ? hand : discard.choices.map(a => a.card)
    const ordered = discard.end ? hand : [first.card, ...available.filter(uid => uid !== first.card)]
    const discards = ordered.slice(0, discard.count)
    if (discard.count !== available.length) {
      for (const card of discards) await press(page.locator('.markDiscard').nth(hand.indexOf(card)))
    }
    return confirm(page.locator('.commitDiscards'), { discards })
  }

  // The chooser groups interchangeable prints. The discard pile still
  // offers each physical copy, including a specific facedown Archives card.
  if (groupedCopy && !draft) {
    const back = page.locator('.pickFooter > button.bare')
    if (await back.isVisible()) await press(back)
    await press(page.locator('.pileReady[data-discard="' + pile + '"]:visible').first())
    const copy = page.locator('.eligible .face[data-uid="' + first.card + '"]')
    return confirm(copy, {})
  }

  if (!(await page.locator('.pickFooter').isVisible())) await press(page.locator('.pickOpener'))
  const toggle = k => press(page.locator('.pickCard[data-action="' + k + '"]'))
  const pickKeys = draft.keys.slice()
  if (draft.ordering) {
    // Put the requested copy first with the board's two-tap swap.
    const at = pickKeys.indexOf(key)
    assert.ok(at >= 0, 'Ordered copy unavailable')
    if (at > 0) {
      const order = page.locator('.orderFace')
      await press(order.nth(at))
      await press(order.first())
      pickKeys[at] = pickKeys[0]
      pickKeys[0] = key
    }
  } else if (draft.full) {
    // Some forced groups start with everything selected. Re-add preceding
    // picks to move them to the end without changing which cards are paid.
    const at = pickKeys.indexOf(key)
    assert.ok(at >= 0, 'Preselected copy unavailable')
    for (const k of pickKeys.splice(0, at)) {
      await toggle(k)
      await toggle(k)
      pickKeys.push(k)
    }
  } else {
    const optional = view.pickGroup.minimum !== undefined || choices.alternatives.some(a => a.mode === 'decline')
    const count = optional ? Math.max(1, (view.pickGroup.minimum ?? 0) - draft.fixed) : draft.limit
    const titles = new Set()
    for (const a of [first, ...choices.items.map(i => i.a)]) {
      if (pickKeys.includes(a.key) || view.pickGroup.distinct && titles.has(a.id)) continue
      await toggle(a.key)
      pickKeys.push(a.key)
      titles.add(a.id)
      if (pickKeys.length === count) break
    }
    assert.equal(pickKeys.length, count)
  }
  return confirm(page.locator('.pickFooter [data-commit-picks]'), { pickKeys })
}
