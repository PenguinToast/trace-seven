import { useId, useLayoutEffect, useRef, useState } from 'react'
import { visibleLimit } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { display } from '../i18n/slots.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../richText.tsx'
import { PanelCommand } from './PanelCommand.tsx'
import type { BoardControls } from './useTableControls.ts'
import type { splitOffers } from './splitOffers.ts'
import './effectSplit.css'

export function EffectSplit({ menu, board }: {
  menu: NonNullable<ReturnType<typeof splitOffers>>
  board: BoardControls
}) {
  const { t, text, translate } = useLanguage()
  const id = useId()
  const [first, setFirst] = useState(menu.initial)
  const root = useRef<HTMLDivElement>(null)
  const moved = useRef<number | undefined>(undefined)
  const choice = menu.choice(first)
  // Moving a button between groups remounts it. Keep keyboard focus on
  // the same effect, including when the destination is below the fold.
  useLayoutEffect(() => {
    if (moved.current === undefined) return
    const button = root.current?.querySelector<HTMLButtonElement>('[data-effect="' + moved.current + '"]')
    button?.focus({ preventScroll: true })
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    moved.current = undefined
  }, [first])
  return <div className="effectSplit" ref={root}>
    <div className="splitHelp" id={id} role="status" data-empty={!choice || undefined}>
      {choice ? t('Select an effect to move it.') : t('Each group needs an effect.')}
    </div>
    {['A', 'B'].map(group => {
      const other = group === 'A' ? 'B' : 'A'
      return <div className="splitGroup" data-group={group} key={group} role="group" aria-labelledby={id + group}>
        <strong id={id + group}>{t('Group {group}', { group: display(group) })}</strong>
        {menu.effects.map((effect, i) => {
          const bit = 1 << i
          if ((first & bit ? 'A' : 'B') !== group) return null
          const label = translate(effect)
          return <button type="button" data-effect={i} key={i}
            aria-label={t('Move {effect} to group {group}', { effect: display(text(label)), group: display(other) })}
            onClick={() => { moved.current = i; setFirst(n => n ^ bit) }}>
            <span>{richText(label)}</span><Glyph name="chevron" />
          </button>
        })}
      </div>
    })}
    <div className="splitConfirm">
      <PanelCommand type="button" tone="primary" {...board.control(choice?.action)}
        disabled={visibleLimit(!choice, 'selection')} aria-describedby={!choice ? id : undefined}
        onClick={e => {
          if (choice && e.detail < 2)
            board.pressed(choice.action.key, false, choice.reversed ? { reverseGroups: true } : {})
        }}>{t('Confirm split')}</PanelCommand>
    </div>
  </div>
}
