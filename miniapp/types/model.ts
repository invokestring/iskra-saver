export type Viewer = {
  id: string
  firstName: string
  lastName: string | null
  username: string | null
  photoUrl: string | null
  premium: boolean
  isAdmin: boolean
}
export type Chat = { name: string | null; username: string | null }
export type Media = {
  type: 'photo' | 'voice' | 'round' | 'sticker' | 'gif' | 'video' | 'audio' | 'document'
  duration?: number
  caption?: string
}
export type EventBody =
  | { kind: 'edited'; before: string; after: string }
  | { kind: 'deleted'; text: string }
  | { kind: 'media'; media: Media }
export type Entry = EventBody & { chat: Chat; id: number; at: number }
export type Totals = { edited: number; deleted: number; media: number }
export type Day = Totals & { at: number }
export type TargetDraft = { chatRef: string; command: string; interval: string }
export type Target = Omit<TargetDraft, 'interval'> & {
  intervalSeconds: number
  id: number
  title: string | null
  enabled: boolean
  nextAttemptAt: number | null
  lastResult: string | null
}
export type LinkButton = { text: string; url: string; style: string }
export type Responder = { text: string; media: 'photo' | 'gif' | null; buttons: LinkButton[] }
export type Timer = { zoneId: string | null; format: string; position: string }
type Configured = { configured: boolean; enabled: boolean }
export type Modules = {
  responder: Responder & Configured
  timer: Timer & Configured
  cards: { targets: Target[] }
  stickers: { enabled: boolean; removed: number; skipOwn: boolean }
  onliner: { enabled: boolean }
}
export type ToggleKey = Exclude<keyof Modules, 'cards'>
export type BanDraft = { target: string; reason: string; termDays: number }
export type Admin = {
  stats: { users: number; connections: number }
  powered: boolean
}
export type Overview = {
  viewer: Viewer
  links: { channel: string; support: string }
  commands: { mute: string; prank: string; stop: string }
  account: { authorized: boolean; phoneMasked: string | null; label: string | null }
  connection: { connected: boolean; since: number | null; rights: string[]; botUsername: string }
  admin: Admin | null
  journal: Entry[]
  saveJournal: boolean
  journalUnreadable: boolean
  history: Day[]
  week: Day[]
  modules: Modules
}
export type Validation<T> = { ok: true; value: T } | { ok: false; error: string }
