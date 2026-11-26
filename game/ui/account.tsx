import { type ReactNode, useEffect, useState } from 'react'
import { tab, local, guestToken, sameJson as same, stored, uid, User } from './storage.ts'
import { campaignKey, request, type Result, type Session, type SessionControl } from './profile.ts'
import { AccountForm, accountOptions, type Form, type AccountAction } from './account/forms.tsx'
import { ProfilePanel, Recovery, syncStatus, type PlayerProfile } from './account/player.tsx'
import { Modal, Mark } from './shared.tsx'
import './account.css'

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

// The server claimed the guest saves. Remove only copies that have not
// changed during the request. Drafts stay with the guest if the move fails.
function moveGuestSaves(user: string, token: string, data: { custom: unknown; campaign: unknown }) {
  let retainedDraft = false
  if (local.get('seatToken') === token) local.set('seatToken', uid())
  if (same(stored('custom', {}), data.custom)) local.set('custom', null)
  if (same(stored(campaignKey, null), data.campaign)) local.set(campaignKey, null)
  for (const key of ['draft', 'chapter-loadout']) {
    const original = local.get(key)
    if (!original) continue
    if (tab.set('user.' + user + '.' + key, original)) local.set(key, null)
    else if (key === 'draft') retainedDraft = true
  }
  return retainedDraft
}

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
  profile?: PlayerProfile
  online: boolean
}) {
  const { session, accept } = account
  const options = accountOptions(session, !!session.verifiedEmail && passwordSignupRequested())
  const { user, standalone, verifiedEmail, requestedSignup, registration, emailRegistered, emailEntry } = options
  const [form, show] = useState<Form | undefined>(() => {
    if (!standalone) return
    if (requestedSignup && registration && !emailRegistered) return 'register'
    return emailEntry ? 'email' : 'login'
  })
  const [busy, send] = useState(false)
  const [error, report] = useState('')
  const dirty = profile?.dirty
  const conflict = !!profile?.conflicts.length
  const trouble = conflict || !!profile?.error
  const sync = syncStatus(profile, online)
  function choose(op?: Form) {
    report('')
    show(op)
  }
  useEffect(() => {
    if (conflict) choose('profile')
  }, [conflict])
  async function submit(op: AccountAction, fields?: FormData) {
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
        if (op === 'register' && result.user && data && token)
          retainedDraft = moveGuestSaves(result.user, token, data)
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
            {form === 'profile' ? (
              profile && <ProfilePanel options={options} profile={profile} sync={sync} busy={busy} choose={choose} submit={submit} />
            ) : (
              <AccountForm form={form} options={options} busy={busy} choose={choose} submit={submit} />
            )}
            {error && <p role="alert">{error}</p>}
          </div>
        </AccountPanel>
      )}
    </>
  )
}
