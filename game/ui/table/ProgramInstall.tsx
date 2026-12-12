import { gameTips } from '../../gameTips.ts'
import { alwaysReviewPrograms } from '../../engine/timing.ts'
import type { View } from '../../types.ts'
import type { PickDraft } from '../cards/pickDraft.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Modal, richText } from '../shared.tsx'
import type { BoardControls } from './useTableControls.ts'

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
