import { invoke } from '@tauri-apps/api/core'
import type { ProfileRegistry, RegistryProfile, SpaceType } from '@/lib/api/types'

// Profiles other people made, from a registry (v1.40, ADR 0213). Nothing is
// asked of the network until one of these is called.

export const profileRegistry = () => invoke<ProfileRegistry>('profile_registry')
/** Read another registry from here on; an empty address is kilna's own. */
export const setProfileRegistry = (address: string) =>
  invoke<null>('set_profile_registry', { address })
/** One profile, read whole, with what it says otherwise than its base. */
export const registryProfile = (id: string) => invoke<RegistryProfile>('registry_profile', { id })
/** Keep it as a type of this machine, or bring the type it was taken as up to
 *  this version. */
export const takeRegistryProfile = (id: string, language: string) =>
  invoke<SpaceType>('take_registry_profile', { id, language })
