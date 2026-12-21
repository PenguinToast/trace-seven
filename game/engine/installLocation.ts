// Mixed install menus have two different destinations. Only the wire
// key (also used by the install cost and choice identity) encodes both.
export type InstallServer = { id: string; label: string }
export type InstallLocation = InstallServer | { hostUid: string; label: string }

const prefix = 'host/'
export const installKey = (site: InstallLocation) => 'hostUid' in site ? prefix + site.hostUid : site.id
export const installHostUid = (key?: string) => key?.startsWith(prefix) ? key.slice(prefix.length) : undefined
