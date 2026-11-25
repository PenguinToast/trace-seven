import { type ReactNode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { tab, local, guestToken, sameJson as same, stored, uid, User, type Connection } from './client.ts'
import { campaignId, minPasswordLength, maxPasswordLength } from '../protocol.ts'
import { cards, formats, type Deck } from '../catalog.ts'
import { getChapter } from '../story/index.ts'
import { fresh, type Save } from './campaign/campaign.tsx'
import type { Library } from './decks.tsx'
import { Modal, Mark } from './shared.tsx'
import './account.css'

const campaignKey = 'campaign.' + campaignId
type Data = { custom?: Library; campaign?: Save }
type Profile = { user: string; version: number; data: Data }
type Session = (
  | (Profile & { email?: string; hasPassword?: boolean })
  | { user: null; requiresAccount?: boolean; registration?: boolean; emailRegistered?: boolean; emailSignupOrigin?: string }
) & { verifiedEmail?: string }
type Result = Session & { code?: string }
type Changes = { base: Profile; data: Data }
export type SessionControl = {
  session: Session
  accept: (result: Result, retainedDraft?: boolean) => void
  check: () => void
}

async function request<T>(op: string, body?: object): Promise<T> {
  const response = await fetch('/api/' + op, {
    method: body ? 'POST' : 'GET',
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    body: body && JSON.stringify(body),
    cache: 'no-store',
    signal: AbortSignal.timeout(20000),
  })
  const result = await response.json()
  if (!response.ok)
    throw Object.assign(Error(result.error || 'Please try again.'), { status: response.status, result })
  return result
}

function passwordSignupRequested() {
  return new URLSearchParams(location.search).get('signup') === 'password'
}

// Remount the whole table, including its socket and pending commands, whenever
// the cookie changes. Never put the session cookie or recovery code in storage.
export function Accounts({ children }: { children: (control: SessionControl) => ReactNode }) {
  const [session, setSession] = useState<Session>()
  const [serial, next] = useState(0)
  const [secret, setSecret] = useState<{ user: string; code: string; retainedDraft: boolean }>()
  const check = () => {
    setSession(undefined)
    next((i) => i + 1)
  }
  function activate(value: Session) {
    if (value.user && passwordSignupRequested()) {
      const url = new URL(location.href)
      url.searchParams.delete('signup')
      history.replaceState(history.state, '', url)
    }
    setSecret((old) => (old?.user === value.user ? old : undefined))
    if ((tab.get('player') || '') !== (value.user || '')) {
      for (const key of ['page', 'match', 'room']) tab.set(key, null)
    }
    tab.set('player', value.user)
    setSession(value)
    next((i) => i + 1)
  }
  function accept({ code, ...value }: Result, retainedDraft = false) {
    if (code && value.user) setSecret({ code, user: value.user, retainedDraft })
    activate(value)
    local.set('accountChange', uid())
  }
  useEffect(() => {
    const changed = (e: StorageEvent) => {
      if (e.key === 'accountChange' || (e.key === 'seatToken' && e.oldValue)) check()
    }
    const restored = (e: PageTransitionEvent) => {
      if (e.persisted) check()
    }
    window.addEventListener('storage', changed)
    window.addEventListener('pageshow', restored)
    return () => {
      window.removeEventListener('storage', changed)
      window.removeEventListener('pageshow', restored)
    }
  }, [])
  useEffect(() => {
    if (session) return
    let alive = true
    request<Session>('account').then(
      async (value) => {
        if (!alive) return
        if (value.user === null && value.verifiedEmail && value.emailRegistered && !passwordSignupRequested() &&
            local.get('emailSignedOut') !== value.verifiedEmail) {
          try {
            const signed = await request<Session>('email', {})
            if (alive) activate(signed)
            return
          } catch {
            // Keep the explicit sign-in button available for a retry.
          }
        }
        if (alive) activate(value)
      },
      () =>
        setTimeout(() => {
          if (alive) check()
        }, 1500),
    )
    return () => {
      alive = false
    }
  }, [serial])
  return (
    <>
      {session?.user === null && session.requiresAccount ? (
        <AccountButton key={serial} account={{ session, accept, check }} online />
      ) : session ? (
        <User.Provider key={serial} value={session.user}>
          {children({ session, accept, check })}
        </User.Provider>
      ) : (
        <main className="checkingAccount" role="status">
          <Mark />
          Connecting…
        </main>
      )}
      {session && secret && <Recovery {...secret} done={() => setSecret(undefined)} />}
    </>
  )
}

function Recovery({
  user,
  code,
  retainedDraft,
  done,
}: {
  user: string
  code: string
  retainedDraft: boolean
  done: () => void
}) {
  const [status, note] = useState('')
  return (
    <Modal close={() => note('Save the key and confirm below to continue.')}>
      <div className="accountPanel">
        <small>{user}</small>
        <h2>Save your recovery key</h2>
        {retainedDraft && (
          <p role="alert">
            Browser storage couldn’t move your unsaved deck draft. The original remains with your guest saves.
          </p>
        )}
        <p>
          This is the only time it’s shown. Store it privately. Anyone with this key can reset your password
          once.
        </p>
        <code className="secret" translate="no">
          {code}
        </code>
        <button
          type="button"
          onClick={async () => {
            try {
              await navigator.clipboard.writeText(code)
              note('Copied')
            } catch {
              note('Select the key to copy it manually.')
            }
          }}
        >
          Copy key
        </button>
        <span role="status">{status}</span>
        <button className="primary" onClick={done}>
          I saved my key
        </button>
      </div>
    </Modal>
  )
}

function storyPlace(s?: Save, other?: Save) {
  if (!s) return 'No progress'
  const phase = {
    opening: 'Opening',
    brief: 'Briefing',
    closing: 'Aftermath',
    choice: 'Decision',
    response: 'Response',
    end: 'Complete',
  }
  const parts = ['Ch. ' + s.number, phase[s.phase]]
  if (s.line) parts.push('Line ' + (s.line + 1))
  if (other && !same(s.flags, other.flags)) {
    for (let i = 1; i <= s.number; i++) {
      const choice = getChapter(i, s.flags).choice
      if (!choice || other.flags[choice.key] === s.flags[choice.key]) continue
      const picked = choice.options.find((o) => o.value === s.flags[choice.key])
      if (picked) parts.push(picked.label)
    }
  }
  return parts.join(' · ')
}
function deckInfo(d?: Deck, other?: Deck) {
  if (!d) return 'No deck'
  const parts = [d.name, cards[d.identity].title, formats[d.format]]
  if (other) {
    const ids = Object.keys({ ...d.cards, ...other.cards })
      .filter((k) => d.cards[k] !== other.cards[k])
      .sort()
    for (const id of ids.slice(0, 3)) parts.push((d.cards[id] ?? 0) + '× ' + cards[id].title)
    if (ids.length > 3) parts.push('…')
  }
  return parts.join(' · ')
}

// A story run is one indivisible save. Decks are independent. Keep changes
// on either side unless both changed the same item since the last sync.
function reconcile({ base, data }: Changes, remote: Profile, keepLocal = false) {
  const conflicts: { local: string; remote: string }[] = []
  const merge = <T,>(before: T, here: T, there: T, describe: (t: T, other: T) => string): T => {
    if (same(here, before) || same(here, there)) return there
    if (same(there, before)) return here
    conflicts.push({ local: describe(here, there), remote: describe(there, here) })
    return keepLocal ? here : there
  }
  const custom: Library = { ...remote.data.custom }
  for (const [id, deck] of Object.entries(data.custom || {})) {
    const pick = merge(base.data.custom?.[id], deck, custom[id], deckInfo)
    if (pick) custom[id] = pick
  }
  const campaign = merge(base.data.campaign, data.campaign, remote.data.campaign, storyPlace)
  return { conflicts, data: { custom, campaign } }
}

export function useProfile({ session, check }: SessionControl, conn: Connection) {
  const { user } = session
  const key = 'user.' + user + '.pending'
  const [initial] = useState(fresh)
  const [dataState, set] = useState<{ data: Data; base?: Profile; remote?: Profile }>(() => {
    if (!session.user)
      return { data: { custom: stored('custom', {}), campaign: stored(campaignKey, initial) } }
    const local = stored<Changes | null>(key, null, tab)
    if (local?.base.user === session.user) return { ...local, remote: session }
    return { base: session, data: session.data }
  })
  const { data, base, remote } = dataState
  const recheck = useRef(true)
  const [error, report] = useState('')
  const [sending, send] = useState(false)
  const dirty = !!base && base.data !== data
  const conflicts = useMemo(
    () => (base && remote ? reconcile({ base, data }, remote).conflicts : []),
    [dataState],
  )
  function resolve(local: boolean) {
    if (!base || !remote) return
    const merged = reconcile({ base, data }, remote, local).data
    set({ base: remote, data: same(merged, remote.data) ? remote.data : merged })
  }
  function change(patch: Data) {
    report('')
    set((s) => ({ ...s, data: { ...s.data, ...patch } }))
  }
  useLayoutEffect(() => {
    if (!user && !local.set('custom', JSON.stringify(data.custom)))
      conn.report('Browser storage unavailable. Guest decks may be lost when you leave.')
  }, [data.custom])
  useLayoutEffect(() => {
    if (!user && !local.set(campaignKey, JSON.stringify(data.campaign)))
      conn.report('Browser storage unavailable. Guest progress may be lost when you leave.')
  }, [data.campaign])
  useLayoutEffect(() => {
    if (!user) return
    if (dirty) {
      if (!tab.set(key, JSON.stringify({ data, base })))
        conn.report('Browser backup unavailable. Keep this tab open until your changes sync.')
    } else tab.set(key, null)
  }, [base, data])
  useEffect(() => {
    if (!dirty) return
    const warn = (e: BeforeUnloadEvent) => e.preventDefault()
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [dirty])
  useEffect(() => {
    if (!base || sending || error) return
    if (remote) {
      if (!conflicts.length) resolve(false)
      return
    }
    if (!dirty || !conn.online) return
    const timer = setTimeout(async () => {
      send(true)
      try {
        const result = await request<{ version: number }>('profile', { user, version: base.version, data })
        set((s) => ({ ...s, base: { user: base.user, version: result.version, data } }))
      } catch (e: any) {
        if (e.status === 409 && e.result.user === user) set((s) => ({ ...s, remote: e.result }))
        else if ([401, 403].includes(e.status)) check()
        else report(e.message)
      } finally {
        send(false)
      }
    }, 250)
    return () => clearTimeout(timer)
  }, [dataState, sending, error, conn.online])
  useEffect(() => {
    if (conn.online) {
      recheck.current = true
      report('')
    }
  }, [conn.online])
  useEffect(() => {
    if (!base || !conn.online || dirty || sending || (!recheck.current && conn.version <= base.version))
      return
    // Other seats broadcast only a revision. Recheck on reconnect as well,
    // since broadcasts while disconnected may have been missed.
    let alive = true
    request<Session>('account')
      .then((next) => {
        if (!alive) return
        if (!next.user || next.user !== user) return check()
        recheck.current = false
        set((s) =>
          s.base && next.version > s.base.version && s.data === s.base.data
            ? { base: next, data: next.data }
            : s,
        )
      })
      .catch((e) => {
        if (alive) report(e.message)
      })
    return () => {
      alive = false
    }
  }, [conn.online, conn.version, dirty, sending])
  return {
    custom: data.custom || {},
    save: data.campaign || initial,
    put: (custom: Library) => change({ custom }),
    update: (campaign: Save) => change({ campaign }),
    data,
    dirty,
    error,
    conflicts,
    resolve,
    retry: () => (dirty ? report('') : check()),
  }
}

const titles = {
  login: 'Sign in',
  email: 'Continue',
  'link-email': 'Link email',
  register: 'Create account',
  recover: 'Reset password',
  password: 'Change password',
  code: 'Replace recovery key',
  logout: 'Sign out',
  profile: 'Player profile',
}
type Form = keyof typeof titles
function AccountPanel({
  standalone,
  close,
  children,
}: {
  standalone: boolean
  close: () => void
  children: ReactNode
}) {
  if (standalone) return <main className="signInPage">{children}</main>
  return <Modal close={close}>{children}</Modal>
}
export function AccountButton({
  account,
  profile,
  online,
}: {
  account: SessionControl
  profile?: ReturnType<typeof useProfile>
  online: boolean
}) {
  const { session, accept } = account
  const { user } = session
  const standalone = user === null && !!session.requiresAccount
  const registration = user === null && session.registration !== false
  const verifiedEmail = session.verifiedEmail
  const emailRegistered = user === null && !!session.emailRegistered
  const emailEntry = !!verifiedEmail && (emailRegistered || registration)
  const emailSignupOrigin = user === null && registration ? session.emailSignupOrigin : undefined
  const requestedSignup = !!verifiedEmail && passwordSignupRequested()
  const [form, show] = useState<Form | undefined>(() => {
    if (!standalone) return
    if (requestedSignup && registration && !emailRegistered) return 'register'
    return emailEntry ? 'email' : 'login'
  })
  const [busy, send] = useState(false)
  const [error, report] = useState('')
  const dirty = profile?.dirty
  const conflicts = profile?.conflicts ?? []
  const conflict = !!conflicts.length
  const trouble = conflict || !!profile?.error
  const sync = conflict
    ? 'Review conflicting saves'
    : profile?.error
    ? 'Sync failed'
    : !online
    ? 'Offline'
    : dirty
    ? 'Saving…'
    : 'Synced'
  function choose(op?: Form) {
    report('')
    show(op)
  }
  useEffect(() => {
    if (conflict) choose('profile')
  }, [conflict])
  async function submit(op: Form, fields?: FormData) {
    if (busy) return
    send(true)
    report('')
    const token = op === 'register' && !standalone ? guestToken() : undefined
    const data =
      token && profile
        ? { custom: stored('custom', {}), campaign: stored(campaignKey, profile.save) }
        : undefined
    try {
      const result = await request<Result>(op, {
        user,
        token,
        data,
        ...Object.fromEntries(fields?.entries() || []),
      })
      if (op === 'logout' && verifiedEmail) local.set('emailSignedOut', verifiedEmail)
      else if (result.user) local.set('emailSignedOut', null)
      let retainedDraft = false
      try {
        if (op === 'register' && result.user && data) {
          if (local.get('seatToken') === token) local.set('seatToken', uid())
          if (same(stored('custom', {}), data.custom)) local.set('custom', null)
          if (same(stored(campaignKey, null), data.campaign)) local.set(campaignKey, null)
          for (const key of ['draft', 'chapter-loadout']) {
            const original = local.get(key)
            if (!original) continue
            if (tab.set('user.' + result.user + '.' + key, original)) local.set(key, null)
            else if (key === 'draft') retainedDraft = true
          }
        }
      } finally {
        // Account creation is already committed. Never skip the one-time key.
        accept(result, retainedDraft)
      }
    } catch (e: any) {
      report(e.message)
    } finally {
      send(false)
    }
  }
  const creating = form === 'register'
  const resetting = form === 'recover'
  const emailSignIn = form === 'email'
  const choosingName = emailSignIn && !emailRegistered
  const displayName = choosingName || (creating && !!verifiedEmail)
  const emailProof = user !== null && !!session.email && session.email === verifiedEmail
  const hasPassword = user !== null && session.hasPassword !== false
  const passwordAction = hasPassword ? (emailProof ? 'Reset password' : titles.password) : 'Set password'
  const currentPasswordRequired = form === 'login' || form === 'link-email' ||
    ((form === 'password' || form === 'code') && !emailProof)
  const action = form === 'password' ? passwordAction : choosingName ? 'Create account' : form && titles[form]
  const title = emailSignIn ? (choosingName ? 'Choose your display name' : 'Sign in to Netrunner') : action
  const decks = Object.keys(profile?.custom ?? {}).length
  // Never collect passwords over an unencrypted network connection.
  if (location.protocol !== 'https:' && !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname)) return null
  return (
    <>
      {!standalone && (
        <button
          className={'bare accountButton' + (trouble ? ' problem' : '')}
          aria-label={user ? 'Player profile' : 'Sign in'}
          title={user ? user + ' · ' + sync : 'Playing as a guest · Sign in'}
          onClick={() => choose(user ? 'profile' : 'login')}
        >
          <svg
            aria-hidden="true"
            width="21"
            height="21"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.6"
          >
            <circle cx="12" cy="8" r="4" />
            <path d="M4 21c0-10 16-10 16 0" />
          </svg>
          <span>{user || 'Sign in'}</span>
          {(trouble || dirty) && <b aria-label={sync}>{trouble ? '!' : '·'}</b>}
        </button>
      )}
      {form && (
        <AccountPanel
          standalone={standalone}
          close={() => {
            if (!busy) choose()
          }}
        >
          <div className="accountPanel">
            {standalone ? (
              <small className="signInBrand"><Mark /> Netrunner</small>
            ) : (
              <small>{user || 'Playing as a guest'}</small>
            )}
            <h2>{title}</h2>
            {form === 'profile' && profile ? (
              <>
                <p role="status">
                  {sync} · {decks} saved {decks === 1 ? 'deck' : 'decks'} · {storyPlace(profile.save)}
                </p>
                {conflict && (
                  <section className="accountConflict">
                    <h3>Which changes do you want to keep?</h3>
                    <p>
                      Both versions changed. Your choice replaces the other version of the listed items only.
                    </p>
                    <div className="duel">
                      {(['local', 'remote'] as const).map((side) => (
                        <div key={side}>
                          <h3>{side === 'local' ? 'This tab' : 'Server'}</h3>
                          {conflicts.map((pair, i) => (
                            <p key={i}>{pair[side]}</p>
                          ))}
                          <button onClick={() => profile.resolve(side === 'local')}>
                            {side === 'local' ? 'Keep this tab' : 'Keep server'}
                          </button>
                        </div>
                      ))}
                    </div>
                  </section>
                )}
                {profile.error && (
                  <>
                    <p role="alert">{profile.error}</p>
                    <button onClick={profile.retry}>Retry sync</button>
                  </>
                )}
                {dirty && <p>Keep this tab open until your changes sync.</p>}
                {session.user !== null && session.email && <p>Google sign-in · {session.email}</p>}
                {session.user !== null && !session.email && verifiedEmail && hasPassword && (
                  <button onClick={() => choose('link-email')}>Link Google sign-in</button>
                )}
                <button onClick={() => choose('password')}>{passwordAction}</button>
                {hasPassword && <button onClick={() => choose('code')}>Replace recovery key</button>}
                <button
                  className="bare"
                  disabled={busy}
                  onClick={() => (dirty ? choose('logout') : submit('logout'))}
                >
                  Sign out
                </button>
              </>
            ) : (
              <>
                {emailSignIn && (
                  <p>
                    Google verified <strong>{verifiedEmail}</strong>.
                    {choosingName && ' Other players will see your display name.'}
                    {requestedSignup && emailRegistered && ' An account already exists for this email. Continue to sign in.'}
                  </p>
                )}
                {form === 'link-email' && (
                  <p>Confirm your password to sign in to this player account with <strong>{verifiedEmail}</strong>.</p>
                )}
                {form === 'login' && (
                  <p>
                    {!standalone
                      ? 'Resume your matches, decks and story on this server. This browser’s guest saves stay separate.'
                      : registration
                      ? 'Sign in to play on this server.'
                      : 'This server is open to existing accounts only.'}
                  </p>
                )}
                {creating && (
                  <p>
                    {!standalone && 'Your guest matches, saved decks and story move to this account. '}
                    {displayName ? 'Your display name is visible in multiplayer.' : 'Your username is visible in multiplayer.'}
                  </p>
                )}
                {form === 'password' && <p>Other devices will be signed out. You’ll get a new recovery key.</p>}
                {form === 'code' && <p>The new key replaces your old one immediately.</p>}
                {form === 'logout' && (
                  <p>Some changes haven’t synced. Sign back in on this tab to resume syncing.</p>
                )}
                {resetting && (
                  <p>This uses your recovery key, signs out other devices and gives you a new key.</p>
                )}
                <form
                  key={form}
                  onSubmit={(e) => {
                    e.preventDefault()
                    submit(form, new FormData(e.currentTarget))
                  }}
                >
                  {creating && verifiedEmail && (
                    <label>
                      Verified email
                      <input name="email" type="email" readOnly value={verifiedEmail} />
                    </label>
                  )}
                  {!user && (!emailSignIn || choosingName) && (
                    <label>
                      {displayName ? 'Display name' : 'Username'}
                      <input
                        autoFocus
                        name="username"
                        aria-label={displayName ? 'Display name' : 'Username'}
                        autoComplete={displayName ? 'nickname' : 'username'}
                        required
                        spellCheck={false}
                        autoCapitalize="none"
                        minLength={3}
                        maxLength={24}
                        pattern="[a-zA-Z0-9_]{3,24}"
                        title="3–24 letters, digits or underscores"
                      />
                      {(creating || choosingName) && <span>3–24 letters, digits or underscores.</span>}
                    </label>
                  )}
                  {resetting && (
                    <label>
                      Recovery key
                      <input
                        name="code"
                        type="password"
                        autoComplete="off"
                        required
                        spellCheck={false}
                        autoCapitalize="none"
                      />
                    </label>
                  )}
                  {currentPasswordRequired && (
                    <label>
                      {form === 'login' ? 'Password' : 'Current password'}
                      <input type="password" autoComplete="current-password" name="password" required />
                    </label>
                  )}
                  {(creating || resetting || form === 'password') && (
                    <label>
                      {creating ? 'Password' : 'New password'}
                      <input
                        type="password"
                        autoComplete="new-password"
                        aria-label={creating ? 'Password' : 'New password'}
                        name={creating ? 'password' : 'newPassword'}
                        minLength={minPasswordLength}
                        required
                      />
                      <span>Use a unique password of {minPasswordLength}–{maxPasswordLength} characters.</span>
                    </label>
                  )}
                  <button className="primary" disabled={busy}>
                    {busy ? 'Working…' : action}
                  </button>
                </form>
                {emailSignIn ? (
                  <>
                    {choosingName && (
                      <button disabled={busy} onClick={() => choose('register')}>Create account with email and password</button>
                    )}
                    <button className="bare" disabled={busy} onClick={() => choose('login')}>
                      Sign in with a password
                    </button>
                  </>
                ) : form === 'login' ? (
                  <>
                    {emailSignupOrigin && (
                      <a href={new URL('/?signup=password', emailSignupOrigin).href}>Create account with email and password</a>
                    )}
                    {emailEntry ? (
                      <button disabled={busy} onClick={() => choose('email')}>Continue with Google email</button>
                    ) : registration && (
                      <button disabled={busy} onClick={() => choose('register')}>
                        {emailSignupOrigin ? 'Create account without email' : 'Create account'}
                      </button>
                    )}
                    <button className="bare" disabled={busy} onClick={() => choose('recover')}>
                      Forgot password?
                    </button>
                  </>
                ) : (
                  <button className="bare" disabled={busy} onClick={() => choose(user ? 'profile' : (creating && emailEntry ? 'email' : 'login'))}>
                    Back
                  </button>
                )}
              </>
            )}
            {error && <p role="alert">{error}</p>}
          </div>
        </AccountPanel>
      )}
    </>
  )
}
