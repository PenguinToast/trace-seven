import { msg } from '../../engine/messages.ts'
import { ChoiceTile } from '../cards/ChoiceTile.tsx'
import { useLanguage } from '../i18n/language.tsx'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { isTrashPick, rigCopies } from './choiceLabels.ts'
import { pickIntent } from './installIntent.ts'
import { useFaceArt } from './presentation.ts'
import type { BoardControls, TableControls } from './useTableControls.ts'
import './choiceOffer.css'

// An offer and its highlighted card dispatch the same action, including
// any required review. Opening a list or inspecting a card spends nothing.
export function ChoiceOffer({ board, picks, show }: {
  board: BoardControls
  picks: NonNullable<TableControls['picker']['picks']>
  show: () => void
}) {
  const { t, translate } = useLanguage()
  const art = useFaceArt()
  const { items, hand } = picks
  const { v } = board
  if (picks.offer === 'picker') return (
    <button className="offerList" aria-haspopup="dialog" onClick={show}>
      <span className="offerFan" aria-hidden="true">
        {items.slice(0, 3).map(({ a, face }) => <img key={a.key} src={art(face)} alt="" />)}
      </span>
      <span>{items.length === 1 ? t('Choose a card') : t('Choose from {0}', { 0: items.length })}</span>
      <Glyph name="launch" />
    </button>
  )

  const { a, face, copies } = items[0]
  const { install, move, dialog } = pickIntent(v, a, board.editInstall)
  const hint = install && translate(install.hintMessage)
  const copy = rigCopies(hand ? v[v.side].hand : v.rig).get(face.uid)
  return <ChoiceTile compact face={face} art={art(face)} copy={copy} copies={copies.length} destructive={isTrashPick(v, a)}
    action={a} inspect={() => board.open('offerCard')}
    button={{ ...board.control(a), ...board.preview.link(undefined, face.uid),
      'data-review-pick': board.canReviewPrograms(a) || undefined,
      'aria-haspopup': dialog ? 'dialog' : undefined,
      'aria-description': hint, 'data-action-note': hint,
      onClick: e => { if (e.detail < 2) board.pressed(a.key) },
    }}>
    <b className="choiceVerb">{richText(translate(move ?? msg('Choose')))}{dialog && <>&nbsp;<Glyph name="launch" /></>}</b>
    {!install && !!a.replaces?.length && <small>{t('Replaces a card')}</small>}
  </ChoiceTile>
}
