import type { ReactNode } from 'react'
import { t } from '@/lib/i18n'

export function Header({ title, brand, children }: { title: string; brand: boolean; children: ReactNode }) {
  return (
    <header className="nav app-header wrap" data-brand={brand || undefined}>
      <a className="skip-link" href="#top">
        {t('skipToContent')}
      </a>
      <h1>{title}</h1>
      <div className="header-actions">{children}</div>
    </header>
  )
}
