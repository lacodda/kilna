import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type {
  CurrentSpace,
  DemoReport,
  NewSpace,
  Opened,
  ProfileConfig,
  Profile,
  ProfileDocument,
  Space,
  SpaceLook,
  SpaceType,
  TypeRenewal,
  WelcomeChoice,
} from '@/lib/api/types'
import type { Reason } from '@/lib/api/generated/Reason'

// Spaces (v0.109, ADR 0077): each a folder with a database of its own. The
// window has one open; opening another swaps the database without a restart.

export const listSpaces = () => invoke<Space[]>('list_spaces')
export const currentSpace = () => invoke<CurrentSpace>('current_space')
/** Make a space in kilna's own folder of spaces, or in the one given. */
export const createSpace = (space: NewSpace, folder: string | null = null) =>
  invoke<Space>('create_space', { space, folder })
export const openSpace = (id: string) => invoke<CurrentSpace>('open_space', { id })
export const renameSpace = (id: string, name: string) => invoke<Space>('rename_space', { id, name })
export const restyleSpace = (id: string, look: SpaceLook) =>
  invoke<Space>('restyle_space', { id, look })
export const trashSpace = (id: string) => invoke<void>('trash_space', { id })
export const restoreSpace = (id: string) => invoke<void>('restore_space', { id })
export const forgetSpace = (id: string) => invoke<void>('forget_space', { id })

// Types of space (v0.112, ADR 0079): a profile kept as what a new space is
// made of, and the profile as a document that travels in a file.

export const listSpaceTypes = () => invoke<SpaceType[]>('list_space_types')
/** Keep the open space's profile, as it is saved, as a type under a name. */
export const saveSpaceType = (name: string) => invoke<SpaceType>('save_space_type', { name })
/** Keep a document read from a file as a type. */
export const addSpaceType = (document: ProfileDocument) =>
  invoke<SpaceType>('add_space_type', { document })
export const renameSpaceType = (id: string, name: string) =>
  invoke<SpaceType>('rename_space_type', { id, name })
/** Let a type go; `restoreSpaceType` puts it back until the next start. */
export const deleteSpaceType = (id: string) => invoke<null>('delete_space_type', { id })
export const restoreSpaceType = (id: string) => invoke<SpaceType>('restore_space_type', { id })
// A type renewed from the open space, and followed (v1.40, ADR 0212).
/** What the open space has otherwise than a type, and what renewing the type
 *  is to the spaces made of it. */
export const spaceTypeRenewal = (id: string) => invoke<TypeRenewal>('space_type_renewal', { id })
export const renewSpaceType = (id: string, picked: string[], styles: boolean) =>
  invoke<SpaceType>('renew_space_type', { id, picked, styles })
/** Put a type back as it was before it was last renewed. */
export const takeBackSpaceType = (id: string) => invoke<SpaceType>('take_back_space_type', { id })
/** Whether the open space's profile goes on following its type. */
export const pinProfileType = (id: string, pinned: boolean) =>
  invoke<null>('pin_profile_type', { id, pinned })
/** Take what the type has and the space was told not to take. */
export const takeProfileType = () => invoke<Profile>('take_profile_type')
/** A type's document as the text of its file. */
export const spaceTypeDocument = (id: string) => invoke<string>('space_type_document', { id })
/** The open space's profile as the text of a file. */
export const profileDocument = () => invoke<string>('profile_document')
/** A profile document read from a file the person picked, checked whole. */
export const readProfileDocument = (path: string) =>
  invoke<ProfileDocument>('read_profile_document', { path })
/** What is wrong with a profile as the editor holds it, each problem a reason
 *  with its place. */
export const checkProfileConfig = (config: ProfileConfig) =>
  invoke<Reason[]>('check_profile_config', { config })

/** The link the first start was handed, once - `kilna://...` - or nothing. */
export const takeLaunchTarget = () => invoke<string | null>('take_launch_target')
/** Open what a link or a double-clicked `space.kilna` names: the space, and
 *  the screen in it the link points at. */
export const openTarget = (target: string) => invoke<Opened>('open_target', { target })

/** A link or a space's file handed to kilna while it is open. */
export const onOpenRequest = (handler: (target: string) => void): Promise<UnlistenFn> =>
  listen<string>('app:open', ({ payload }) => handler(payload))
/** Shape the first space of a new machine as the person chose (v0.129). */
export const welcomeSpace = (choice: WelcomeChoice) =>
  invoke<CurrentSpace>('welcome_space', { choice })
/** Fill the open space, while it holds no works, with the demo of its craft. */
export const seedDemo = (language: string) => invoke<DemoReport>('seed_demo', { language })
