import type { MouseEvent, ReactNode } from 'react'
import { msg } from '../../engine/messages.ts'
import type { Action, Face } from '../../types.ts'
import { DisabledButton } from '../DisabledButton.tsx'
import type { NativeDisabled } from '../disabled.ts'
import { useLanguage } from '../i18n/language.tsx'
import { catalogKey } from '../i18n/messages.ts'
import type { DisplayText } from '../i18n/slots.ts'
import type { Language } from '../i18n/translator.ts'
import { Glyph } from '../icons.tsx'
import { displayKeywords } from './keywordText.tsx'
import { definitionText, glossaryEntry, type Term } from './lessonTerms.ts'
import { Readout } from './Readout.tsx'
import type { BoardControls } from './useTableControls.ts'

type Sub = NonNullable<Face['subs']>[number]
type Instruction = Pick<Sub, 'label' | 'labelMessage'>
type Status = 'Unbroken' | 'Broken' | 'Fired' | 'Resolving' | 'Pending' | 'Skipped'

const subroutine = glossaryEntry('Subroutine')!

// Keep the original position even when two instructions are identical,
// one is selected, or its result is shown in the log.
function subroutineLine(language: Language, sub: Instruction, index: number | undefined, status: Status,
  recap?: { prefix?: ReactNode; folded?: boolean; stop?: boolean }) {
  const { t, translate, text } = language
  const terms = new Set<Term>()
  const instruction = translate(sub.labelMessage ?? msg('@legacy', sub.label))
  const line = !recap?.folded && displayKeywords(instruction, terms, language, sub.label, !recap,
    recap?.stop ? glossaryEntry('End the run') : undefined)
  const position = index === undefined ? t('Subroutine') : translate(msg('Subroutine {0}', index + 1))
  const label = position + ' · ' + t(catalogKey(status))
  const help = <>{t(catalogKey(subroutine.help))}{[...terms].filter(term => term !== subroutine).map(term =>
    <span className="subDefinition" key={term.label}><b>{t(catalogKey(term.label))}</b> {definitionText(term, language)}</span>
  )}</>
  const number = index === undefined ? <Glyph name="branch" /> : index + 1
  // The recap has a result column instead of an action. Its badge can
  // open the glossary directly without nesting buttons inside a choice.
  const body = <>
    {recap
      ? <Readout className="subNumber" localizedLabel label={label} help={help}>{number}</Readout>
      : <span className="subNumber" aria-hidden="true">{number}</span>}
    {!recap?.folded && <span className="subText">{recap?.prefix}{line}</span>}
  </>
  return { body, help, label, position, spoken: text(instruction) }
}

export function SubroutineResult({ sub, index, status, ...recap }: {
  sub: Instruction; index?: number; status: Status; prefix?: ReactNode; folded?: boolean; stop?: boolean
}) {
  return subroutineLine(useLanguage(), sub, index, status, recap).body
}

type Row = { sub: Sub; index: number }
type Choice = {
  verb: string
  action?: Action
  controls: BoardControls
  selected?: boolean
  disabled: NativeDisabled
  unavailable?: DisplayText
  numbered?: boolean
  note?: ReactNode
  description?: string
  preview?: 'break' | 'broken' | 'fired'
  resolved?: 'Broken' | 'Fired'
  onSelect: (event: MouseEvent) => void
}

export function SubStatus(props: Row) {
  return <SubroutineRow {...props} />
}

export function SubroutineChoice({ index, sub, ...choice }: Row & Choice) {
  return <SubroutineRow index={index} sub={sub} choice={choice} />
}

function SubroutineRow({ index, sub, choice }: Row & { choice?: Choice }) {
  const language = useLanguage()
  const status = sub.broken ? 'Broken' : sub.fired ? 'Fired' : 'Unbroken'
  const line = subroutineLine(language, sub, index, status)
  const label = choice ? choice.verb + ' ' + line.position + ' · ' + line.spoken : line.label
  const body = <>
    <span aria-hidden="true" className="subSheen" />
    {line.body}
    {choice?.note}
  </>
  return (
    <div className="subChoice" data-preview-state={choice?.preview}>
      {!choice || choice.resolved ? <div className={'subRow ' + (status === 'Unbroken' ? 'sub' : 'was' + status)}
        role="group" aria-label={line.label} data-sub={index}>
        {body}
      </div> : choice.unavailable ? <DisabledButton className="subRow" data-sub={index} label={label}
        reason={choice.unavailable}>
        {body}
      </DisabledButton> : <button
        className="subRow"
        data-sub={index}
        data-number-key={choice.numbered || undefined}
        {...choice.controls.control(choice.action)}
        aria-label={label}
        aria-description={choice.description}
        aria-pressed={choice.selected}
        disabled={choice.disabled}
        onClick={choice.onSelect}
      >{body}</button>}
      <Readout className="subExplain bare" aria-label={language.translate(msg('Explain subroutine {0}', index + 1))}
        localizedLabel label={line.label} help={line.help}>
        <Glyph name="info" />
      </Readout>
    </div>
  )
}
