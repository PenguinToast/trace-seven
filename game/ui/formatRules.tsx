import { useState } from 'react'
import { banLists, cardLegality, cards, fixedList, formats, type Card } from '../catalog.ts'
import { sides } from '../protocol.ts'
import { Glyph } from './icons.tsx'
import { Details, Modal } from './shared.tsx'

export function LegalityBadge({ card, format }: { card: Card; format: string }) {
  if (fixedList(format)) return null
  const status = cardLegality(card, format)
  if (status === 'legal') return null
  return (
    <small className={'legality ' + status}>
      {status === 'banned' ? 'Banned in ' : 'Outside '}
      {formats[format]}
    </small>
  )
}

export function FormatRules({ format }: { format: string }) {
  const list = banLists[format]
  const [open, setOpen] = useState(false)
  const [detail, pick] = useState('')
  if (!list) return null
  return (
    <>
      <button className="bare deck-inspect" aria-haspopup="dialog" onClick={() => setOpen(true)}>
        {list.name} <Glyph name="launch" />
      </button>
      {open && (
        <Modal label={list.name} close={() => setOpen(false)} wide>
          <div className="ban-list">
            <small>Effective {list.effective}</small>
            <h2>{list.name}</h2>
            {list.restrictions.map((rule) => (
              <p key={rule}>{rule}</p>
            ))}
            <p>
              These cards and identities are banned in {formats[format]}.{' '}
              <a href={list.source} target="_blank" rel="noreferrer">
                Read the NSG update <Glyph name="launch" />
              </a>
            </p>
            <div className="ban-sides">
              {sides.map((side) => {
                const banned = list.banned.map((k) => cards[k]).filter((card) => card.side === side)
                return (
                  <div key={side} className={side}>
                    <small>
                      {side} · {banned.length}
                    </small>
                    {banned.map((card) => (
                      <button key={card.id} data-preview={card.art} onClick={() => pick(card.id)}>
                        {card.title}
                      </button>
                    ))}
                  </div>
                )
              })}
            </div>
          </div>
          {detail && (
            <Modal close={() => pick('')} wide>
              <Details card={cards[detail]}>
                <LegalityBadge card={cards[detail]} format={format} />
              </Details>
            </Modal>
          )}
        </Modal>
      )}
    </>
  )
}
