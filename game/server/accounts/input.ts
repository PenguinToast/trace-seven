export const maxSaveBytes = 1024 * 1024
export const saveTooLarge = 'Save is too large (maximum 1 MB).'

export class AccountError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

export const tokenOK = (s: unknown): s is string => typeof s === 'string' && /^[a-f0-9]{64}$/.test(s)
