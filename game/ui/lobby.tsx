import { useEffect, useState } from 'react'
import { rpc, type Connection } from './client.ts'
import { tab, sameJson, useStored } from './storage.ts'
import { sides, rival, type RoomInfo } from '../protocol.ts'
import type { Side } from '../types.ts'
import { formats, validate, fixedList } from '../catalog.ts'
import { Glyph, Icon } from './icons.tsx'
import { Modal } from './shared.tsx'
import { Selector, type Library } from './deckPicker.tsx'
import { sparring } from '../lists.ts'
import { FormatRules } from './formatRules.tsx'

export function Lobby({
  conn,
  all,
  watch,
  go,
}: {
  conn: Connection
  all: Library
  watch: (m: string) => void
  go: (s: 'deck') => void
}) {
  const [nickname, setName] = useStored('nickname', 'Guest')
  const name = conn.user || nickname
  const [target, open] = useState(() =>
    new URLSearchParams(location.hash.slice(1)).get('invite') ||
    new URLSearchParams(location.search).get('invite') || tab.get('room') || '')
  const [privateRoom, setRoom] = useState<RoomInfo>()
  const [code, setCode] = useState(''),
    [creating, setCreate] = useState(false)
  const [side, switchSide] = useState<Side>('runner'),
    [pub, setPub] = useState(false),
    [format, setFormat] = useState('starter')
  const [copied, setCopied] = useState(false)
  const { rooms } = conn.lobby
  const r = rooms.find((x) => x.id === target) || (privateRoom?.id === target ? privateRoom : undefined)
  useEffect(() => {
    if (!r && target && conn.online) void rpc<RoomInfo>('inspect', { room: target }).then(setRoom)
  }, [conn.online, target, !!r])
  useEffect(() => {
    if (r?.side) {
      if (location.search || location.hash) history.replaceState(null, '', '/')
      tab.set('room', r.match ? '' : target)
      if (r.match) watch(r.match)
    }
  }, [r?.match, r?.side, target])
  const call = (op: string, o = {}) => rpc(op, { room: target, name, ...o })
  const choose = (room: string) => {
    tab.set('room', room)
    setRoom(undefined)
    open(room)
    setCopied(false)
    history.replaceState(null, '', '/')
  }
  const lists: Library = {}
  if (r?.side)
    for (const [k, d] of Object.entries(all)) {
      if (d.side !== r.side || fixedList(d.format) !== fixedList(r.format)) continue
      const proposal = { ...d, format: r.format }
      if (!validate(proposal).length) lists[k] = proposal
    }
  const selected = Object.keys(lists).find(
    (k) =>
      lists[k].name === r?.deck?.name &&
      lists[k].identity === r.deck.identity &&
      sameJson(lists[k].cards, r.deck.cards),
  )
  const issues = r?.deck ? validate({ ...r.deck, format: r.format }) : []
  if (!selected && r?.deck && !issues.length) lists.current = r.deck
  return (
    <section className="narrow sheet">
      <small>Two players{conn.user && ' · ' + conn.user}</small>
      <h1>{r ? r.title : 'Multiplayer'}</h1>
      {!r?.side && !conn.user && (
        <label>
          Display name
          <input maxLength={24} value={name} onChange={(e) => setName(e.target.value)} />
        </label>
      )}
      {r ? (
        <>
          <div className="row wrap">
            <b>
              {formats[r.format]} · {r.private ? 'Invite only' : 'Open'}
            </b>
            <button
              onClick={async () => {
                if (navigator.clipboard)
                  // The fragment stays out of HTTP requests and proxy logs.
                  await navigator.clipboard.writeText(location.origin + '/#invite=' + r.id)
                setCopied(true)
              }}
            >
              {copied ? 'Invite code' : 'Copy invite'}
            </button>
            <code>{r.id}</code>
          </div>
          <div className="duel">
            {sides.map((s) => (
              <article key={s} className={s}>
                <small>
                  <Icon name={s} /> {s}
                </small>
                <h2>{r.seats[s]?.name || 'Open seat'}</h2>
                {r.seats[s] ? (
                  <p>
                    {r.seats[s]?.account ? 'Account' : 'Guest'} ·{' '}
                    {r.seats[s]?.online ? 'Online' : 'Disconnected'} ·{' '}
                    {r.seats[s]?.ready ? 'Ready' : 'Preparing'}
                  </p>
                ) : (
                  <button onClick={() => call(r.side ? 'switch' : 'join', { side: s })}>Take seat</button>
                )}
              </article>
            ))}
          </div>
          <p>
            Seats stay reserved during play.{' '}
            {conn.user
              ? 'Sign in on this server to reconnect.'
              : 'Return to this server in the same browser profile to reconnect.'}
          </p>
          {r.side && (
            <>
              <FormatRules format={r.format} />
              {issues.length > 0 && (
                <p className="issues">Choose a new deck. {issues.join(' ')}</p>
              )}
              <Selector
                lists={lists}
                deck={selected || (lists.current ? 'current' : '')}
                caption={'Your deck · legal in ' + formats[r.format]}
                select={(k) => call('deck', { deck: lists[k] })}
              />
              <div className="row wrap lobbyActions">
                <button
                  className="primary"
                  disabled={!r.deck || (issues.length > 0 && !r.seats[r.side]?.ready)}
                  onClick={() => call('ready', { ready: !r.seats[r.side!]?.ready })}
                >
                  {r.seats[r.side]?.ready ? 'Cancel ready' : 'Ready'}
                </button>
                <button onClick={() => go('deck')}>Deck workshop</button>
                <button
                  onClick={() => {
                    // The room can disappear from the lobby before the reply arrives.
                    void call('leave')
                    choose('')
                  }}
                >
                  Leave seat
                </button>
              </div>
            </>
          )}
          <button className="bare" onClick={() => choose('')}>
            <Glyph name="back" /> All rooms
          </button>
        </>
      ) : (
        <>
          <div className="row wrap lobbyJoin">
            <button className="primary" onClick={() => setCreate(true)}>
              Create room
            </button>
            <input
              aria-label="Invite code or link"
              placeholder="Invite code or link"
              autoCapitalize="off"
              spellCheck={false}
              value={code}
              onChange={(e) => setCode(e.target.value)}
            />
            <button disabled={!code.trim()} onClick={() => choose(code.split('invite=').at(-1)!.trim())}>
              Join
            </button>
          </div>
          <h2>Rooms</h2>
          {!rooms.length && <p>No public rooms yet.</p>}
          <div className="list">
            {rooms.map((x) => (
              <button key={x.id} onClick={() => choose(x.id)}>
                {x.title}
                <small>
                  {formats[x.format]} · {x.side ? 'Your table' : Object.keys(x.seats).length + ' / 2'}
                </small>
              </button>
            ))}
          </div>
        </>
      )}
      {creating && (
        <Modal close={() => setCreate(false)}>
          <h2>Create room</h2>
          <label>
            Format
            <select value={format} onChange={(e) => setFormat(e.target.value)}>
              {Object.entries(formats).map(([k, v]) => (
                <option key={k} value={k}>
                  {v}
                </option>
              ))}
            </select>
          </label>
          {Object.values(sparring).every((d) => !validate({ ...d, format }).length) && (
            <p>All seven faction sparring decks are legal here.</p>
          )}
          {fixedList(format) && <p>For faction sparring, choose Standard.</p>}
          <FormatRules format={format} />
          <button aria-label={side + ', switch to ' + rival(side)} onClick={() => switchSide(rival(side))}>
            <Icon name={side} />
            {side} <Glyph name="swap" />
          </button>
          <label>
            <input type="checkbox" checked={pub} onChange={(e) => setPub(e.target.checked)} />
            List publicly on this server
          </label>
          <button
            className="primary"
            onClick={async () => {
              choose(await rpc<string>('room', { name, format, side, private: !pub }))
              setCreate(false)
            }}
          >
            Create table
          </button>
        </Modal>
      )}
    </section>
  )
}
