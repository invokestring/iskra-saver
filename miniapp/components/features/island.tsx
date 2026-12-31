import { t } from '@/lib/i18n'
import * as m from 'motion/react-m'
import { useReducedMotion } from 'motion/react'
import { memo } from 'react'
import { Icon } from '@/components/ui/controls'
import { controlSpring } from '@/components/ui/motion'
import { useSession, type Tab } from '@/hooks/session'

function preload(tab: Tab) {
  if (tab === 'modules') void import('./modules').catch(() => undefined)
  if (tab === 'admin') void import('./admin').catch(() => undefined)
}

export const Island = memo(function Island({ tab }: { tab: Tab }) {
  const { go, data } = useSession()
  const destinations = [
    ['home', t('home')],
    ['journal', t('journal')],
    ['modules', t('modules')],
    ['settings', t('settings')],
    ['admin', t('admin')],
  ] as const
  const tabs = destinations.slice(0, data.viewer.isAdmin && data.admin ? 5 : 4)
  const reduce = useReducedMotion()
  return (
    <nav
      className="dock glass regular"
      aria-label={t('navigation')}
      onKeyDown={(event) => {
        if (event.altKey || event.metaKey || event.ctrlKey) return
        const step = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0
        if (!step || !(event.target instanceof HTMLButtonElement)) return
        event.preventDefault()
        const buttons = Array.from(event.currentTarget.querySelectorAll('button'))
        buttons[(buttons.indexOf(event.target) + step + buttons.length) % buttons.length].focus()
      }}
    >
      <m.span
        aria-hidden
        className="indicator"
        initial={false}
        style={{ width: 'calc((100% - 2 * var(--dock-inset)) / ' + tabs.length + ')' }}
        animate={{ x: tabs.findIndex(([id]) => id === tab) * 100 + '%' }}
        transition={reduce ? { duration: 0 } : controlSpring}
      />
      {tabs.map(([id, title]) => (
        <button
          key={id}
          aria-current={id === tab ? 'page' : undefined}
          aria-label={title}
          type="button"
          onPointerEnter={() => preload(id)}
          onFocus={() => preload(id)}
          onClick={() => {
            go(id)
          }}
        >
          <Icon name={id} size={24} />
        </button>
      ))}
    </nav>
  )
})
