import { gameTips } from '../../gameTips.ts'
import { alwaysReviewPrograms } from '../../engine/timing.ts'
import { cards } from '../../catalog.ts'
import type { Action, View } from '../../types.ts'
import { pickIntent } from './installIntent.ts'
import type { PickDraft } from '../cards/pickDraft.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Modal, richText } from '../shared.tsx'
import type { BoardControls } from './useTableControls.ts'

// Both the chooser and a single inline offer inspect the quoted action.
// A card shown as the source, a reveal, or a trash target has no install here.
export function ProgramPickActions({ board, action, close }: {
  board: BoardControls
  action: Action
  close: () => void
}) {
  const { t, translate } = useLanguage()
  if (!board.memoryControls || !action.programInstall &&
    !(action.pickPurpose === 'install' && cards[action.id ?? '']?.type === 'program')) return null
  const { v } = board
  const { move, dialog } = pickIntent(v, action)
  return <div className="programPickActions">
    {v.pickHint && <div className="pickHint">{richText(v.pickHintMessage ? translate(v.pickHintMessage) : v.pickHint)}</div>}
    <button className="primary" disabled={board.disabled} aria-haspopup={dialog ? 'dialog' : undefined}
      onClick={() => { close(); board.pressed(action.key) }}>
      {richText(move ? translate(move) : t('Install'))}
    </button>
    {board.canReviewPrograms(action) && <button data-review-program={action.card ?? action.key} aria-haspopup="dialog"
      disabled={board.disabled} onClick={() => { close(); board.reviewPrograms(action) }}>
      {t('Install & trash programs…')}
    </button>}
  </div>
}

export function MemoryDialog({ board }: { board: BoardControls }) {
  const { t } = useLanguage()
  const { runner, reviewPrograms } = board.v
  const always = alwaysReviewPrograms(board.v)
  const title = t('{0} of {1} memory units used', { 0: runner.memory ?? 0, 1: runner.maxMemory ?? 0 })
  return <Modal label={title} close={() => board.open('')}>
    <h2>{title}</h2>
    <p>{t(gameTips['program-install'].message)}</p>
    {always && <p>{t('Timing already reviews every install where you can trash programs.')}</p>}
    {(!always || reviewPrograms) && <button className="primary" data-arm-review disabled={board.disabled}
      onClick={() => board.pressed('review-programs')}>
      {t(reviewPrograms ? 'Cancel review' : 'Review next program install')}
    </button>}
    {board.v.stops && <button data-program-timing onClick={() => board.open('timing')}>{t('Timing')}</button>}
  </Modal>
}

export function ProgramBill({ view, draft }: { view: View; draft: PickDraft }) {
  const { t } = useLanguage()
  const { memory, cost, credits, removed } = draft.programs!
  const limit = view.programInstall!.maxMemory
  const hosted = removed.size > draft.keys.length || draft.selected.some(item => item.face.hosted?.length)
  return <div className="programBill" role="status" aria-atomic="true">
    <span>{t('At install · {0}/{1} MU', { 0: memory, 1: limit })}</span>
    <span>{t('Install cost')} · {richText(cost + '₡')}</span>
    {memory > limit && <b>{t('Free {0} more MU', { 0: memory - limit })}</b>}
    {cost > credits && <b>{richText(t('Need {0}₡ more', { 0: cost - credits }))}</b>}
    {hosted && <b>{t('Hosted cards will also be trashed.')}</b>}
  </div>
}
