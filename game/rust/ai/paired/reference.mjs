// Hard skirmish on the Rust seat projection. Return only a physical menu
// index. Each request batch runs in its own process with fresh seat memory.
import { createInterface } from 'node:readline'
import { choose } from '../../../ai.ts'

let own, opponent, side, memory, events
for await (const line of createInterface({ input: process.stdin })) {
  const msg = JSON.parse(line)
  if (msg.reset) {
    [own, opponent] = msg.reset
    side = msg.side
    memory = {}
    events = []
    console.log(0)
    continue
  }
  const view = msg.view
  if (view.side !== side || !view.actions.length || view.runner.deckOrder || view.corp.deckOrder)
    throw Error('Invalid reference view')
  events.push(...view.events)
  if (events.length !== view.eventCount) throw Error('Incomplete reference history')
  view.events = events.slice(-msg.window)
  view.actions.forEach((action, i) => { action.key = 'm' + i })
  view.decklist = own
  const key = choose(view, 2, memory, opponent, true, msg.roll ?? undefined)
  const index = view.actions.findIndex(action => action.key === key)
  if (index < 0) throw Error('Invalid reference selection')
  console.log(index)
}
