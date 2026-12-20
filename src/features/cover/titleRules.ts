import type { TFunction } from 'i18next'
import type { CoverCut, CoverTitleRules } from '@/lib/api/types'

const SIDES: (keyof CoverCut)[] = ['top', 'bottom', 'left', 'right']

/**
 * A shape's title rules in a few words (v0.255): the band, the lines, how
 * they run, the smallest letters, what is cut off - each part only when it
 * says something. Empty when the title stands where the frame puts it and
 * nothing else is said.
 */
export function titleRulesWords(rules: CoverTitleRules, t: TFunction): string[] {
  const words: string[] = []
  if (rules.band !== undefined && rules.band !== 'frame') {
    words.push(t('cover.titleRules.band', { band: t(`editor.coverTitleBands.${rules.band}`) }))
  }
  if (rules.lines !== undefined) words.push(t('cover.titleRules.lines', { count: rules.lines }))
  if (rules.align !== undefined) {
    words.push(t('cover.titleRules.align', { align: t(`editor.coverTitleAligns.${rules.align}`) }))
  }
  if (rules.smallest !== undefined) {
    words.push(t('cover.titleRules.smallest', { percent: rules.smallest }))
  }
  const cut = rules.cut
  if (cut !== undefined) {
    const sides = SIDES.filter((side) => cut[side] > 0).map((side) =>
      t('cover.titleRules.side', {
        side: t(`editor.coverTitleSides.${side}`),
        percent: cut[side],
      }),
    )
    if (sides.length > 0) words.push(t('cover.titleRules.cut', { sides: sides.join(', ') }))
  }
  return words
}
