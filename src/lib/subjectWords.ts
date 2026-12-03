import type { CoverCrop, CoverLayout, CoverSubject } from '@/lib/api/types'

/*
 * The words of a built frame follow what the picture is of (v0.174, wish
 * 8043): until then every label said "the hero" - where the hero is, how
 * much of the hero shows, the title behind the head - over a cover of an
 * empty street or of a spyglass on a windowsill. The prompt has said a thing
 * by its own words since v0.115; the window now says it the same way.
 *
 * Each helper gives an i18n key. A person keeps the keys the window always
 * had; a thing and nobody have keys of their own.
 */

/** The words of the subject's place and size, written out whole: a key
 *  built at runtime is one the locale check cannot see asked for. */
const WHERE: Record<CoverSubject, string> = {
  person: 'cover.framing.where',
  object: 'cover.framing.whereThing',
  none: 'cover.framing.whereNobody',
}
const CROP: Record<CoverSubject, string> = {
  person: 'cover.framing.crop',
  object: 'cover.framing.cropThing',
  none: 'cover.framing.cropNobody',
}

/** "Where the hero is", "Where the thing is", "Where the eye lands". */
export function whereKey(subject: CoverSubject | undefined): string {
  return WHERE[subject ?? 'person']
}

/** The caption of the shot scale: how much of the subject shows. */
export function cropCaptionKey(subject: CoverSubject | undefined): string {
  return CROP[subject ?? 'person']
}

/** One stop of the shot scale: a person by the body, a thing by its parts. */
export function cropKey(crop: CoverCrop, subject: CoverSubject | undefined): string {
  return subject === 'object' || subject === 'none'
    ? `cover.cropThing.${crop}`
    : `cover.crop.${crop}`
}

/** A layout's name: only the masthead names a body part, the head. */
export function layoutKey(layout: CoverLayout, subject: CoverSubject | undefined): string {
  return layout === 'masthead' && (subject === 'object' || subject === 'none')
    ? 'cover.layoutThing.masthead'
    : `cover.layout.${layout}`
}
