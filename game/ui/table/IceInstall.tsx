import { useState } from 'react'
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'
import { CardTokens } from '../cards/CardTokens.tsx'
import { cardStats } from '../cards/cardStats.ts'
import { Details, Modal, title } from '../shared.tsx'
import { faceArt } from './presentation.ts'
import './iceInstall.css'

type Props = {
  action: Action
  view: View
  confirm: (trash: string[]) => void
  close: () => void
  disabled: boolean
}

export function IceInstall({ action, view, confirm, close, disabled }: Props) {
  const [trash, choose] = useState<string[]>([])
  const [detail, inspect] = useState<Face>()
  const { server, minimum, cost } = action.iceInstall!
  const site = view.servers.find((s) => s.id === server)!
  const incoming = action.card ? view.corp.hand.find((f) => f.uid === action.card) : view.focus
  const n = trash.length
  const toggle = (id: string) =>
    choose((chosen) => chosen.includes(id) ? chosen.filter((c) => c !== id) : [...chosen, id])

  return (
    <Modal close={close} label={'Install ice protecting ' + site.label}>
      <div className="iceInstall corp">
        <h2>
          Protect {site.label} with{' '}
          {incoming ? (
            <button className="bare" aria-label={'Inspect ' + title(incoming)}
              data-preview={faceArt(incoming)} onClick={() => inspect(incoming)}>
              {title(incoming)} ⓘ
            </button>
          ) : 'new ice'}
        </h2>
        <p>
          {minimum
            ? 'To afford this install, trash at least ' + minimum + (minimum === 1 ? ' piece of ice.' : ' pieces of ice.')
            : 'Choose any ice to trash before installing.'}
        </p>
        <ol aria-label="Existing ice from outermost to innermost">
          {site.ice.slice().reverse().map((f, i) => {
            const selected = trash.includes(f.uid)
            const art = faceArt(f)
            const stats = cardStats(f, { strength: f.rezzed, hosted: true })
            const layer = site.ice.length - i
            const position = !i ? 'Outermost' : layer === 1 ? 'Innermost' : 'Layer ' + layer
            const state = f.rezzed ? 'Rezzed' : 'Unrezzed'
            return (
              <li className="iceLayer" key={f.uid} data-preview={art ?? (stats.length ? '' : undefined)}>
                <button
                  aria-pressed={selected}
                  aria-label={'Trash ' + title(f) + ' · ' + position}
                  aria-description={[state, ...stats.map((s) => s.description)].join(' · ')}
                  disabled={disabled}
                  onClick={(e) => e.shiftKey || e.ctrlKey ? inspect(f) : toggle(f.uid)}
                  onContextMenu={(e) => {
                    e.preventDefault()
                    inspect(f)
                  }}
                >
                  {art && <img src={art} alt="" />}
                  <span className="iceName">
                    <span>{position} · {state}</span>
                    {title(f)}
                    <CardTokens stats={stats} />
                    {selected && !!f.hosted?.length && <span className="iceHosted">Hosted cards will also be trashed.</span>}
                  </span>
                  <span className="iceState">{selected ? 'Trash' : 'Keep'}</span>
                </button>
                <button className="iceInfo" aria-label={'Inspect ' + title(f) + ' · ' + position}
                  onClick={() => inspect(f)}>ⓘ</button>
              </li>
            )
          })}
        </ol>
        <div className="iceBill" aria-live="polite" aria-atomic="true">
          {cost === undefined ? (
            <span>Cost depends on how the install and rez discount is split.</span>
          ) : (
            <>Install cost <strong>{Math.max(0, cost - n)}₡</strong></>
          )}
        </div>
        <div className="row">
          <button onClick={close}>Cancel</button>
          <button className="primary" disabled={disabled || n < minimum} onClick={() => confirm(trash)}>
            {n ? 'Trash ' + n + ' & install' : 'Install'}
          </button>
        </div>
      </div>
      {detail && (
        <Modal close={() => inspect(undefined)} label={title(detail)} wide>
          <Details card={cards[detail.id || '']} face={detail} />
        </Modal>
      )}
    </Modal>
  )
}
