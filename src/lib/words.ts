import type { NamedWork, ProposedWord, WordsPackage } from '@/lib/api/types'

/*
 * A package of words as the window reads it (ADR 0052): a phrase to keep, a
 * way of singing, a term for the register, one item per word.
 */

/** Every item of a words package, by the key an apply names it with. */
export function wordItems(pkg: WordsPackage): string[] {
  return pkg.words.map((_, index) => `word:${String(index)}`)
}

/** One link a package proposes: a word, and a work it is in. */
export interface ProposedLink {
  /** The key it is answered by: `word:0:work:1`. */
  item: string
  /** The key of its whole word, as an apply names it. */
  whole: string
  word: ProposedWord
  work: NamedWork
}

/**
 * The links of a package that proposes nothing else (v1.39): meanings with the
 * works they are in, whether the register names them already or not. Null for a
 * package that also changes a word, keeps a phrase or says how one is sung: that
 * one is read word by word.
 */
export function linksIn(pkg: WordsPackage): ProposedLink[] | null {
  const only = pkg.words.every(
    (word) =>
      (word.action ?? 'upsert') === 'upsert' &&
      (word.works ?? []).length > 0 &&
      word.phrase !== true &&
      (word.sung ?? []).length === 0 &&
      (word.changes ?? []).every((change) => change.field === 'works'),
  )
  if (!only || pkg.words.length === 0) return null
  return pkg.words.flatMap((word, index) =>
    (word.works ?? []).map((work, at) => ({
      item: `word:${String(index)}:work:${String(at)}`,
      whole: `word:${String(index)}`,
      word,
      work,
    })),
  )
}
