import { invoke } from '@tauri-apps/api/core'
import type {
  BaseChoice,
  DeletedEntry,
  EntryStanding,
  MethodEntity,
  Need,
  OfferRef,
  Profile,
  ProfileBase,
  ProfileConfig,
  PromptTemplate,
  QuestionPreview,
  ShippedOffer,
  SkillPreview,
  Client,
  TriggerFile,
  Workspace,
} from '@/lib/api/types'

// The workspace and its profiles: what is open, in which craft's words.

export const getWorkspace = () => invoke<Workspace>('get_workspace')
export const updateProfileConfig = (id: string, config: ProfileConfig) =>
  invoke<Profile>('update_profile_config', { id, config })
/** The shipped profile the space's stands on, whole (v1.40, ADR 0209). */
export const profileBase = (id: string) => invoke<ProfileBase | null>('profile_base', { id })
/** The profiles it could stand on, and what moving there does. */
export const profileBases = (id: string) => invoke<BaseChoice[]>('profile_bases', { id })
/** Stand it on a shipped profile by its key, or on a type by its id. */
export const changeProfileBase = (id: string, key: string, typeId: string | null) =>
  invoke<Profile>('change_profile_base', { id, key, typeId })
/** Whether works of a kind are reminded of a need (v0.268). */
export const setQuiet = (kind: string, need: Need, quiet: boolean) =>
  invoke<Profile>('set_quiet', { kind, need, quiet })
/** The versions kilna ships waiting beside the owner's entries (ADR 0087). */
export const shippedOffers = (id: string) => invoke<ShippedOffer[]>('shipped_offers', { id })
export const takeShipped = (id: string, offer: OfferRef) =>
  invoke<Profile>('take_shipped', { id, offer })
export const keepMine = (id: string, offers: OfferRef[]) =>
  invoke<null>('keep_mine', { id, offers })
/** The shipped entries the profile no longer has, to be brought back. */
export const shippedDeleted = (id: string) => invoke<DeletedEntry[]>('shipped_deleted', { id })
export const restoreShipped = (id: string, entry: OfferRef) =>
  invoke<Profile>('restore_shipped', { id, entry })
/** Where each shipped entry of one list stands, with what a reset puts back. */
export const shippedStanding = (id: string, collection: string) =>
  invoke<EntryStanding[]>('shipped_standing', { id, collection })
/** A skill as the assistant would be handed it, for a kind of work (FR-17):
 *  read from the profile's draft, so what is edited and not saved is in it. */
export const previewSkill = (config: ProfileConfig, kind: string, action: PromptTemplate) =>
  invoke<SkillPreview>('preview_skill', { config, kind, action })
/** What a question typed in the panel is answered with (v1.39), by the draft. */
export const previewQuestion = (config: ProfileConfig) =>
  invoke<QuestionPreview>('preview_question', { config })
/** The tools a skill's method may name: what the MCP server serves. */
export const methodEntities = () => invoke<MethodEntity[]>('method_entities')
/** The skills a file holds, to lay over the profile's draft. */
export const readSkillSet = (path: string) => invoke<PromptTemplate[]>('read_skill_set', { path })
/** The thin trigger each agent is given, and where it goes (FR-17). */
export const skillTriggers = () => invoke<TriggerFile[]>('skill_triggers')
export const installSkillTrigger = (client: Client, path: string | null, replace: boolean) =>
  invoke<string>('install_skill_trigger', { client, path, replace })
/** The command that registers this build with Claude Code as an MCP server. */
export const mcpRegistration = () => invoke<string>('mcp_registration')
