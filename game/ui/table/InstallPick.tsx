import { decisionHint } from './prompts.ts'
import { cards } from '../../catalog.ts'
import type { Action } from '../../types.ts'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { optionalServerReview, pickIntent } from './installIntent.ts'
import type { BoardControls } from './useTableControls.ts'

type Props = { board: BoardControls; action: Action }

// Optional review belongs to one incoming card. A server destination
// already has separate Add and Trash targets on the board.
export function InstallReviewButton({ board, action, choose, quick }: Props & {
  choose?: (review: () => void) => void
  quick?: boolean
}) {
  const { t } = useLanguage()
  const program = board.canReviewPrograms(action)
  if (board.editInstall || (!program && !optionalServerReview(action))) return null
  const key = action.card ?? action.key
  const review = () => program ? board.reviewPrograms(action) : board.chooseInstall(action)
  return <button className={quick ? 'quickMove' : undefined} aria-haspopup="dialog" disabled={board.disabled}
    data-review-program={program ? key : undefined} data-review-server={program ? undefined : key}
    onClick={() => choose ? choose(review) : review()}>
    {quick && <Glyph name={program ? 'memory' : 'branch'} />}
    {program ? t('Install & trash programs…') : action.serverInstall?.zone === 'ice'
      ? t('Install & trash ice…') : t('Install & trash root cards…')}
  </button>
}

// A picker tile and a single inline offer inspect the same quoted action.
// Reading the source, a revealed card or a trash target never submits a pick.
export function InstallPickActions({ board, action, close }: Props & { close: () => void }) {
  const { t, translate } = useLanguage()
  const program = board.memoryControls && (action.programInstall ||
    action.pickPurpose === 'install' && cards[action.id ?? '']?.type === 'program')
  if (!program && !action.fixedServer && !action.serverInstall && !action.replaces?.length) return null
  const { v } = board
  const hint = decisionHint(v)
  const { install, move, dialog } = pickIntent(v, action, board.editInstall)
  return <div className="installPickActions">
    {hint && <div className="pickHint">{richText(translate(hint))}</div>}
    {action.fixedServer && install && <div className="pickHint">{richText(translate(install.hintMessage))}</div>}
    {!install && !!action.replaces?.length && <div className="pickHint">{t('Replaces a card')}</div>}
    <button className="primary" disabled={board.disabled} aria-haspopup={dialog ? 'dialog' : undefined}
      onClick={() => { close(); board.pressed(action.key) }}>
      {richText(move ? translate(move) : t('Install'))}
    </button>
    <InstallReviewButton board={board} action={action} choose={review => { close(); review() }} />
  </div>
}
