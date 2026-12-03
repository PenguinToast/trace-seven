import { type ReactNode, useEffect, useRef, useState } from 'react'
import { tab, local, uid, AccountStorage, accountStorageKey, migrateAccountStorage } from './storage.ts'
import { request, type Result, type Session, type SessionControl } from './profile.ts'
import { AccountForm, accountOptions, type Form, type AccountAction, type Entry } from './account/forms.tsx'
import { bootstrapAccount, guestSignup, moveGuestSaves } from './account/guest.ts'
import { retryConnection } from './reconnect.ts'
import { ProfilePanel, Recovery, syncStatus, type PlayerProfile } from './account/player.tsx'
import { Glyph, Icon } from './icons.tsx'
import { Mark, Wordmark } from './Brand.tsx'
import { Modal } from './shared.tsx'
import './account.css'

function accountEntry(): Entry | undefined {
  const url = new URL(location.href)
  const params = new URLSearchParams(url.hash.slice(1))
  for (const kind of ['verify', 'google-email'] as const) {
    const token = params.get(kind)
    if (token !== null) return { kind, token }
  }
  const kind = url.searchParams.get('signin')
  if (kind === 'google' || kind === 'google-error' || kind === 'google-cancelled') return { kind }
  if (url.searchParams.get('signup') === 'password') return { kind: 'password-signup' }
}

// Remount the whole table, including its socket and pending commands, whenever
// the cookie changes. Never put the session cookie or recovery code in storage.
export function Accounts({ children }: { children: (control: SessionControl) => ReactNode }) {
  const [session, setSession] = useState<Session>()
  const [serial, next] = useState(0)
  const retryDelay = useRef(1500)
  const [entry, setEntry] = useState(accountEntry)
  const dismissEntry = () => {
    const url = new URL(location.href)
    if (entry && 'token' in entry) url.hash = ''
    if (url.searchParams.get('signup') === 'password') url.searchParams.delete('signup')
    if (url.searchParams.get('signin')?.startsWith('google')) url.searchParams.delete('signin')
    history.replaceState(history.state, '', url)
    setEntry(undefined)
  }
  const [secret, setSecret] = useState<{ account: string; user: string; code?: string; retainedGuestData: boolean }>()
  const check = () => {
    setSession(undefined)
    next((i) => i + 1)
  }
  function activate(value: Session, claimedGuest = false) {
    retryDelay.current = 1500
    const previousPlayer = tab.get('player')
    const player = value.user !== null ? accountStorageKey(value) : null
    setSecret(old => old?.account === player ? old : undefined)
    const sameLegacyPlayer = value.user !== null && value.legacyStorageName === previousPlayer
    if (previousPlayer !== player && !sameLegacyPlayer && !(claimedGuest && previousPlayer === null)) {
      for (const key of ['page', 'match', 'room']) tab.set(key, null)
    }
    if (value.user !== null) migrateAccountStorage(value)
    tab.set('player', player)
    setSession(value)
    next((i) => i + 1)
  }
  function accept({ code, ...value }: Result, guestClaim?: { retainedGuestData: boolean }) {
    if (value.user && (code || guestClaim?.retainedGuestData))
      setSecret({ account: accountStorageKey(value), code, user: value.user, retainedGuestData: !!guestClaim?.retainedGuestData })
    activate(value, !!guestClaim)
    local.set('accountChange', uid())
  }
  useEffect(() => {
    const changed = (e: StorageEvent) => {
      if (e.key === 'accountChange' || (e.key === 'seatToken' && e.oldValue)) check()
    }
    const restored = (e: PageTransitionEvent) => {
      if (e.persisted) check()
    }
    const openedLink = () => {
      const link = accountEntry()
      if (link) {
        setEntry(link)
        next(i => i + 1)
      }
    }
    window.addEventListener('storage', changed)
    window.addEventListener('pageshow', restored)
    window.addEventListener('hashchange', openedLink)
    return () => {
      window.removeEventListener('storage', changed)
      window.removeEventListener('pageshow', restored)
      window.removeEventListener('hashchange', openedLink)
    }
  }, [])
  useEffect(() => {
    if (session) return
    let alive = true
    let cancelRetry: (() => void) | undefined
    bootstrapAccount(() => request<Session>('account')).then(
      async (value) => {
        if (!alive) return
        const googleReturn = entry?.kind === 'google' && value.googleLogin
        // A gateway assertion can outlive a revoked game session. Require
        // an explicit sign-in and remove any email saved by the old flow.
        local.set('emailSignedOut', null)
        if (googleReturn && value.user === null && value.verifiedEmail && value.emailRegistered &&
            !value.needsGoogleEmailVerification && !value.needsGoogleLink) {
          try {
            const signed = await request<Session>('email', {})
            if (alive) {
              dismissEntry()
              activate(signed)
            }
            return
          } catch {
            // Keep the explicit sign-in button available for a retry.
          }
        }
        if (alive) {
          if (value.user && (googleReturn || entry?.kind === 'password-signup')) dismissEntry()
          activate(value)
        }
      },
      () => {
        if (!alive) return
        cancelRetry = retryConnection(check, retryDelay.current)
        retryDelay.current = Math.min(retryDelay.current * 2, 30000)
      },
    )
    return () => {
      alive = false
      cancelRetry?.()
    }
  }, [serial])
  return (
    <>
      {session && entry ? (
        <AccountButton key={serial} account={{ session, accept, check }} entry={entry} dismissEntry={dismissEntry} online />
      ) : session ? (
        <AccountStorage.Provider key={serial} value={session.user !== null ? accountStorageKey(session) : null}>
          {children({ session, accept, check })}
        </AccountStorage.Provider>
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
  entry,
  dismissEntry = () => {},
}: {
  account: SessionControl
  profile?: PlayerProfile
  online: boolean
  entry?: Entry
  dismissEntry?(): void
}) {
  const { session, accept } = account
  const options = accountOptions(session)
  const { user, verifiedEmail, registration, emailRegistered } = options
  const standalone = !!entry
  const [form, show] = useState<Form | undefined>(() => {
    if (entry?.kind === 'verify') return user ? 'switch' : 'register'
    if (entry?.kind === 'google-email') return !user && verifiedEmail ? 'email' : user ? 'switch' : 'login'
    if (entry?.kind === 'google' && verifiedEmail && (registration || emailRegistered)) return 'email'
    if (entry?.kind === 'password-signup' && registration && !emailRegistered) {
      if (verifiedEmail && !options.googleLogin) return 'register'
      if (options.emailVerification) return 'request-verification'
    }
    if (entry) return 'login'
  })
  const [busy, send] = useState(false)
  const [error, report] = useState('')
  const [address, setAddress] = useState('')
  const [proofAddress, setProofAddress] = useState('')
  const proof = entry && 'token' in entry && (
    (entry.kind === 'verify' && form === 'register') ||
    (entry.kind === 'google-email' && form === 'email')
  ) ? entry : undefined
  useEffect(() => {
    if (!proof) return
    let active = true
    setProofAddress('')
    request<{ email: string }>('verification-details', {
      emailToken: proof.token, purpose: proof.kind,
      ...(session.user !== null && { user, accountId: session.accountId }),
    }).then(result => { if (active) setProofAddress(result.email) },
      (error: Error) => { if (active) report(error.message) })
    return () => { active = false }
  }, [proof, session])
  const [notice, note] = useState(() => {
    if (entry?.kind === 'google-error') return 'Google sign-in could not be completed. Please try again.'
    if (entry?.kind === 'google-cancelled') return 'Google sign-in was cancelled.'
    if (entry?.kind === 'google' && !verifiedEmail) return 'Google sign-in expired. Please try again.'
    if (entry?.kind === 'google-email' && !verifiedEmail)
      return 'Sign in with the same Google account in this browser, then open the verification link again.'
    return ''
  })
  const dirty = profile?.dirty
  const conflict = !!profile?.conflicts.length
  const trouble = conflict || !!profile?.error
  const sync = syncStatus(profile, online)
  function choose(op?: Form) {
    report('')
    note('')
    show(op)
  }
  useEffect(() => {
    if (conflict) choose('profile')
  }, [conflict])
  async function submit(op: AccountAction, fields?: FormData) {
    if (busy || proof && !proofAddress) return
    send(true)
    report('')
    const guest = !user && (op === 'register' || op === 'email' && fields?.has('username')) ?
      guestSignup(profile?.save) : undefined
    try {
      const body = {
        ...(session.user !== null && { user, accountId: session.accountId }),
        ...(guest && { token: guest.token, data: guest.data }),
        ...Object.fromEntries(fields?.entries() || []),
      }
      if (op === 'request-verification') {
        const email = String(fields?.get('email') ?? '')
        await request(op, body)
        setAddress(email)
        if (form === 'sent') note('Another verification email was requested.')
        else choose('sent')
        return
      }
      const result = await request<Result>(op, proof ? { ...body, emailToken: proof.token, email: proofAddress } : body)
      if (proof || entry && !('token' in entry)) dismissEntry()
      let guestClaim
      try {
        guestClaim = moveGuestSaves(result, guest)
      } finally {
        // Account creation is already committed. Never skip the one-time key.
        accept(result, guestClaim)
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
          title={user ? user + ' · ' + sync : 'Guest progress is saved in this browser · Sign in to sync'}
          onClick={() => choose(user ? 'profile' : 'login')}
        >
          <Icon name="account" />
          <span>{user || 'Sign in'}</span>
          {(trouble || dirty) && <b aria-label={sync}>{trouble && <Glyph name="badPub" />}</b>}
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
              <Wordmark caption />
            ) : (
              <small>{user || 'Playing as a guest'}</small>
            )}
            {entry && !('token' in entry) && user ? (
              <>
                <p role="status">{notice}</p>
                <button onClick={dismissEntry}>Continue as {user}</button>
              </>
            ) : form === 'profile' ? (
              profile && <ProfilePanel options={options} profile={profile} sync={sync} busy={busy} choose={choose} submit={submit} />
            ) : (
              <AccountForm form={form} options={options} busy={busy} dirty={dirty} choose={choose} submit={submit}
                entry={entry} dismissEntry={dismissEntry} address={address}
                notice={notice || (proof && !proofAddress && !error ? 'Checking the verification link…' : '')}
                proofAddress={proofAddress} awaitingProof={!!proof && !proofAddress} />
            )}
            {error && <p role="alert">{error}</p>}
          </div>
        </AccountPanel>
      )}
    </>
  )
}
