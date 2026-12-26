import { invoke } from '@tauri-apps/api/core'
import type {
  Asset,
  ChannelDna,
  FoundPhrase,
  LinePhrase,
  LineRequest,
  NewStyleBrick,
  ComposedTask,
  PhraseAsked,
  PhraseTasks,
  PhrasesPreview,
  ShippedStyle,
  StartedTask,
  StyleBrick,
  StyleBrickFilter,
  StyleBrickPatch,
  StyledWork,
  WrittenLine,
} from '@/lib/api/types'

// The style dictionary: bricks, their references, and the task that describes one.

export const listStyleBricks = (filter?: StyleBrickFilter) =>
  invoke<StyleBrick[]>('list_style_bricks', { filter })
export const styleBrickCounts = () => invoke<[string, number][]>('style_brick_counts')
export const styleBrickReferences = (id: string) =>
  invoke<Asset[]>('style_brick_references', { id })
export const createStyleBrick = (brick: NewStyleBrick) =>
  invoke<StyleBrick>('create_style_brick', { brick })
export const updateStyleBrick = (id: string, patch: StyleBrickPatch) =>
  invoke<StyleBrick>('update_style_brick', { id, patch })
/** Put a brick back the way its set or its pack has it; one edit, taken back by undo. */
export const restoreStyleBrick = (id: string) => invoke<StyleBrick>('restore_style_brick', { id })
/** What the set or the pack that gave a brick ships for it now; null for the owner's own. */
export const styleBrickShipped = (id: string) =>
  invoke<ShippedStyle | null>('style_brick_shipped', { id })
/** The captions the channel's card gives a dressing, by slot. */
export const styleSlotValues = () => invoke<Partial<Record<string, string[]>>>('style_slot_values')
// Returns the trash entry, which is what the undo on the toast restores.
export const deleteStyleBrick = (id: string) => invoke<string>('delete_style_brick', { id })
/** A reference pasted straight onto a brick, the way a frame is. */
export const pasteStyleReference = (id: string, bytes: number[], name: string) =>
  invoke<Asset>('paste_style_reference', { id, bytes, name })
/** Describe a brick from its references — the dictionary's own AI action. */
export const startStyleTask = (id: string, action: string) =>
  invoke<StartedTask>('start_style_task', { id, action })
/** What describing a brick would send, without sending it. */
export const previewStyleTask = (id: string, action: string) =>
  invoke<ComposedTask>('preview_style_task', { id, action })
/** The channel's house bricks, by id: house styles and house sound alike. */
export const houseStyles = () => invoke<string[]>('house_styles')
/** The phrases of a version of a composed role, in its order (v1.31). */
export const readStyleLine = (composition: string, versionId: string) =>
  invoke<LinePhrase[]>('read_style_line', { composition, versionId })
/** The phrases of a text that is no version's: a trial's (v1.32). */
export const readTextLine = (composition: string, text: string, workId: string) =>
  invoke<LinePhrase[]>('read_text_line', { composition, text, workId })
/** The works the composition writes a text for, each with the one it has. */
export const styledWorks = (composition: string) =>
  invoke<StyledWork[]>('styled_works', { composition })
/** A line of phrases written out, and what there is to say about it. */
export const writeStyleLine = (request: LineRequest) =>
  invoke<WrittenLine>('write_style_line', { request })
/** What the channel sounds like: the phrases of its works' main styles, and
 *  the ones taken out. */
export const channelDna = (composition: string) =>
  invoke<ChannelDna>('channel_dna', { composition })
export const takeOutOfDna = (composition: string, phrases: string[]) =>
  invoke<null>('take_out_of_dna', { composition, phrases })
export const bringBackToDna = (composition: string, phrases: string[]) =>
  invoke<null>('bring_back_to_dna', { composition, phrases })
/** Every phrase a composition's texts say that the dictionary lacks. */
export const phrasesFromTexts = (composition: string) =>
  invoke<FoundPhrase[]>('phrases_from_texts', { composition })
/** Tags that are not phrases for the dictionary: no text calls them unknown. */
export const setPhrasesAside = (composition: string, phrases: string[]) =>
  invoke<null>('set_phrases_aside', { composition, phrases })
/** Tags set aside, unknown again. */
export const bringPhrasesBack = (composition: string, phrases: string[]) =>
  invoke<null>('bring_phrases_back', { composition, phrases })
/** Explain phrases the dictionary lacks: the answer is bricks to keep. */
export const startPhrasesTask = (composition: string, phrases: PhraseAsked[], action: string) =>
  invoke<PhraseTasks>('start_phrases_task', { composition, phrases, action })
/** What explaining phrases would send, batch by batch, without sending it. */
export const previewPhrasesTask = (composition: string, phrases: PhraseAsked[], action: string) =>
  invoke<PhrasesPreview>('preview_phrases_task', { composition, phrases, action })
