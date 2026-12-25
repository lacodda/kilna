import { useLayoutEffect, useRef } from 'react'
import { useTranslation } from 'react-i18next'
import { ProductMark } from '@/components/ui/product-mark'
import { Splash as SplashScreen } from '@/components/ui/splash'
import { takeOverSplash } from '@/lib/splash'

/**
 * What the window shows while the workspace is being opened.
 *
 * The same picture `index.html` painted before React started, every line of it
 * at the same place and size (v1.37), so that nothing jumps when this one takes
 * over. The painted one is taken down here, before the first frame with this
 * one in it, because from this moment the page is the one drawing.
 *
 * The mark is dowel's ProductMark, at the level 56 pixels call for; the static
 * splash writes out the same master (`dowel-ui/marks`, kilna's M), so the two
 * are one picture.
 */
export function Splash() {
  const { t } = useTranslation()

  const box = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => takeOverSplash(box.current), [])

  return (
    <div ref={box} className="contents">
      <SplashScreen
        mark={<ProductMark product="kilna" size={56} />}
        name={t('app.name')}
        tagline={t('app.tagline')}
        version={`v${__APP_VERSION__}`}
        status={t('splash.opening')}
        tip={t('splash.tip')}
      />
    </div>
  )
}
