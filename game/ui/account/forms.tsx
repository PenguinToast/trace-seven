import { minPasswordLength, maxPasswordLength } from '../../protocol.ts'
import type { Session } from '../profile.ts'

export type AccountAction = 'login' | 'register' | 'email' | 'recover' | 'password' |
  'code' | 'logout' | 'request-verification' | 'display-name'
export type Form = AccountAction | 'profile' | 'sent' | 'switch'
export type Entry = { kind: 'verify' | 'google-email'; token: string } |
  { kind: 'google' | 'google-error' | 'google-cancelled' | 'password-signup' }

export function accountOptions(session: Session) {
  const { user, verifiedEmail } = session
  const guest = user === null
  const emailProof = !guest && !!session.email && session.email === verifiedEmail
  const hasPassword = !guest && session.hasPassword !== false
  return {
    user, verifiedEmail, emailProof, hasPassword,
    registration: guest && session.registration !== false,
    emailRegistered: guest && !!session.emailRegistered,
    emailSignupOrigin: guest && session.registration !== false ? session.emailSignupOrigin : undefined,
    linkedEmail: !guest ? session.email : undefined,
    emailVerification: !!session.emailVerification,
    googleLogin: !!session.googleLogin,
    needsGoogleEmailVerification: !!session.needsGoogleEmailVerification,
    passwordAction: !hasPassword ? 'Set password' : emailProof ? 'Reset password' : 'Change password',
  }
}
export type FormProps = {
  options: ReturnType<typeof accountOptions>
  busy: boolean
  choose(op: Form): void
  submit(op: AccountAction, fields?: FormData): void
}

function DisplayName({ initial }: { initial?: string }) {
  return <label>
    Display name
    <input name="username" autoComplete="nickname" defaultValue={initial} required
      autoCapitalize="none" spellCheck={false} minLength={3} maxLength={24}
      pattern="[a-zA-Z0-9_]{3,24}" title="3–24 letters, digits or underscores" />
    <span>Other players see this name. Use 3–24 letters, digits or underscores.</span>
  </label>
}
function EmailField({ email, login = false, readOnly = false }: { email?: string; login?: boolean; readOnly?: boolean }) {
  return <label>
    Email address
    <input type="email" name="email" defaultValue={email} readOnly={readOnly} required
      autoComplete={login ? 'username' : 'email'} autoCapitalize="none" spellCheck={false} />
  </label>
}
function PasswordField({ create, label, name }: { create?: boolean; label: string; name: string }) {
  return <label>
    {label}
    <input type="password" name={name} autoComplete={create ? 'new-password' : 'current-password'}
      required minLength={create ? minPasswordLength : undefined} />
    {create && <span>Use {minPasswordLength}–{maxPasswordLength} characters.</span>}
  </label>
}

type AccountFormProps = FormProps & {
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
  logout: 'Sign out', switch: 'Sign out',
}
export function AccountForm({ form, options, busy, choose, submit, entry, address, notice, dismissEntry,
  proofAddress, awaitingProof }: AccountFormProps) {
  const { user, registration, verifiedEmail, emailRegistered, emailVerification, googleLogin,
    emailSignupOrigin, passwordAction, hasPassword, emailProof, needsGoogleEmailVerification } = options
  const login = form === 'login'
  const recover = form === 'recover'
  const email = form === 'email'
  const register = form === 'register'
  const request = form === 'request-verification'
  const canRegister = registration && (emailVerification || !!verifiedEmail || !!emailSignupOrigin)
  const googleProofNeeded = !!needsGoogleEmailVerification && entry?.kind !== 'google-email'
  const googleChallenge = email && googleProofNeeded
  const gatewaySignup = !!verifiedEmail && !googleLogin
  let title = headings[form]
  if (googleChallenge) title = 'Verify your email'
  else if (email && emailRegistered) title = 'Continue to Trace Seven'
  else if (form === 'password') title = passwordAction
  const button = login ? 'Sign in' : form === 'sent' ? 'Resend verification email' : request || googleChallenge ? 'Send verification email' :
    email ? emailRegistered ? 'Continue' : 'Create account' : register ? 'Create account' :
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
    <h2>{title}</h2>
    {notice && <p role="status">{notice}</p>}
    {login && <p>Your guest progress stays in this browser. {(canRegister || registration && googleLogin) && 'Create an account to sync it across browsers. '}
      Signing in to an existing account opens that account’s saves.</p>}
    {login && googleLogin && <a className="googleLogin" href="/api/account/google/start">Continue with Google</a>}
    {login && !registration && !user && <p>New account registration is closed.</p>}
    {request && <p>We’ll email you a link. Open it in this browser to bring your guest progress to your new account.</p>}
    {form === 'sent' && <p>Look for a Trace Seven verification link at <strong>{address}</strong>.
      {needsGoogleEmailVerification && address === verifiedEmail ? ' Open it in this browser to finish Google sign-in.' :
        !user && ' If you already have an account, sign in with that address.'}</p>}
    {(register || email && !emailRegistered && !googleChallenge) &&
      <p>Your guest matches, decks and campaign from this browser move to your new account.</p>}
    {email && <p>{googleChallenge ? 'We’ll send a verification link to' : 'Continue with Google as'} <strong>{verifiedEmail}</strong>.</p>}
    {form === 'password' && <p>Other devices will be signed out. You’ll get a new recovery key.</p>}
    {form === 'code' && <p>Store the replacement key privately. It takes effect immediately.</p>}
    {form === 'logout' && <p>Some changes haven’t synced. Sign back in on this tab to resume syncing.</p>}
    {form === 'switch' && <p>You’re signed in as <strong>{user}</strong>. Sign out to continue with this link.</p>}
    {recover && <p>Enter your recovery key and a new password. Other devices will be signed out.</p>}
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
      {recover && <label>Recovery key<input name="code" type="password" autoComplete="off" spellCheck={false} required /></label>}
      {(login || (form === 'password' || form === 'code') && hasPassword && !emailProof) &&
        <PasswordField name="password" label={login ? 'Password' : 'Current password'} />}
      {(register || recover || form === 'password') &&
        <PasswordField create name={register ? 'password' : 'newPassword'} label={register ? 'Password' : 'New password'} />}
      <button className="primary" disabled={busy || awaitingProof}>{busy ? 'Working…' : button}</button>
    </form>
    {login && canRegister && !(entry && 'token' in entry) && (emailSignupOrigin && !emailVerification && !verifiedEmail ?
      <a href={new URL('/?signup=password', emailSignupOrigin).href}>Create account</a> :
      <button disabled={busy} onClick={signup}>Create account</button>)}
    {login && verifiedEmail && (emailRegistered || registration) &&
      <button disabled={busy} onClick={() => choose('email')}>Continue as {verifiedEmail}</button>}
    {email && !emailRegistered && registration && gatewaySignup &&
      <button disabled={busy} onClick={() => choose('register')}>Create account with a password</button>}
    {email && !entry && <button className="bare" disabled={busy} onClick={() => choose('login')}>Sign in with a password</button>}
    {login && <button className="bare" disabled={busy} onClick={() => choose('recover')}>Use a recovery key</button>}
    {(form === 'sent' || entry?.kind === 'verify' && register) && emailVerification &&
      <button className="bare" disabled={busy} onClick={() => choose('request-verification')}>
        {form === 'sent' ? 'Use another email' : 'Request a new verification link'}
      </button>}
    {((!login && !email) || !!entry) && <button className="bare" disabled={busy} onClick={startOver}>
      {entry && !user ? 'Continue as guest' : entry ? 'Cancel' : user ? 'Back to profile' : 'Back to sign in'}
    </button>}
    {!user && <a href="/privacy">Privacy policy</a>}
  </>
}
