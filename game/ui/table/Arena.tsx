import { useMemo, type CSSProperties } from 'react'
import { Icon, Mark } from '../shared.tsx'
import { capitalize, centrals, serverOrder, here, priceLabel } from './presentation.ts'
import type { Tour } from './BoardTour.tsx'
import { BoardCard } from './BoardCard.tsx'
import type { BoardControls } from './useTableControls.ts'
import { installIntent } from './InstallPreference.tsx'
import { DiscardHand } from './DiscardHand.tsx'
import { RunTracer } from './RunTracer.tsx'
import { useServerMotion } from './serverMotion.ts'
import './installActions.css'

function Servers({ controls, tour }: Pick<Props, 'controls' | 'tour'>) {
  useServerMotion(controls)
  const {
    v, menu, siteRow, target, drag, guide, guidedPile, zone,
    control, pressed, chooseInstall, inspect, setTarget, setDrag,
  } = controls
  const side = v.side
  const sites = useMemo(() => serverOrder(v.servers, side), [v.servers, side])
  const newRemote = menu.targets.get('new')
  const newPrice = newRemote && priceLabel(newRemote)
  const layout = {
    '--count': sites.length,
    '--layers': Math.max(...sites.map((s) => s.ice.length)),
  } as CSSProperties
  return (
    <div className="serverrow" ref={siteRow}>
      <span hidden data-corp-back><Mark /></span>
      <div className="sites" style={layout}>
        {sites.map((s) => {
          const missionTarget = v.mission?.targets.includes(s.id)
          const dest = menu.targets.get(s.id)
          const price = dest && priceLabel(dest)
          const install = installIntent(v, dest)
          const installHint = install?.hint
          const archives = s.id === 'archives'
          const available = archives && !dest && menu.piles.corp.size > 0
          const central = centrals[s.id]
          const publicZone = s.id === 'hq' ? v.corp.hand : archives ? v.corp.discard : undefined
          const count = s.id === 'rd' ? v.corp.deck : (publicZone ?? s.root).length
          const contents = (central?.zone ?? 'Root') + ' · ' + count + (count === 1 ? ' card' : ' cards')
          // Ice is stored from the root out. At the Corp seat the Runner
          // enters from above, so the outermost ice is first on screen.
          const ice = side === 'corp' ? s.ice.slice().reverse() : s.ice
          const progress = v.run?.server === s.id && v.run.phase !== 'run-end' ? v.run.traversal : undefined
          function iceState(i: number) {
            if (!progress) return
            const depth = side === 'corp' ? ice.length - i : i + 1
            if (depth === progress.iceAhead) return 'current'
            if (depth > progress.iceAhead) return 'behind'
          }
          const showDeck = s.id === 'rd' && side === 'corp' && !v.corp.deckOrder
          const inspectSite = () => {
            if (showDeck) return controls.open('rd')
            inspect({
              title: s.label,
              faces: [...s.root, ...s.ice, ...(publicZone || [])],
              discard: archives ? 'corp' : undefined,
            })
          }
          const armed = dest && dest.kind !== 'run'
          const verb =
            dest?.kind === 'run'
              ? 'Run'
              : dest?.replaces?.length
              ? 'Replace'
              : dest?.kind === 'play' || dest?.installCost != null
              ? 'Install'
              : 'Select'
          return (
            <section
              key={s.id}
              data-site={s.id}
              data-exploring={tour?.server === s.id || undefined}
              data-central={central ? s.id : undefined}
              data-server-install={dest?.serverInstall?.zone}
              data-objective={missionTarget || undefined}
              className={
                'site ' +
                (v.run?.server === s.id ? 'invasion ' : '') +
                (dest ? 'reachable ' : '') +
                (available ? 'pileReady ' : '') +
                (armed ? 'target ' : '') +
                (target === s.id || guide?.server === s.id ? 'aimed' : '')
              }
              onPointerEnter={() => {
                if (dest) setTarget(s.id)
              }}
              onPointerLeave={() => setTarget('')}
              onFocus={() => {
                if (dest) setTarget(s.id)
              }}
              onBlur={() => setTarget('')}
              onDragOver={(e) => {
                if (drag && drag === dest?.card) {
                  e.preventDefault()
                  setTarget(s.id)
                }
              }}
              onDrop={(e) => {
                if (drag && drag === dest?.card) {
                  e.preventDefault()
                  setDrag('')
                  pressed(dest.key)
                }
              }}
              onClick={(e) => {
                e.stopPropagation()
                if (tour) return tour.explore(s.id)
                if (e.detail > 1) return
                if (dest && !e.shiftKey) pressed(dest.key)
                else inspectSite()
              }}
            >
              <button
                className="bare sitename"
                {...control(dest)}
                data-discard={archives && !dest ? 'corp' : undefined}
                aria-haspopup={!tour && (!dest || install?.dialog) ? 'dialog' : undefined}
                {...here(guide?.server === s.id || (!zone && available && guidedPile === 'corp'))}
                aria-label={
                  dest
                    ? (dest.kind === 'choice' ? 'Select ' : '') + dest.label
                    : available
                    ? 'Open Archives, ' + menu.piles.corp.size + ' available'
                    : (tour ? 'Explore ' : 'Inspect ') + s.label
                }
                aria-description={[installHint, contents, s.ice.length + ' ice', missionTarget && 'Mission objective'].filter(Boolean).join(' · ')}
              >
                <span>
                  {s.marked && <b title="Runner mark">◎ </b>}
                  {s.label}
                </span>
                <small title={showDeck && !dest ? 'Inspect cards left in R&D' : contents}>{count}</small>
              </button>
              {available && <span className="discardCue">{v.phase === 'choice' ? 'Choose' : 'Plays'} ↗</span>}
              <div className="roots" inert={!!tour}>
                {s.root.length ? (
                  s.root.map((f) => <BoardCard key={f.uid} face={f} controls={controls} destination={dest} destinationHint={installHint} />)
                ) : (
                  <div aria-hidden="true" className="node">
                    <span>
                      <Icon name={central ? s.id : 'lobby'} />
                    </span>
                    <small>{central?.zone ?? 'Empty'}</small>
                  </div>
                )}
              </div>
              <div className="icebank" inert={!!tour}>
                {ice.length ? (
                  ice.map((f, i) => (
                    <div key={f.uid} data-run-ice={iceState(i)}>
                      <BoardCard face={f} controls={controls} destination={dest} destinationHint={installHint} />
                    </div>
                  ))
                ) : (
                  <small>◇ No ice</small>
                )}
              </div>
              {progress && <RunTracer progress={progress} count={ice.length} fromTop={side === 'corp'} />}
              {install && dest ? (
                <div className="installActions" title={installHint}>
                  <span className="siteVerb" aria-hidden="true">
                    {install.label}
                  </span>
                  {install.secondary && (
                    <button
                      className="manageInstall"
                      aria-label={install.secondary + ' · ' + s.label}
                      aria-description={install.manage}
                      title={install.manage}
                      aria-haspopup="dialog"
                      onClick={(e) => {
                        e.stopPropagation()
                        if (e.detail <= 1) chooseInstall(dest)
                      }}
                      onDragEnter={(e) => {
                        if (drag && drag === dest.card) e.currentTarget.classList.add('dragOver')
                      }}
                      onDragLeave={(e) => e.currentTarget.classList.remove('dragOver')}
                      onDrop={(e) => {
                        if (drag && drag === dest.card) {
                          e.preventDefault()
                          e.stopPropagation()
                          e.currentTarget.classList.remove('dragOver')
                          setDrag('')
                          chooseInstall(dest)
                        }
                      }}
                    >
                      {install.secondary}
                    </button>
                  )}
                </div>
              ) : dest && (
                <span aria-hidden="true" className="siteVerb">
                  {verb === 'Run' && '↑ '}
                  {verb}
                  {price && ' · ' + price}
                  {dest.kind === 'run' && dest.clickCost && ' · ' + dest.clickCost + ' clicks'}
                </span>
              )}
              <span className="siteFrame" aria-hidden="true" />
              {central && <span className="siteRim" aria-hidden="true" />}
            </section>
          )
        })}
        {newRemote && (
          <button
            className={'site target addSite ' + (target === 'new' ? 'aimed' : '')}
            data-site="new"
            {...control(newRemote)}
            aria-label={newRemote.label}
            {...here(guide?.server === 'new')}
            onPointerEnter={() => setTarget('new')}
            onPointerLeave={() => setTarget('')}
            onClick={() => pressed(newRemote.key)}
            onDragOver={(e) => {
              if (drag && drag === newRemote.card) {
                e.preventDefault()
                setTarget('new')
              }
            }}
            onDrop={(e) => {
              if (drag && drag === newRemote.card) {
                e.preventDefault()
                setDrag('')
                pressed(newRemote.key)
              }
            }}
          >
            <strong>＋</strong> New remote
            {newPrice && <small>{newPrice}</small>}
          </button>
        )}
      </div>
    </div>
  )
}

type Props = { controls: BoardControls; covered: boolean; stage: string; tour?: Tour }

export function Arena({ controls, covered, stage, tour }: Props) {
  const { v, drag, actions, setDrag, pressed } = controls
  const side = v.side
  const our = v[side]
  const turn = v.phase === 'mulligan' ? 'Opening hands' : capitalize(v.active) + ' turn'
  const showStage = !['action', 'choice', 'mulligan'].includes(v.phase)
  const corp = <Servers controls={controls} tour={tour?.stop === 'servers' ? tour : undefined} />
  const rig = (
    <div
      inert={!!tour}
      className={drag && side === 'runner' ? 'rig drops' : 'rig'}
      onDragOver={(e) => {
        if (drag && side === 'runner') e.preventDefault()
      }}
      onDrop={(e) => {
        e.preventDefault()
        const options = v.actions.filter((a) => a.card === drag && a.kind === 'play' && !a.server)
        setDrag('')
        if (options.length === 1 && actions.includes(options[0]) && side === 'runner') pressed(options[0].key)
      }}
    >
      {v.rig.length ? (
        <div>{v.rig.map((f) => <BoardCard key={f.uid} face={f} controls={controls} />)}</div>
      ) : (
        <small>—　Runner rig　—</small>
      )}
    </div>
  )
  return (
    <main className="arena" inert={covered || (!!tour && tour.stop !== 'servers')}>
      {side === 'runner' ? corp : rig}
      <div className={'divider ' + v.active}>
        <small className={v.run ? 'runphase' : ''}>
          {v.run
            ? (v.run.traversal === null ? '' : '⚡ Run　/　') + stage
            : turn + (showStage ? '　/　' + stage : '')}
        </small>
      </div>
      {side === 'runner' ? rig : corp}
      {controls.discard ? <DiscardHand key={controls.decisionId} controls={controls} /> : <div className="hand" inert={!!tour}>
        <div>{our.hand.map((c, i) => <BoardCard key={c.uid} face={c} handIndex={i} controls={controls} />)}</div>
      </div>}
    </main>
  )
}
