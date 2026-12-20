import { cardLabel } from '../cards/names.ts'
import { catalogKey } from '../i18n/messages.ts'
import { cardMention } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { cards } from '../../catalog.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { capitalize } from './presentation.ts'
import { PanelCommand } from './PanelCommand.tsx'
import type { BoardControls } from './useTableControls.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import './turnShortcuts.css'

type Props = { board: BoardControls; keyboard: TableShortcuts }

export function turnPassHelp(v: BoardControls['v'], t: ReturnType<typeof useLanguage>['t']) {
  const owner = { 0: t(catalogKey(capitalize(v.active))) }
  return v.side === 'runner'
    ? t('Pass now and at future {0} turn starts for the same abilities and costs, even with new programs in your heap or rig. Cancel anytime.', owner)
    : t('Pass now and at future {0} turn starts while the opportunity stays the same. Cancel at the table anytime.', owner)
}

export function useTurnShortcut(board: BoardControls, keyboard: TableShortcuts, enabled: boolean) {
  const { t } = useLanguage()
  const { chosen, disabled, v, actions, planning, togglePlan, pressed } = board
  if (!enabled || chosen || planning) return null
  if (togglePlan) return (
    <PanelCommand shortcut="plan" label={t('Plan next action')} aria-haspopup={false} preferAbove
      {...keyboard.button('prepare')} disabled={disabled} open={togglePlan}
      help="Choose a click action privately and pass priority. If your opponent passes too, you take that action. If they act, you choose again.">
      <Glyph name="lock" /> {t('Plan next action')}
    </PanelCommand>
  )
  const pass = actions.find(a => a.kind === 'continue' && a.keepTurnPass)
  if (!pass || v.window !== 'start-window') return null
  return (
    <PanelCommand shortcut="keep" label={t('Keep my pass')} aria-haspopup={false} preferAbove
      {...keyboard.button('approachPass')} disabled={disabled} open={() => pressed(pass.key, false, { keepTurnPass: true })}
      help={<>{turnPassHelp(v, t)}</>}>
      {t('Keep my pass')}
    </PanelCommand>
  )
}

export function PlanningHeader({ board, keyboard }: Props) {
  const { t } = useLanguage()
  return <div className="planningHeader">
    <Glyph name="lock" />
    <div role="status"><strong>{t('Pass & play')}</strong>{t('Choose an action to pass now. It plays only if they pass.')}</div>
    <button className="bare" aria-label={t('Cancel planning')} {...keyboard.button('prepare')} disabled={board.disabled}
      onClick={board.togglePlan}>{t('Cancel')}</button>
  </div>
}

export function PendingAction({ board, keyboard }: Props) {
  const { t, label: actionLabel, card, title } = useLanguage()
  const a = board.nextAction!
  const design = a.id && cards[a.id]
  const identity = board.v[board.v.side].identity
  const label = design && !cardMention(a.labelMessage, design)
    ? (a.card === identity.uid ? cardLabel(title(identity)) : cardLabel(card(design).title)) + ' · ' + actionLabel(a) : actionLabel(a)
  return <div className="preparedChoice" role="status">
    <Glyph name="lock" />
    <div><small>{t('If they pass')}</small><strong>{richText(label)}</strong></div>
    <button data-action="next/cancel" {...keyboard.button('cancelPrepare')} disabled={board.disabled}
      aria-label={t('Cancel next action')} title={t('Cancel next action')} onClick={() => board.pressed('next/cancel')}>
      <Glyph name="close" />
    </button>
  </div>
}

export function KeptPasses({ board }: Pick<Props, 'board'>) {
  const { t } = useLanguage()
  return <div className="keptPasses" role="group" aria-label={t('Remembered turn-start passes')}>
    <Glyph name="lock" /> {t('Pass at start')}
    {board.turnPasses!.map(side => {
      const name = t(catalogKey(capitalize(side)))
      const label = t('Stop passing at the start of {0} turns', { 0: name })
      return <button key={side} disabled={board.disabled} aria-label={label} title={label}
        data-action={'forget-turn/' + side} onClick={() => board.pressed('forget-turn/' + side)}>
        {name} <Glyph name="close" />
      </button>
    })}
  </div>
}
