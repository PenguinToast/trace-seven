import { useLayoutEffect, useState } from 'react'
import { adminKinds, adminSorts, type AdminRequest } from '../admin.ts'
import { matchQueryLimit, recentActivityWindow } from '../protocol.ts'
import { ChoiceGroup } from './ChoiceGroup.tsx'
import { Glyph } from './icons.tsx'
import { Select } from './Select.tsx'

const prompts = {
  reports: 'Receipt, text, player or match',
  replays: 'Match ID, title or player',
  live: 'Match ID, title or player',
  users: 'Player name',
}

const statuses = [['', 'Any status'], ['live', 'In progress'], ['finished', 'Finished']] as const
const activity = [['', 'Any time'], ['recent', 'Last ' + recentActivityWindow / 60_000 + ' min']] as const

function Field<T extends string>({ label, options, value, change }: {
  label: string; options: readonly (readonly [T, string])[]; value?: T; change: (value: T) => void
}) {
  return <label className="adminField">
    <span>{label}</span>
    <Select aria-label={label} value={value ?? options[0][0]}
      onChange={e => change(options[e.currentTarget.selectedIndex][0])}>
      {options.map(([id, text]) => <option key={id} value={id}>{text}</option>)}
    </Select>
  </label>
}

export function AdminFilters({ filter, select }: { filter: AdminRequest; select: (next: AdminRequest) => void }) {
  const { section, closed, kind, sort, recent, outcome } = filter
  const [query, edit] = useState(filter.query)
  useLayoutEffect(() => edit(filter.query), [filter])
  // Apply the text in the box with any change. Start a fresh walk from page one.
  const apply = (patch: Partial<AdminRequest>) => select({
    ...filter, query: query.trim(), ...patch, page: 0, asOf: undefined,
  })
  return <div className="adminFilters">
    <form role="search" onSubmit={e => { e.preventDefault(); apply({}) }}>
      <label htmlFor="adminSearch">Search</label>
      <div className="ws-search">
        <input id="adminSearch" type="search" aria-label="Search dashboard" placeholder={prompts[section]} value={query}
          maxLength={matchQueryLimit} onChange={e => edit(e.target.value)} />
        {(query || filter.query) && <button type="button" aria-label="Clear search" onClick={() => apply({ query: '' })}><Glyph name="close" /></button>}
        <button type="submit" aria-label="Search" title="Search"><Glyph name="search" /></button>
      </div>
    </form>
    {section === 'reports' && <div className="adminField">
      <span>Status</span>
      <ChoiceGroup value={!!closed} role="group" aria-label="Report status">
        <button aria-pressed={!closed} onClick={() => apply({ closed: undefined })}>Open</button>
        <button aria-pressed={!!closed} onClick={() => apply({ closed: true })}>Closed</button>
      </ChoiceGroup>
    </div>}
    <Field label={section === 'reports' ? 'Report type' : section === 'users' ? 'Role' : 'Game type'}
      options={adminKinds[section]} value={kind} change={kind => apply({ kind: kind || undefined })} />
    {section === 'replays' && <Field label="Status" options={statuses} value={outcome}
      change={outcome => apply({ outcome: outcome || undefined })} />}
    {section === 'live' && <Field label="Activity" options={activity} value={recent ? 'recent' : ''}
      change={value => apply({ recent: value ? true : undefined })} />}
    <Field label="Sort by" options={adminSorts[section]} value={sort}
      change={sort => apply({ sort: sort === adminSorts[section][0][0] ? undefined : sort })} />
  </div>
}
