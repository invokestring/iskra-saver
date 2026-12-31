import { t } from '@/lib/i18n'
import { useClipboard } from '@heroui/use-clipboard'
import { useEffect } from 'react'
import { Button, Icon } from './controls'
import { haptic } from '@/lib/telegram'
export function CopyButton({
  text,
  label,
  primary = false,
}: {
  text: string
  label: string
  primary?: boolean
}) {
  const { copy, copied, error, reset } = useClipboard({ timeout: 1600 })
  useEffect(() => {
    if (copied || error) haptic(error ? 'error' : 'success')
  }, [copied, error])
  return (
    <div className="copy-control">
      <Button
        variant={primary ? 'primary' : 'secondary'}
        aria-label={label}
        onClick={() => {
          reset()
          copy(text)
        }}
      >
        <span key={String(copied)} className="result-icon">
          <Icon name={copied ? 'check' : 'copy'} size={20} />
        </span>
        <span aria-live="polite">{copied ? t('copied') : label}</span>
      </Button>
      {error && (
        <p role="alert" className="error">
          {t('clipboardHint')}
        </p>
      )}
    </div>
  )
}
