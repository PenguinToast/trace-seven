import { useLanguage } from '../i18n/language.tsx'
import { useId, useLayoutEffect, useRef } from 'react'
import type { Action, View } from '../../types.ts'
import { Glyph } from '../icons.tsx'
import { richText } from '../shared.tsx'
import { cardLocations, fundingName } from './choiceLabels.ts'
import { useFaceArt } from './presentation.ts'
import type { TableShortcuts } from './useTableShortcuts.ts'
import './prepareResponse.css'

type Props = {
  keyboard: TableShortcuts
  view: View
  offer: NonNullable<View['prepare']>
  disabled: boolean
  choose: (key: string) => void
}

export function PrepareResponse({ view, offer, disabled, choose, keyboard }: Props) {
  const { t, caption, text } = useLanguage()
  const { preparing: open, setPreparing: expand } = keyboard
  const button = useRef<HTMLButtonElement>(null)
  const restoreFocus = useRef(false)
  const id = useId()
  const art = useFaceArt()
  const { actions, when } = offer
  const selected = actions.find(a => a.key === view.prepared)
  const askOnly = actions.length === 1 && actions[0].kind === 'ask'
  const event = when === 'rez' ? 'If they rez this ice' : when === 'act' ? 'If they act'
    : when === 'resolve' ? 'After this play'
    : when === 'continue' ? 'If the Runner continues' : view.side === 'runner' ? 'If the Corp passes' : 'If the Runner passes'
  const direct = when === 'rez' ? 'Ask on rez' : when === 'act' ? 'Ask if they act' : 'Ask on pass'
  const places = cardLocations(view)
  const source = (a: Action) => a.card && (a.kind === 'rez' ? places.get(a.card)?.zone : fundingName(view, a.card, places))
  function label(a: Action) {
    const name = source(a)
    const action = caption(a.label, a.id, a.message)
    if (!name) return action
    return a.kind === 'rez' ? action + ' · ' + t(name) : t(name) + ' · ' + action
  }
  // Keep the menu steady while the private update is in flight. A new
  // public decision unmounts it instead of focusing an unrelated control.
  useLayoutEffect(() => {
    if (!open && !disabled && restoreFocus.current) {
      button.current?.focus({ preventScroll: true })
      restoreFocus.current = false
    }
  }, [disabled, open, view.prepared])
  function commit(key: string) {
    restoreFocus.current = !!document.activeElement?.matches(':focus-visible')
    if (key === view.prepared) expand(false)
    else choose(key)
  }
  const privateHint = 'Prepare a private response. Nothing is spent until you get priority. You can change or cancel it.'
  return <>
    {(!askOnly || !selected) && <button className="prepareToggle" ref={button} data-action="prepare"
      {...keyboard.button('prepare')} disabled={disabled}
      data-prepare={askOnly ? 'ask' : undefined}
      aria-expanded={askOnly ? undefined : open} aria-controls={open ? id : undefined}
      title={t(askOnly ? event + ', pause once at your next opportunity in this window.' : privateHint)}
      onClick={() => askOnly ? commit(actions[0].key) : expand(!open)}>
      <Glyph name={open ? 'close' : selected ? 'check' : askOnly ? 'pause' : 'branch'} />
      {open ? t('Close') : askOnly ? t(direct) : selected ? t('Change') : t('Prepare')}
    </button>}
    {selected && !open && <div className="preparedChoice" role="status" aria-live="polite">
      <Glyph name="lock" />
      <div><small>{t(event)}</small><strong>{richText(selected.kind === 'ask' ? t('Pause for me') : label(selected))}</strong></div>
      <button ref={askOnly ? button : undefined} data-action="cancel-prepare" {...keyboard.button('cancelPrepare')}
        disabled={disabled} aria-label={t('Cancel prepared response')}
        title={t('Cancel prepared response')} onClick={() => commit('prepare/cancel')}><Glyph name="close" /></button>
    </div>}
    {open && <div id={id} className="prepareChoices" role="group" aria-label={t(event)}>
      <div className="prepareHeading"><strong>{t(event)}</strong><small><Glyph name="lock" /> {t('Private')}</small></div>
      <div className="prepareDefaults">
        {actions.filter(a => !a.card).map(a => <button key={a.key} data-prepare={a.kind}
          aria-pressed={a.key === selected?.key} disabled={disabled} onClick={() => commit(a.key)}>
          <Glyph name={a.kind === 'ask' ? 'pause' : 'fastForward'} />{caption(a.label, a.id, a.message)}
        </button>)}
      </div>
      {actions.filter(a => a.card).map(a => {
        const face = places.get(a.card!)?.face
        const image = face && art(face)
        return <button key={a.key} data-prepare={a.kind} aria-label={text(label(a))}
          aria-pressed={a.key === selected?.key} disabled={disabled} onClick={() => commit(a.key)}>
          {image && <img src={image} alt="" />}
          <span><small>{t(source(a) || '')}</small>{richText(caption(a.label, a.id, a.message))}</span>
          <Glyph name={a.key === selected?.key ? 'check' : 'chevron'} />
        </button>
      })}
      {selected ? <button className="bare clearPreparation" data-action="cancel-prepare" {...keyboard.button('cancelPrepare')}
        disabled={disabled} onClick={() => commit('prepare/cancel')}>{t('Cancel prepared response')}</button>
        : <span className="prepareHelp">{t('Plays once if nothing changes.')}</span>}
    </div>}
  </>
}
