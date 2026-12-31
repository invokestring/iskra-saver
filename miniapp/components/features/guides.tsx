import * as m from 'motion/react-m'
import { Artwork } from '@/components/ui/artwork'
import bookArt from '@/components/art/book.webp'
import { useState } from 'react'
import { useReducedMotion } from 'motion/react'
import { t, type MessageKey } from '@/lib/i18n'
import { haptic } from '@/lib/telegram'
import { useSession } from '@/hooks/session'
import { Icon, Row } from '../ui/controls'
import { spring } from '../ui/motion'
import { SheetFrame } from '../ui/sheet'

const topics: [MessageKey, ...MessageKey[]][] = [
  ['browse', 'openJournal', 'filterJournal', 'openMedia'],
  ['reviewEdits', 'findVersion', 'compareVersions', 'copyVersion'],
  ['autoReply', 'writeReply', 'saveReply'],
  ['nameClock', 'chooseZone', 'saveClock'],
  ['alwaysOnline', 'connectAccount', 'startOnliner'],
  ['cards', 'openCards', 'scheduleCards'],
  ['stickerCleanup', 'checkDeletePermission', 'configureStickers'],
  ['commands', 'copyCommand', 'sendCommand'],
  ['adminTools', 'manageBans', 'startBroadcast'],
]
export function Help() {
  const { open, data } = useSession()
  const [current, setCurrent] = useState<MessageKey>()
  const reduce = useReducedMotion()
  return (
    <SheetFrame title={t('guides')} art={<Artwork src={bookArt} size={72} />}>
      <div>
        <Row title={t('howToConnectTheBot')} icon="bot" onClick={() => open('guide')} />
        <Row title={t('tour')} icon="tour" onClick={() => open('tour')} />
      </div>
      <div className="topics">
        {topics.map(([title, ...steps]) => {
          if (title === 'adminTools' && !(data.viewer.isAdmin && data.admin)) return null
          const expanded = current === title
          return (
            <m.div layout={reduce ? false : 'position'} transition={spring} className="topic" key={title}>
              <button
                type="button"
                aria-expanded={expanded}
                onClick={() => {
                  haptic()
                  setCurrent(expanded ? undefined : title)
                }}
              >
                {t(title)}
                <Icon name={expanded ? 'down' : 'right'} size={18} className="muted" />
              </button>
              {expanded && (
                <m.ol
                  initial={reduce ? false : { opacity: 0, y: -4 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={spring}
                >
                  {steps.map((step) => (
                    <li key={step}>{t(step)}</li>
                  ))}
                </m.ol>
              )}
            </m.div>
          )
        })}
      </div>
    </SheetFrame>
  )
}
