import { invoke } from '@tauri-apps/api/core'
import type {
  Asset,
  ComposeRequest,
  ComposedText,
  FoundPhrase,
  NewStyleBrick,
  ComposedTask,
  PhraseAsked,
  PhraseTasks,
  ShippedStyle,
  StartedTask,
  StyleBrick,
  StyleBrickFilter,
  StyleBrickPatch,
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
/** A text written out of the dictionary: the picks in order, then the work's
 *  fields - the one writer the window and MCP share (v0.94). */
export const composeText = (request: ComposeRequest) =>
  invoke<ComposedText>('compose_text', { request })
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
/** What explaining phrases would send, without sending it. */
export const previewPhrasesTask = (composition: string, phrases: PhraseAsked[], action: string) =>
  invoke<ComposedTask>('preview_phrases_task', { composition, phrases, action })
