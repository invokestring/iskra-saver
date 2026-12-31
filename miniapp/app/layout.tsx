import { motionStyle } from '@/lib/motion'
import { t } from '@/lib/i18n'
import type { Metadata, Viewport } from 'next'
import localFont from 'next/font/local'
import './globals.css'

const onest = localFont({
  src: './fonts/onest.woff2',
  variable: '--font-onest',
  weight: '100 900',
  display: 'swap',
})

const title = t('iskraSaver')
const description = t('appDescription')
export const metadata: Metadata = {
  title,
  description,
  openGraph: { title, description, type: 'website' },
}

export const viewport: Viewport = {
  width: 'device-width',
  initialScale: 1,
  viewportFit: 'cover',
  interactiveWidget: 'resizes-content',
  themeColor: [
    { media: '(prefers-color-scheme: light)', color: '#f4f4f4' },
    { media: '(prefers-color-scheme: dark)', color: '#0a0a0a' },
  ],
}
export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html
      style={motionStyle as React.CSSProperties}
      className={onest.variable}
      suppressHydrationWarning
      lang="en"
    >
      <head>
        <script
          dangerouslySetInnerHTML={{
            __html: `(()=>{
          let dark=matchMedia('(prefers-color-scheme: dark)').matches
          try {
            const raw=new URLSearchParams(location.hash.slice(1)).get('tgWebAppThemeParams')
            const color=raw && JSON.parse(raw).bg_color
            if(/^#[a-f0-9]{6}$/i.test(color)){
              const rgb=parseInt(color.slice(1),16)
              dark=(rgb>>16)**2*.299+((rgb>>8)&255)**2*.587+(rgb&255)**2*.114<14400
            }
          }catch{}
          try{
            const saved=localStorage.getItem('iskra.theme')
            if(saved==='dark'||saved==='light')dark=saved==='dark'
          }catch{}
          document.documentElement.dataset.theme=dark?'dark':'light'
        })()`,
          }}
        />
      </head>
      <body>
        <noscript>
          <p className="empty">{t('javascriptRequired')}</p>
        </noscript>
        {children}
      </body>
    </html>
  )
}
