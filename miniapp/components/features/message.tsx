import { t } from '@/lib/i18n'
import { Field } from '@/components/ui/field'
import { Choices } from '@/components/ui/controls'
import type { LinkButton, Responder } from '@/types/model'
import { BUTTON_STYLES } from '@/lib/validation'

const replyButtonStyles = BUTTON_STYLES.filter((style) => style.key !== 'danger')

export function LinkEditor({ value, change }: { value: LinkButton; change: (value: LinkButton) => void }) {
  return (
    <div className="stack">
      <Field label={t('buttonText')} value={value.text} onChange={(text) => change({ ...value, text })} />
      <Field
        label={t('link')}
        inputMode="url"
        value={value.url}
        onChange={(url) => change({ ...value, url })}
      />
      <Choices
        label={t('buttonColor')}
        value={value.style}
        options={replyButtonStyles}
        onChange={(style) => change({ ...value, style })}
      />
    </div>
  )
}
export function Preview({ text, buttons, media }: Responder) {
  return (
    <div className="stack">
      <h3>{t('preview')}</h3>
      <div className="bubble">
        {media && <div className="muted">{media === 'photo' ? t('photo') : t('gif')}</div>}
        {text}
        {buttons.map((item, i) => (
          <div className="preview" data-style={item.style} key={i}>
            {item.text}
            <span className="block text-sm font-normal">{item.url}</span>
          </div>
        ))}
      </div>
    </div>
  )
}
