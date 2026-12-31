import * as m from 'motion/react-m'
import { t } from '@/lib/i18n'
import { LazyMotion, domMax, useReducedMotion, useDragControls } from 'motion/react'
import { spring, rubberBand } from './motion'
import * as Dialog from '@radix-ui/react-dialog'
import { useRef, type ReactNode } from 'react'
import { Icon } from './controls'
import { useSession } from '@/hooks/session'
export function SheetFrame({
  title,
  children,
  art,
}: {
  title: string
  children: ReactNode
  art?: ReactNode
}) {
  const { close, notice } = useSession()
  const reduce = useReducedMotion()
  const drag = useDragControls()
  const trigger = useRef<Element | null>(null)
  return (
    <LazyMotion features={domMax}>
      <Dialog.Root
        open
        onOpenChange={(value) => {
          if (!value) close()
        }}
      >
        <Dialog.Portal>
          <Dialog.Overlay asChild>
            <m.div
              className="veil"
              initial={{ opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={{ opacity: 0 }}
              transition={reduce ? { duration: 0 } : spring}
            />
          </Dialog.Overlay>
          <Dialog.Content
            asChild
            aria-describedby={undefined}
            className="sheet glass strong"
            onOpenAutoFocus={(event) => {
              trigger.current = document.activeElement
              event.preventDefault()
              document.querySelector<HTMLElement>('.sheet')?.focus({ preventScroll: true })
            }}
            onCloseAutoFocus={(event) => {
              event.preventDefault()
              if (trigger.current instanceof HTMLElement) trigger.current.focus({ preventScroll: true })
            }}
          >
            <m.div
              drag="y"
              dragControls={drag}
              dragListener={false}
              dragConstraints={{ top: 0, bottom: 0 }}
              dragElastic={{ top: 0, bottom: 0.85 }}
              dragMomentum={false}
              dragTransition={rubberBand}
              onDragEnd={(_, info) => {
                if (info.offset.y > 108 || (info.offset.y > 16 && info.velocity.y > 520)) close()
              }}
              initial={reduce ? false : { y: '100%' }}
              animate={{ y: 0 }}
              exit={reduce ? {} : { y: '100%' }}
              transition={reduce ? { duration: 0 } : spring}
            >
              <div
                className="sheet-head"
                onPointerDown={(e) => {
                  if (!(e.target as Element).closest('button')) drag.start(e)
                }}
              >
                {art}
                <Dialog.Title className={notice ? 'sr-only' : undefined}>{title}</Dialog.Title>
                {notice && (
                  <span role="status" data-warning={notice.warning}>
                    {notice.message}
                  </span>
                )}
                <Dialog.Close className="icon-btn" aria-label={t('close')}>
                  <Icon name="close" size={28} />
                </Dialog.Close>
              </div>
              <div className="sheet-body">{children}</div>
            </m.div>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </LazyMotion>
  )
}
export function ErrorLine({ error }: { error: string }) {
  return error ? (
    <p role="alert" className="error">
      {error}
    </p>
  ) : null
}
