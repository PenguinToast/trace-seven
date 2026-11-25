import { randomUUID } from 'node:crypto'
import { accessSync, chmodSync, constants, lstatSync, readlinkSync, renameSync, rmSync, symlinkSync, unlinkSync } from 'node:fs'
import { dirname, isAbsolute, join } from 'node:path'

export function writerSocket(path: string) {
  if (!isAbsolute(path)) throw Error('GAME_WRITER_SOCKET must be an absolute path')
  const directory = dirname(path)
  const name = 'writer-' + randomUUID() + '.sock'
  const socket = join(directory, name)
  const temporary = socket + '.link'
  if (Buffer.byteLength(socket) > 107 || Buffer.byteLength(path) > 107) throw Error('GAME_WRITER_SOCKET path is too long')
  accessSync(directory, constants.W_OK | constants.X_OK)
  function previousTarget() {
    try {
      const target = readlinkSync(path)
      if (!/^writer-[0-9a-f-]{36}\.sock$/.test(target)) throw Error('Unexpected target of GAME_WRITER_SOCKET')
      return target
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ENOENT') throw error
    }
  }
  // Fail preflight if a regular file occupies the published path.
  previousTarget()
  return {
    socket,
    prepare() {
      process.on('exit', () => {
        rmSync(temporary, { force: true })
        rmSync(socket, { force: true })
      })
      chmodSync(socket, 0o600)
      symlinkSync(name, temporary)
    },
    publish() {
      const previous = previousTarget()
      renameSync(temporary, path)
      // SIGKILL can leave a dead Unix socket. Only its successor, holding
      // the DB writer lock, may remove the previous pointer's socket.
      if (previous && previous !== name) {
        const stale = join(directory, previous)
        if (lstatSync(stale, { throwIfNoEntry: false })?.isSocket()) unlinkSync(stale)
      }
    },
  }
}
