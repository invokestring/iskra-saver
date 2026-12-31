import { t } from '@/lib/i18n'
import { createContext, useContext, useState, useEffect } from 'react'
import type { Api } from '@/lib/api'
import { ApiError } from '@/lib/api-error'
import { confirmClosing, haptic } from '@/lib/telegram'
import type { Overview, Entry } from '@/types/model'
export type Tab = 'home' | 'journal' | 'modules' | 'admin' | 'settings'
export type Sheet =
  | 'timer'
  | 'responder'
  | 'cards'
  | 'help'
  | 'tour'
  | 'guide'
  | 'commands'
  | 'account'
  | 'bans'
  | 'user'
  | 'power'
  | Entry
export type Session = {
  language: string
  data: Overview
  api: Api
  open: (sheet: Sheet) => void
  close: () => void
  go: (tab: Tab | 'bot') => void
  merge: (patch: Partial<Overview>) => void
  notice: { message: string; warning: boolean } | null
  toast: (message: string, warning?: boolean) => void
}
export const Context = createContext<Session | null>(null)
export function useSession() {
  const session = useContext(Context)
  if (!session) throw new Error(t('missingSession'))
  return session
}
export function useRequest() {
  const { merge, toast } = useSession()
  const [pending, setPending] = useState(false)
  const [error, setError] = useState('')
  async function run<T>(action: () => Promise<T>, done: (value: T) => void) {
    if (pending) return
    setPending(true)
    setError('')
    try {
      done(await action())
    } catch (reason) {
      setError(reason instanceof ApiError ? reason.message : t('requestFailed'))
      haptic('error')
    } finally {
      setPending(false)
    }
  }
  function save(action: () => Promise<Partial<Overview>>, message: string, done?: () => void) {
    return run(action, (patch) => {
      merge(patch)
      toast(message)
      done?.()
    })
  }
  return { run, save, pending, error, setError }
}
export function useDraft(dirty: boolean) {
  useEffect(() => {
    if (dirty) return confirmClosing()
  }, [dirty])
}
export function useCopy() {
  const { toast } = useSession()
  return async (text: string) => {
    try {
      await navigator.clipboard.writeText(text)
      toast(t('copied'))
    } catch {
      toast(t('copyFailed'), true)
    }
  }
}
