import { useState } from 'react'
import { msg } from '../../engine/messages.ts'
import type { Action, Face } from '../../types.ts'
import { ChoiceSource } from '../cards/ChoiceSource.tsx'
import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { AbilityButton, readSource } from './AbilityButton.tsx'
import { AbilityGrid } from './AbilityGrid.tsx'
import { PanelCommand } from './PanelCommand.tsx'
import { cardLocations } from './choiceLabels.ts'
import { slots } from './shortcuts.ts'
import { SubroutineChoice, SubStatus } from './Subroutines.tsx'
import type { breakPrevention, firingChoices } from './subroutineChoices.ts'
import type { BoardControls } from './useTableControls.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import './specificBreakChoices.css'

export function FiringChoices({ board, rows, keyboard }: {
  board: BoardControls; rows: NonNullable<ReturnType<typeof firingChoices>>; keyboard: TableShortcuts
}) {
  const { t } = useLanguage()
  const numbered = keyboard.binding('subs') && keyboard.group !== 'actions'
  return <fieldset className="breakPicker firingPicker" aria-label={t('Ice subroutines')}>
    {rows.map(({ sub, index, action }) => action
      ? <SubroutineChoice key={index} index={index} sub={sub} controls={board} action={action}
          numbered={!!numbered && keyboard.keys[slots[index]] === String(index + 1)}
          disabled={board.disabled} verb={t('Choose')} onSelect={e => { if (e.detail < 2) board.pressed(action.key) }} />
      : <SubStatus key={index} index={index} sub={sub} />)}
  </fieldset>
}

type Prevention = NonNullable<ReturnType<typeof breakPrevention>>

export function PendingBreak({ board, menu }: { board: BoardControls; menu: Prevention }) {
  const { translate } = useLanguage()
  const { ice, offers } = menu
  const locations = cardLocations(board.v)
  const breaker = locations.get(offers[0].breakingCard ?? '')
  const separate = breaker?.face.id && breaker.face.uid !== ice.uid
  const suffix = ' · ' + translate(msg('Break {0}', offers.length))
  return <div className="pendingBreak">
    <ChoiceSource face={ice} copy={locations.get(ice.uid)?.copy} onBoard
      suffix={separate ? undefined : suffix} inspect={() => readSource(board, ice)} />
    {separate && <ChoiceSource face={breaker.face} copy={breaker.copy} onBoard
      suffix={suffix} inspect={() => readSource(board, breaker.face)} />}
  </div>
}

export function BreakPreventionChoices({ board, menu, source, copy }: {
  board: BoardControls; menu: Prevention; source: Face; copy?: number
}) {
  const { t } = useLanguage()
  const shared = menu.offers.length > 1
  return <>
    {shared && <ChoiceSource face={source} copy={copy} onBoard suffix={' · ' + t('Prevent a break')}
      inspect={() => readSource(board, source)} />}
    <AbilityGrid fixed>
      {menu.offers.map(a => <AbilityButton key={a.key} controls={board} face={source} copy={copy} shared={shared}
        terms={a.terms!} data-kind={a.kind} {...board.control(a)} disabled={board.disabled}
        onClick={e => { if (e.detail < 2) board.pressed(a.key) }} />)}
    </AbilityGrid>
    <PanelCommand layout="leaveDamage" data-kind={menu.skip.kind} {...board.control(menu.skip)}
      disabled={board.disabled} onClick={e => { if (e.detail < 2) board.pressed(menu.skip.key) }}>
      {t('Allow the break')}
    </PanelCommand>
  </>
}

export function BreakExceptions({ board, ice, source, keyboard, actions }: {
  board: BoardControls; ice: Face; source: Face; keyboard: TableShortcuts; actions: Action[]
}) {
  const { t } = useLanguage()
  const [key, select] = useState(board.breaks.sources.find(a => a.card === source.uid)?.key ??
    (actions.length === 1 ? actions[0].key : undefined))
  const answer = actions.find(a => a.key === key)
  const numbered = keyboard.binding('subs') && keyboard.group !== 'actions'
  const cost = actions[0].terms!.cost
  return <fieldset className="breakPicker exceptionPicker" disabled={board.disabled} aria-label={t('Ice subroutines')}>
    <ChoiceSource face={ice} copy={cardLocations(board.v).get(ice.uid)?.copy} onBoard inspect={() => readSource(board, ice)} />
    <div className="breakHeading">{t('Choose one subroutine to leave unchanged')}</div>
    {ice.subs!.map((sub, i) => {
      const option = actions.find(a => a.exceptSub === i)
      if (!option) return <div key={i} className="fixedSub">
        <SubStatus sub={sub} index={i} />
        {answer && !sub.broken && !sub.fired && <span className="subState">{t('Break')}</span>}
      </div>
      const preview = sub.broken ? 'broken' : sub.fired ? 'fired' : answer && option !== answer ? 'break' : undefined
      const state = preview === 'broken' ? t('Broken') : preview === 'fired' ? t('Fired') :
        preview === 'break' ? t('Break') : option === answer ? t('Leave unchanged') : undefined
      return <SubroutineChoice key={i} controls={board} index={i} sub={sub} verb={t('Leave unchanged')}
        preview={preview} description={state} note={state && <span className="subState">{state}</span>}
        disabled={board.disabled} selected={option === answer}
        numbered={!!numbered && keyboard.keys[slots[i]] === String(i + 1)}
        onSelect={() => select(option.key)} />
    })}
    <AbilityGrid className="breakOffers" aria-live="polite">
      <AbilityButton controls={board} face={source} shared className="breakConfirm" data-trash
        terms={{ effect: answer && ice.subs![answer.exceptSub!].broken ? msg('Break all') :
          answer?.terms?.effect ?? msg('Break all but 1 subroutine'), cost }}
        disabled={board.disabled || visibleLimit(!answer, 'selection')}
        {...keyboard.button(answer && 'break')} {...board.control(answer)}
        onClick={e => { if (e.detail < 2 && answer) board.pressed(answer.key) }} />
    </AbilityGrid>
  </fieldset>
}
