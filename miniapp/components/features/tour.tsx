import * as m from 'motion/react-m'
import { Artwork } from '@/components/ui/artwork'
import editArt from '@/components/art/edit.webp'
import weekArt from '@/components/art/week.webp'
import botArt from '@/components/art/bot.webp'
import { useState } from 'react'
import { preload } from 'react-dom'
import { useReducedMotion, LazyMotion, domMax } from 'motion/react'
import * as Dialog from '@radix-ui/react-dialog'
import { t } from '@/lib/i18n'
import { haptic } from '@/lib/telegram'
import { useSession } from '@/hooks/session'
import { Button } from '../ui/controls'
import { spring } from '../ui/motion'

const slides = [
  [editArt, 'editTitle', 'editText'],
  [weekArt, 'weekTitle', 'weekText'],
  [botArt, 'botTitle', 'botText'],
] as const

export function Tour() {
  const { close } = useSession()
  const [index, select] = useState(0)
  const [direction, setDirection] = useState(1)
  const reduce = useReducedMotion()
  const [picture, title, description] = slides[index]
  const last = index === slides.length - 1
  if (!last) preload(slides[index + 1][0].src, { as: 'image', fetchPriority: 'low' })
  function move(next: number) {
    if (next < 0 || next >= slides.length || next === index) return
    haptic()
    setDirection(Math.sign(next - index))
    select(next)
  }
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
              initial={false}
              exit={{ opacity: 0 }}
              transition={reduce ? { duration: 0 } : spring}
            />
          </Dialog.Overlay>
          <Dialog.Content
            asChild
            aria-describedby={undefined}
            onOpenAutoFocus={(event) => {
              event.preventDefault()
              document.querySelector<HTMLElement>('.tour')?.focus({ preventScroll: true })
            }}
            onKeyDown={(e) => {
              if (e.key === 'ArrowRight') move(index + 1)
              if (e.key === 'ArrowLeft') move(index - 1)
            }}
          >
            <m.div
              className="tour glass strong"
              initial={reduce ? false : { opacity: 0, scale: 0.98 }}
              animate={{ opacity: 1, scale: 1 }}
              exit={{ opacity: 0, scale: 0.98 }}
              transition={reduce ? { duration: 0 } : spring}
            >
              <div className="section-head">
                <div className="brand" aria-label={t('iskraSaver')} role="img" />
                <Button variant="link" onClick={close}>
                  {t('skip')}
                </Button>
              </div>
              <m.div
                className="tour-card"
                key={index}
                drag="x"
                dragConstraints={{ left: 0, right: 0 }}
                dragElastic={0.35}
                dragMomentum={false}
                dragTransition={{ bounceStiffness: 380, bounceDamping: 39 }}
                onDragEnd={(_, info) => {
                  const { x } = info.offset
                  if (Math.abs(x) > 50 || (Math.abs(x) > 12 && Math.abs(info.velocity.x) > 420))
                    move(index - Math.sign(x))
                }}
                initial={reduce ? false : { opacity: 0, x: 32 * direction }}
                animate={{ opacity: 1, x: 0 }}
                transition={spring}
              >
                <div className="tour-art" aria-hidden>
                  <Artwork src={picture} size={192} eager />
                </div>
                <div aria-live="polite">
                  <Dialog.Title>{t(title)}</Dialog.Title>
                  <p>{t(description)}</p>
                </div>
              </m.div>
              <div className="dots">
                {slides.map(([key], i) => (
                  <button
                    key={key.src}
                    type="button"
                    aria-label={t('progress', { page: i + 1, total: slides.length })}
                    aria-current={index === i ? 'step' : undefined}
                    onClick={() => move(i)}
                  >
                    <span />
                  </button>
                ))}
              </div>
              <Button
                variant="primary"
                onClick={() => {
                  if (last) {
                    haptic('success')
                    close()
                  } else move(index + 1)
                }}
              >
                {last ? t('finishTour') : t('continue')}
              </Button>
            </m.div>
          </Dialog.Content>
        </Dialog.Portal>
      </Dialog.Root>
    </LazyMotion>
  )
}
