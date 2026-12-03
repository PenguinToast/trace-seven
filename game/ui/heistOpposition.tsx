import { useCardArt } from './cards/artwork.ts'
import { useState, type ReactNode } from 'react'
import { cards } from '../catalog.ts'
import type { Collection, Heist } from '../heist/model.ts'
import { bossFor, corps, corpPlans, divisions, factionFor, factionKeys, lineups, opponent, type CorpKey, type Division } from '../heist/plans.ts'
import { fullArt } from './cards/cardArt.ts'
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

export function RecordBook({ c, recent, children }: { c: Collection; recent?: Division; children: ReactNode }) {
  const [files, open] = useState(false)
  const seen = c.opposition ?? {}
  return <>
    <div className="kitTabs recordTabs">
      <button aria-pressed={!files} onClick={() => open(false)}>Overview</button>
      <button aria-pressed={files} onClick={() => open(true)}>Corp files · {Object.keys(seen).length}/{Object.keys(divisions).length}</button>
    </div>
    {files ? <CorpFiles seen={seen} recent={recent} /> : children}
  </>
}

function CorpFiles({ seen, recent }: { seen: NonNullable<Collection['opposition']>; recent?: Division }) {
  const cardArt = useCardArt()
  const known = (id: Division) => seen[id] !== undefined
  const [selected, pick] = useState<Division>(() => recent && known(recent) ? recent :
    factionKeys.flatMap(f => lineups[f]).find(known) ?? 'jinteki')
  const faction = factionFor(divisions[selected].identity)!
  return <section className="corpFiles" aria-label="Corp files">
    <div className="corpTeams">
      {factionKeys.map(f => {
        const found = lineups[f].filter(known)
        return <button key={f} aria-pressed={faction === f} data-faction={f}
          onClick={() => pick(found[0] ?? f)}>
          {f === 'hb' ? 'HB' : corps[f].name}<span>{found.length}/{lineups[f].length}</span>
        </button>
      })}
    </div>
    <div className="divisionChoices" data-faction={faction}>
      {lineups[faction].map(id => {
        const best = seen[id]
        if (best === undefined) return <div key={id} className="sealedFile">
          <Glyph name="lock" />Unknown
        </div>
        return <button key={id} aria-pressed={id === selected} onClick={() => pick(id)}>
          <span className="divisionArt" style={{ backgroundImage: 'url(' + fullArt(cardArt(cards[divisions[id].identity].art)) + ')' }} />
          <span>{name(id)}</span><small>{best ? 'Cleared ' + levels[best - 1] : 'Met'}</small>
        </button>
      })}
    </div>
    {known(selected) ? <div aria-live="polite">
      <CorpBrief id={selected} faction={faction} />
      <div className="possiblePlans">
        <small>Possible plans</small>
        {divisions[selected].plans.map(plan => <Readout key={plan} className="heistTipLink"
          label={corpPlans[plan].title} help={corpPlans[plan].summary}>{corpPlans[plan].title}</Readout>)}
      </div>
    </div> : <p>Finish a heist against {corps[faction].name} to open a file, win or lose.</p>}
    <p className="fileRule">
      {lineups[faction].every(known) ? 'At Security IV, a commander takes over the finale.' :
        'Each faction sends a different opponent until you’ve met all three.'} Beat two factions with one Runner to earn mastery.
    </p>
  </section>
}
