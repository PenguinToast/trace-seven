import { catalogKey } from '../i18n/messages.ts'
import { cardLabel, titleMessage } from '../cards/names.ts'
import { type NativeDisabled, visibleLimit } from '../disabled.ts'
import { joinMessages, msg, serverName } from '../../engine/messages.ts'
import { useLanguage } from '../i18n/language.tsx'
import { useState } from 'react'
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { Glyph } from '../icons.tsx'
import { inspectMenu } from '../cards/inspectMenu.ts'
import { Details, Modal, richText } from '../shared.tsx'
import { cardLocations, zoneLabel } from './choiceLabels.ts'
import { useFaceArt } from './presentation.ts'
import './serverInstall.css'

type Props = {
  action: Action
  view: View
  confirm: (trash: string[]) => void
  close: () => void
  disabled: NativeDisabled
}

export function ServerInstall({ action, view, confirm, close, disabled }: Props) {
  const language = useLanguage()
  const { title, t, translate } = language
  const faceArt = useFaceArt()
  const [optional, choose] = useState<string[]>([])
  const [detail, inspect] = useState<Face>()
  const { server, zone, required = [], minimum, cost, emptyCost, inwardFrom } = action.serverInstall!
  const site = view.servers.find((s) => s.id === server)!
  const ice = zone === 'ice'
  // On a destination choice focus is the new card. On a fixed-server pick
  // focus may be the source of the effect, and a deck pick has no board face.
  const uid = action.card ?? view.focus!.uid
  const spot = cardLocations(view).get(uid)
  const incoming = spot?.face ?? (view.focus?.uid === uid ? view.focus : { uid, id: action.id })
  const type = cards[incoming.id ?? '']?.type ?? 'card'
  const art = faceArt(incoming)
  const installed = ice ? site.ice.slice().reverse() : site.root
  const anchor = inwardFrom && site.ice.find((f) => f.uid === inwardFrom)
  const trash = [...required, ...optional]
  const n = trash.length
  const fee = !ice || cost === undefined ? cost :
    n === installed.length && emptyCost !== undefined ? emptyCost : Math.max(emptyCost ?? 0, cost - n)
  const toggle = (id: string) =>
    choose((chosen) => chosen.includes(id) ? chosen.filter((c) => c !== id) : [...chosen, id])
  const heading = translate(msg(ice ? 'Protect {0}' : 'Install in {0}', serverName(site.label)))
  let hint = msg(ice ? 'Choose any installed ice to trash.' : 'Choose any cards in the root to trash.')
  if (minimum) {
    hint = msg(minimum === 1
      ? 'To afford this install, trash at least {0} piece of ice.'
      : 'To afford this install, trash at least {0} pieces of ice.', minimum)
  } else if (required.length) {
    hint = msg(type === 'upgrade' ? 'Only one region per server.' : 'Only one asset or agenda per server.')
    if (required.length < installed.length) hint = joinMessages([hint, msg('You may trash other cards too.')], ' ')
  }

  return (
    <Modal close={close} label={heading}>
      <div className="installPicker corp" data-zone={zone}>
        <h2>{heading}</h2>
        <button
          className="newInstall"
          data-preview={art}
          onClick={() => inspect(incoming)}
          aria-label={t('Inspect') + ' · ' + t(catalogKey(type)) + ' · ' + title(incoming)}
        >
          {art && <img src={art} alt="" />}
          <span>
            <small>{t('New')} {t(catalogKey(type))}{spot && ' · ' + t('from') + ' ' + zoneLabel(spot, language)}</small>
            <strong>{cardLabel(title(incoming))}</strong>
          </span>
          <b><Glyph name="info" /></b>
        </button>
        {anchor && (
          <p aria-live="polite">
            {translate(msg(trash.includes(anchor.uid)
              ? 'The new ice takes the place of {0}.'
              : 'The new ice goes just inside {0}.', titleMessage(anchor)))}
          </p>
        )}
        <p>{translate(hint)}</p>
        <ol aria-label={ice ? t('Existing ice from outermost to innermost') : t('Existing cards in the root')}>
          {installed.map((f, i) => {
            const mandatory = required.includes(f.uid)
            const selected = mandatory || optional.includes(f.uid)
            const art = faceArt(f)
            const stats = cardStats(f, { strength: f.rezzed, hosted: true, language })
            const layer = installed.length - i
            const kind = cards[f.id ?? '']?.type
            const position = !ice ? translate(msg('root {0}', i + 1))
              : !i ? t('Outermost') : layer === 1 ? t('Innermost') : translate(msg('Layer {0}', layer))
            const state = kind === 'agenda' ? (f.facedown ? 'Facedown' : 'Faceup') : f.rezzed ? 'Rezzed' : 'Unrezzed'
            const hosted = selected && f.hosted?.length ? 'Hosted cards will also be trashed.' : ''
            const name = title(f) + ' · ' + position
            return (
              <li className="installRow" key={f.uid} data-preview={art ?? (stats.length ? '' : undefined)}>
                <button
                  aria-pressed={selected}
                  aria-label={(mandatory ? t('Required trash') + ' · ' : t('Trash') + ' ') + name}
                  aria-description={[t(state), ...stats.map(s => s.description), hosted && t(hosted)].filter(Boolean).join(' · ')}
                  disabled={disabled || visibleLimit(mandatory, 'status')}
                  data-required={mandatory || undefined}
                  onClick={(e) => e.shiftKey || e.ctrlKey ? inspect(f) : toggle(f.uid)}
                  onContextMenu={e => inspectMenu(e, () => inspect(f))}
                >
                  {art && <img src={art} alt="" />}
                  <span className="installName">
                    <span>{ice ? position : t(catalogKey(kind ?? 'card'))} · {t(state)}</span>
                    {cardLabel(title(f))}
                    <CardTokens stats={stats} />
                    {hosted && <span className="installHosted">{t(hosted)}</span>}
                  </span>
                  <span className="installState">{selected ? t('Trash') : t('Keep')}{mandatory && <b>{t('Required')}</b>}</span>
                </button>
                <button className="installInfo" aria-label={t('Inspect') + ' ' + name}
                  onContextMenu={e => inspectMenu(e, () => inspect(f))}
                  onClick={() => inspect(f)}><Glyph name="info" /></button>
              </li>
            )
          })}
        </ol>
        <div className="installBill" aria-live="polite" aria-atomic="true">
          {fee === undefined ? (
            <span>{t('Cost depends on how the install and rez discount is split.')}</span>
          ) : (
            <>{t('Install cost')} <strong>{richText(fee + '₡')}</strong></>
          )}
        </div>
        <div className="row">
          <button onClick={close}>{t('Cancel')}</button>
          <button className="primary" disabled={disabled || visibleLimit(n < minimum, 'count')} onClick={() => confirm(trash)}>
            {n ? translate(msg('Trash {0} & Install', n)) : t('Install')}
          </button>
        </div>
      </div>
      {detail && (
        <Modal close={() => inspect(undefined)} label={cardLabel(title(detail))} wide>
          <Details card={cards[detail.id || '']} face={detail} />
        </Modal>
      )}
    </Modal>
  )
}
