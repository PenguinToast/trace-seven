import { register } from 'node:module'
import { createElement as h } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import type { View } from '../../types.ts'
import type { TableProps } from '../../ui/table/useTableControls.ts'

register('./tsx.mjs', import.meta.url)
// The browser build adds bold/italic spans to printed rules.
Object.assign(globalThis, { CARD_EMPHASIS: {} })
const { MotionPreferences } = await import('../../ui/motionPreferences.tsx')
const { TablePreferencesProvider } = await import('../../ui/table/TablePreferences.tsx')
const { useTableControls, useTableRequests } = await import('../../ui/table/useTableControls.ts')
const { useTableShortcuts } = await import('../../ui/table/useTableShortcuts.ts')
const { useChangeFeedback } = await import('../../ui/table/ChangeFeedback.tsx')
const { DecisionPanel } = await import('../../ui/table/DecisionPanel.tsx')

function Panel({ match, select }: { match: TableProps; select?: number | string }) {
  const controls = useTableControls(match, useTableRequests())
  const keyboard = useTableShortcuts(match, controls)
  const changes = useChangeFeedback(match, controls)
  // Enter the same local state as selecting a hand card or numbered row.
  if (typeof select === 'string' && !controls.board.chosen) {
    const { v } = controls.board
    controls.board.select(v[v.side].hand.find(f => f.uid === select)!)
  }
  if (typeof select === 'number' && !controls.board.breaks.picked.includes(select)) controls.board.breaks.toggle(select)
  return h(DecisionPanel, { match, controls, keyboard, changes })
}

export function renderDecision(view: View, name: string, select?: number | string) {
  const side = view.side
  const brief = { id: name, title: name, side, revision: 0, branch: 0, at: 0, shared: false, share: false, rematch: false }
  const match = { snap: { view, brief, undo: false }, command: async () => {}, result: null }
  const panel = h(Panel, { match, select })
  return renderToStaticMarkup(h(MotionPreferences, { children: h(TablePreferencesProvider, { children: panel }) }))
}
