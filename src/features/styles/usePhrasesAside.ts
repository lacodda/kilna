import { useTranslation } from 'react-i18next'
import { bringPhrasesBack, setPhrasesAside } from '@/lib/api/styles'
import { refresh } from '@/lib/query/refresh'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { say } from '@/lib/toast'

/**
 * "Not for the dictionary" (v0.241): tags the texts say that are no phrase to
 * keep, set aside so no text calls them unknown - and brought back, from the
 * toast that says it or from the list of what is set aside.
 */
export function usePhrasesAside(composition: string) {
  const { t } = useTranslation()
  const back = useAppMutation({
    mutationFn: (phrases: string[]) => bringPhrasesBack(composition, phrases),
    failure: 'phrases.asideFailed',
    refresh: refresh.style,
    onSuccess: (_, phrases) => say.ok(t('phrases.cameBack', { count: phrases.length })),
  })
  const aside = useAppMutation({
    mutationFn: (phrases: string[]) => setPhrasesAside(composition, phrases),
    failure: 'phrases.asideFailed',
    refresh: refresh.style,
    onSuccess: (_, phrases) => {
      const said =
        phrases.length === 1
          ? t('phrases.wentAside', { phrase: phrases[0] })
          : t('phrases.wentAsideN', { count: phrases.length })
      say.undoable(said, t('toast.undo'), () => back.mutate(phrases))
    },
  })
  return {
    setAside: aside.mutate,
    bringBack: back.mutate,
    pending: aside.isPending || back.isPending,
  }
}
