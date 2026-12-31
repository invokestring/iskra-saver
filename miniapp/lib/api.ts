import { retrieveRawInitData } from '@tma.js/bridge'
import { ApiError } from './api-error'
import { t } from './i18n'
import { journalDays, type DailyCounts } from './journal'
import { validateCardTarget, validateResponder } from './validation'
import type { Overview, Timer, Responder, TargetDraft, Target, ToggleKey, BanDraft } from '@/types/model'

type Settings = Pick<Overview, 'modules' | 'account'>
type AdminPatch = Pick<Overview, 'admin'>
type User = {
  id: string
  name: string
  username: string | null
  connected: boolean
  premium: boolean | null
  banned: boolean
  modules: string[]
}

export function requestMessage(code: string) {
  switch (code) {
    case 'auth':
    case '401':
      return t('openTelegram')
    case '403':
      return t('accessDenied')
    case '429':
      return t('slowDown')
    case '422':
      return t('invalidData')
    case '409':
      return t('checkPermissions')
    case '404':
      return t('notFound')
    default:
      return t('requestFailed')
  }
}

export function createApi(onDenied: (message: string) => void, lifetime?: AbortSignal) {
  let photo: Promise<string | null> | undefined
  let raw: string | undefined
  try {
    raw = retrieveRawInitData()
  } catch {
    throw new ApiError('auth', t('openTelegram'))
  }
  if (!raw) throw new ApiError('auth', t('openTelegram'))
  async function send<T>(action: string, fields: object = {}, signal?: AbortSignal): Promise<T> {
    const timeout = AbortSignal.timeout(30000)
    const response = await fetch('/api', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Authorization: 'tma ' + raw },
      body: JSON.stringify({ action, ...fields }),
      cache: 'no-store',
      credentials: 'omit',
      redirect: 'error',
      signal: signal ? AbortSignal.any([signal, timeout]) : timeout,
    })
    if (!response.ok) {
      const code = String(response.status)
      const message = requestMessage(code)
      if (response.status === 401 || response.status === 403) onDenied(message)
      throw new ApiError(code, message)
    }
    return response.json()
  }
  const admin = (operation: object) => send<AdminPatch>('admin', { operation })
  async function overview(action: string, fields: object, signal?: AbortSignal): Promise<Overview> {
    const { journalDays: counts, ...data } = await send<
      Omit<Overview, 'history' | 'week'> & { journalDays: DailyCounts[] }
    >(action, fields, signal)
    return { ...data, ...journalDays(counts, Date.now()) }
  }
  return {
    profilePhoto() {
      photo ??= send<{ photoUrl: string | null }>('profilePhoto', {}, lifetime).then(
        (result) => result.photoUrl,
        () => null,
      )
      return photo
    },
    loadOverview: (signal?: AbortSignal) => overview('overview', {}, signal),
    journalStorage: (mode: 'enable' | 'disable' | 'erase') => overview('journalStorage', { mode }),
    setModuleEnabled: (module: ToggleKey, enabled: boolean) =>
      send<Settings>('setModule', { module, enabled }),
    saveTimer: ({ zoneId, position, format }: Timer) =>
      send<Settings>('saveTimer', { zoneId, position, format }),
    async saveResponder(draft: Responder) {
      const result = validateResponder(draft)
      if (!result.ok) throw new ApiError('invalid', result.error)
      return send<Settings>('saveResponder', { text: draft.text, buttons: draft.buttons })
    },
    setStickersSkipOwn: (enabled: boolean) => send<Settings>('skipOwn', { enabled }),
    async addCardTarget(draft: TargetDraft, targets: Target[]) {
      const result = validateCardTarget(draft, targets)
      if (!result.ok) throw new ApiError('invalid', result.error)
      return send<Settings>('addCard', result.value)
    },
    setCardTargetEnabled: (id: number, enabled: boolean) => send<Settings>('setCard', { id, enabled }),
    deleteCardTarget: (id: number) => send<Settings>('deleteCard', { id }),
    findUser: (query: string) => send<{ user: User }>('admin', { operation: { kind: 'find', query } }),
    banUser: (draft: BanDraft) => admin({ kind: 'ban', ...draft }),
    unbanUser: (target: string) => admin({ kind: 'unban', target }),
    setBotPowered: (enabled: boolean) => admin({ kind: 'power', enabled }),
  }
}
export type Api = ReturnType<typeof createApi>
