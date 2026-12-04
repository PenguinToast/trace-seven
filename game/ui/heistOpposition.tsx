import { useCardArt } from './cards/artwork.ts'
import { useState } from 'react'
import { cards } from '../catalog.ts'
import type { Collection, Heist } from '../heist/model.ts'
import { bossFor, corps, corpPlans, divisions, factionFor, factionKeys, lineups, opponent, type CorpKey, type Division } from '../heist/plans.ts'
import { identityName } from './cards/names.ts'
import { CardLink } from './heistCards.tsx'
import { levels } from './heistSymbols.ts'
import { Glyph } from './icons.tsx'
import { Readout } from './table/Readout.tsx'
import './heistOpposition.css'

const name = (id: Division) => identityName(cards[divisions[id].identity].title)

export function RivalName({ h, faction }: { h: Heist; faction: CorpKey }) {
  const boss = h.job === 'hq' && bossFor(h)
  const rival = boss || opponent(h)
  const title = cards[rival.identity].title
  const short = faction === 'hb' ? 'HB' : corps[faction].name
  return <Readout className="heistTipLink rivalName" label={title} help={rival.summary}>
    <span>{identityName(title)}</span>
    <span>{short}</span>
  </Readout>
}

export function CorpBrief({ id, faction }: { id: Division; faction: CorpKey }) {
  const { identity, summary } = divisions[id]
  return <div className="corpBrief">
    <CardLink id={identity} note={corps[faction].name} />
    <span>{summary}</span>
  </div>
}

export function CorpFiles({ seen = {}, recent }: { seen: Collection['opposition']; recent?: Division }) {
  const cardArt = useCardArt()
  const known = (id: Division) => seen[id] !== undefined
  const initial = recent && known(recent) ? recent : factionKeys.flatMap(f => lineups[f]).find(known) ?? 'jinteki'
  const [faction, show] = useState(() => factionFor(divisions[initial].identity)!)
  const [files, pick] = useState<Partial<Record<CorpKey, Division>>>({ [faction]: initial })
  const selected = files[faction] ?? lineups[faction].find(known) ?? faction
  return <section className="corpFiles" aria-label="Corp files">
    <div className="corpTeams" role="group" aria-label="Corp factions">
      {factionKeys.map(f => {
        const found = lineups[f].filter(known)
        return <button key={f} aria-pressed={faction === f} data-faction={f}
          onClick={() => show(f)}>
          {f === 'hb' ? 'HB' : corps[f].name}<span>{found.length}/{lineups[f].length}</span>
        </button>
      })}
    </div>
    <div className="divisionChoices" role="group" aria-label={corps[faction].name} data-faction={faction}>
      {lineups[faction].map(id => {
        const best = seen[id]
        if (best === undefined) return <div key={id} className="sealedFile">
          <Glyph name="lock" />Unknown
        </div>
        return <button key={id} aria-pressed={id === selected} onClick={() => pick({ ...files, [faction]: id })}>
          <span className="divisionArt" style={{ backgroundImage: 'url(' + cardArt(cards[divisions[id].identity].art) + ')' }} />
          <span>{name(id)}</span><small>{best ? 'Cleared ' + levels[best - 1] : 'Met'}</small>
        </button>
      })}
    </div>
    {known(selected) ? <div className="divisionDetail" key={selected} aria-live="polite">
      <CorpBrief id={selected} faction={faction} />
      <div className="possiblePlans">
        <small>Possible plans</small>
        {divisions[selected].plans.map(plan => <Readout key={plan} className="heistTipLink"
          label={corpPlans[plan].title} help={corpPlans[plan].summary}>{corpPlans[plan].title}</Readout>)}
      </div>
    </div> : <p className="divisionDetail">Finish a heist against {corps[faction].name} to open a file, win or lose.</p>}
    <p className="fileRule">
      {lineups[faction].every(known) ? 'At Security IV, a commander takes over the finale.' :
        'Each faction sends a different opponent until you’ve met all three.'}
    </p>
  </section>
}
