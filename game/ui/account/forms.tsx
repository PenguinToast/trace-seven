import { minPasswordLength, maxPasswordLength } from '../../protocol.ts'
import type { Session } from '../profile.ts'
import { tab } from '../storage.ts'
import { useLanguage } from '../i18n/language.tsx'

export type AccountAction = 'login' | 'register' | 'email' | 'recover' | 'password' |
  'code' | 'logout' | 'logout-all' | 'request-verification' | 'display-name'
export type Form = AccountAction | 'profile' | 'sent' | 'switch'
export type Entry = { kind: 'verify' | 'google-email'; token: string } |
  { kind: 'google' | 'google-error' | 'google-cancelled' | 'password-signup' }

export function accountOptions(session: Session) {
  const { user, verifiedEmail } = session
  const guest = user === null
  const hasPassword = !guest && session.hasPassword !== false
  return {
    user, verifiedEmail, hasPassword,
    registration: guest && session.registration !== false,
    emailRegistered: guest && !!session.emailRegistered,
    emailSignupOrigin: guest && session.registration !== false ? session.emailSignupOrigin : undefined,
    linkedEmail: !guest ? session.email : undefined,
    emailVerification: !!session.emailVerification,
    googleLogin: !!session.googleLogin,
    needsGoogleEmailVerification: !!session.needsGoogleEmailVerification,
    needsGoogleLink: guest ? session.needsGoogleLink : undefined,
    passwordAction: hasPassword ? 'Change password' : 'Set password',
  }
}
export type FormProps = {
  options: ReturnType<typeof accountOptions>
  busy: boolean
  choose(op: Form): void
  submit(op: AccountAction, fields?: FormData): void
}

function DisplayName({ initial }: { initial?: string }) {
  const { t } = useLanguage()
  return <label>
    {t('Display name')}
    <input name="username" autoComplete="nickname" defaultValue={initial} required
      autoCapitalize="none" spellCheck={false} minLength={3} maxLength={24}
      pattern="[a-zA-Z0-9_]{3,24}" title={t('3–24 letters, digits or underscores')} />
    <span>{t('Other players see this name. Use 3–24 letters, digits or underscores.')}</span>
  </label>
}
function EmailField({ email, login = false, readOnly = false }: { email?: string; login?: boolean; readOnly?: boolean }) {
  const { t } = useLanguage()
  return <label>
    {t('Email address')}
    <input type="email" name="email" defaultValue={email} readOnly={readOnly} required
      autoComplete={login ? 'username' : 'email'} autoCapitalize="none" spellCheck={false} />
  </label>
}
function PasswordField({ create, label, name }: { create?: boolean; label: string; name: string }) {
  const { t } = useLanguage()
  return <label>
    {t(label)}
    <input type="password" name={name} autoComplete={create ? 'new-password' : 'current-password'}
      required minLength={create ? minPasswordLength : undefined} />
    {create && <span>{t('Use {min}–{max} characters.').replace('{min}', String(minPasswordLength)).replace('{max}', String(maxPasswordLength))}</span>}
  </label>
}

type AccountFormProps = FormProps & {
  dirty?: boolean
  form: Exclude<Form, 'profile'>
  entry?: Entry
  address: string
  proofAddress: string
  awaitingProof: boolean
  notice: string
  dismissEntry(): void
}
const headings = {
  login: 'Sign in', recover: 'Reset password',
  register: 'Create account', 'request-verification': 'Create account',
  sent: 'Check your email', 'display-name': 'Change display name',
  email: 'Choose your display name', password: 'Change password', code: 'Replace recovery key',
  logout: 'Sign out', 'logout-all': 'Sign out all devices', switch: 'Sign out',
}
export function AccountForm({ form, options, busy, choose, submit, entry, address, notice, dismissEntry,
  proofAddress, awaitingProof, dirty }: AccountFormProps) {
  const { t } = useLanguage()
  const { user, registration, verifiedEmail, emailRegistered, emailVerification, googleLogin,
    emailSignupOrigin, passwordAction, hasPassword, needsGoogleEmailVerification } = options
  const login = form === 'login'
  const recover = form === 'recover'
  const email = form === 'email'
  const register = form === 'register'
  const request = form === 'request-verification'
  const canRegister = registration && (emailVerification || !!verifiedEmail || !!emailSignupOrigin)
  const googleProofNeeded = !!needsGoogleEmailVerification && entry?.kind !== 'google-email'
  const googleChallenge = email && googleProofNeeded
  const link = email && !googleChallenge && options.needsGoogleLink
  const gatewaySignup = !!verifiedEmail && !googleLogin
  let title = headings[form]
  if (googleChallenge) title = 'Verify your email'
  else if (link) title = 'Link Google to your account'
  else if (email && emailRegistered) title = 'Continue to Trace Seven'
  else if (form === 'password') title = passwordAction
  const button = login ? 'Sign in' : form === 'sent' ? 'Resend verification email' : request || googleChallenge ? 'Send verification email' :
    link ? 'Link and sign in' : email ? emailRegistered ? 'Continue' : 'Create account' : register ? 'Create account' :
    form === 'display-name' ? 'Save display name' : title
  const op: AccountAction = login ? 'login' : recover ? 'recover' : form === 'switch' ? 'logout' :
    form === 'sent' || googleChallenge ? 'request-verification' : form as AccountAction
  const startOver = () => {
    dismissEntry()
    choose(user ? 'profile' : 'login')
  }
  function signup() {
    choose(gatewaySignup ? 'register' : 'request-verification')
  }
  return <>
    <h2>{t(title)}</h2>
    {notice && <p role="status">{notice}</p>}
    {login && <p>
      {t('Guest games expire 30 days after your last move.')}{' '}
      {(canRegister || registration && googleLogin) && t('Create an account here to keep your games, decks and campaign.') + ' '}
      {t('Signing in to an existing account opens that account’s saves.')}
    </p>}
    {login && googleLogin && <a className="googleLogin" href="/api/account/google/start"
      onClick={() => {
        // Google returns to / and cannot carry link secrets through OAuth.
        if (!entry) tab.set('onlineDestination', location.pathname + location.search + location.hash)
      }}>{t('Continue with Google')}</a>}
    {login && !registration && !user && <p>{t('New account registration is closed.')}</p>}
    {request && <p>{t('We’ll email you a link. Open it in this browser to bring your guest progress to your new account.')}</p>}
    {form === 'sent' && <p>{t('Look for a Trace Seven verification link at')} <strong>{address}</strong>.
      {needsGoogleEmailVerification && address === verifiedEmail ? ' Open it in this browser to finish Google sign-in.' :
        !user && ' If you already have an account, sign in with that address.'}</p>}
    {(register || email && !emailRegistered && !googleChallenge) &&
      <p>{t('Your remaining guest games, decks and campaign from this browser move to your new account.')}</p>}
    {email && <p>{googleChallenge ? t('We’ll send a verification link to') : t('Continue as')} <strong>{verifiedEmail}</strong>.</p>}
    {link === 'password' && <p>{t('Enter your Trace Seven password once to link this Google account. Next time you can sign in with either.')}</p>}
    {link === 'gateway' && <p>{t('Sign in the way you used to and set a password in Player profile. If you no longer have access, contact the server operator.')}</p>}
    {form === 'password' && <p>{t('Other devices will be signed out. You’ll get a new recovery key.')}</p>}
    {!hasPassword && (form === 'password' || form === 'code') &&
      <p>{t('For security, do this within five minutes of signing in. If it’s been longer, sign out and sign back in.')}</p>}
    {form === 'code' && <p>{t('Store the replacement key privately. It takes effect immediately.')}</p>}
    {form === 'logout-all' && <p>{t('This signs you out of Trace Seven everywhere, including this device. Your matches and synced saves stay in your account.')}</p>}
    {dirty && (form === 'logout' || form === 'logout-all') &&
      <p>{t('Some changes haven’t synced. Sign back in on this tab to resume syncing.')}</p>}
    {form === 'switch' && <p>{t('You’re signed in as')} <strong>{user}</strong>{t('. Sign out to continue with this link.')}</p>}
    {recover && <p>{t('Enter your recovery key and a new password. This signs out other devices and unlinks Google. You can link it again with your new password.')}</p>}
    <form key={form} onSubmit={event => {
      event.preventDefault()
      const fields = new FormData(event.currentTarget)
      if (form === 'sent') fields.set('email', address)
      if (googleChallenge && verifiedEmail) fields.set('email', verifiedEmail)
      submit(op, fields)
    }}>
      {(login || recover) && <EmailField email={address || undefined} login />}
      {request && <EmailField email={address || undefined} />}
      {register && (proofAddress || gatewaySignup && entry?.kind !== 'verify') &&
        <EmailField email={proofAddress || verifiedEmail} readOnly />}
      {(register || (email && !emailRegistered && !googleChallenge) || form === 'display-name') &&
        <DisplayName initial={form === 'display-name' ? user ?? undefined : undefined} />}
      {recover && <label>{t('Recovery key')}<input name="code" type="password" autoComplete="off" spellCheck={false} required /></label>}
      {link === 'password' && <PasswordField name="password" label={t('Trace Seven password')} />}
      {(login || (form === 'password' || form === 'code') && hasPassword) &&
        <PasswordField name="password" label={login ? t('Password') : t('Current password')} />}
      {(register || recover || form === 'password') &&
        <PasswordField create name={register ? 'password' : 'newPassword'} label={register ? t('Password') : t('New password')} />}
      {link !== 'gateway' && <button className="primary" disabled={busy || awaitingProof}>{t(busy ? 'Working…' : button)}</button>}
    </form>
    {login && canRegister && !(entry && 'token' in entry) && (emailSignupOrigin && !emailVerification && !verifiedEmail ?
      <a href={new URL('/?signup=password', emailSignupOrigin).href}>{t('Create account')}</a> :
      <button disabled={busy} onClick={signup}>{t('Create account')}</button>)}
    {login && verifiedEmail && (emailRegistered || registration) &&
      <button disabled={busy} onClick={() => choose('email')}>{t('Continue as {user}').replace('{user}', () => verifiedEmail)}</button>}
    {email && !emailRegistered && registration && gatewaySignup &&
      <button disabled={busy} onClick={() => choose('register')}>{t('Create account with a password')}</button>}
    {email && !entry && <button className="bare" disabled={busy} onClick={() => choose('login')}>{t('Sign in with a password')}</button>}
    {(login || link) && <button className="bare" disabled={busy} onClick={() => choose('recover')}>{t('Use a recovery key')}</button>}
    {(form === 'sent' || entry?.kind === 'verify' && register) && emailVerification &&
      <button className="bare" disabled={busy} onClick={() => choose('request-verification')}>
        {form === 'sent' ? t('Use another email') : t('Request a new verification link')}
      </button>}
    {((!login && !email) || !!entry) && <button className="bare" disabled={busy} onClick={startOver}>
      {t(entry && !user ? 'Continue as guest' : entry ? 'Cancel' : user ? 'Back to profile' : 'Back to sign in')}
    </button>}
    {!user && <a href="/privacy">{t('Privacy policy')}</a>}
  </>
}
