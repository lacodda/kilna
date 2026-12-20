import { invoke } from '@tauri-apps/api/core'
import i18n from '@/i18n'
import { today } from '@/lib/month'
import type {
  AvailabilityRead,
  FoundLinks,
  KeptLink,
  KeptLinks,
  NumbersRead,
  PinChoice,
  PinsRun,
  PublishPreview,
  Published,
  PublisherAccount,
  ReleaseClosed,
} from '@/lib/api/types'

// Releases put out through the plugin their door names (v0.224, ADR 0124).

/** What a release would be handed to its plugin as, or why it cannot go. */
export const releaseStep = (release: string, today: string) =>
  invoke<PublishPreview>('release_step', { release, today })

/** Put a release out through its door's plugin. `run` names the run, so its
 *  progress can be told from another's and it can be stopped. */
export const publishRelease = (release: string, today: string, run: string) =>
  invoke<Published>('publish_release', { release, today, run, language: i18n.language })

/** Which account the open space is signed in as on a plugin's platform. */
export const checkPublisher = (executable: string, run: string) =>
  invoke<PublisherAccount>('check_publisher', { executable, run, language: i18n.language })

/** Sign in to a plugin's platform for the open space: the plugin opens the
 *  platform's page in a browser and waits for the person. */
export const signInPublisher = (executable: string, run: string) =>
  invoke<PublisherAccount>('sign_in_publisher', { executable, run, language: i18n.language })

/** Find the open space's releases on a plugin's platform (v0.226): every
 *  release whose door names it is handed over, and nothing is kept. */
export const findLinks = (executable: string, today: string, run: string) =>
  invoke<FoundLinks>('find_links', { executable, today, run, language: i18n.language })

/** Keep the links the person ticked of what a plugin found, as one gesture
 *  one undo takes back. */
export const keepLinks = (executable: string, links: readonly KeptLink[]) =>
  invoke<KeptLinks>('keep_links', { executable, links })

/** Read the numbers of the open space's releases that are out through a
 *  plugin - of one release alone, when one is named - and keep them at once
 *  (v0.227, ADR 0126): a number is tied to its release by the release's own
 *  link, so nothing waits for the person. */
export const refreshNumbers = (executable: string, release: string | null, run: string) =>
  invoke<NumbersRead>('refresh_numbers', {
    executable,
    release,
    today: today(),
    run,
    language: i18n.language,
  })

/** Read who can see the open space's releases that are out through a plugin
 *  - one release alone, when one is named - and keep what changed (v0.249,
 *  ADR 0144). */
export const checkAvailability = (executable: string, release: string | null, run: string) =>
  invoke<AvailabilityRead>('check_availability', {
    executable,
    release,
    today: today(),
    run,
    language: i18n.language,
  })

/** Open a release on its platform, leave it to those who have its link, or
 *  close it: `closed` is null for open. kilna keeps how it stands after. */
export const changeAvailability = (
  executable: string,
  release: string,
  closed: Exclude<ReleaseClosed, 'deleted'> | null,
  reason: string | null,
  run: string,
) =>
  invoke<AvailabilityRead>('change_availability', {
    executable,
    release,
    closed,
    reason,
    today: today(),
    run,
    language: i18n.language,
  })

/** Look for the releases of the open space out through a plugin whose
 *  pinned comment is not up there as written (v0.229, ADR 0128). Nothing is
 *  written there; what the plugin keeps of the ones up already is kept. */
export const lookPins = (executable: string, run: string) =>
  invoke<PinsRun>('look_pins', { executable, today: today(), run, language: i18n.language })

/** Put up the pinned comments the person chose, and keep what the plugin
 *  keeps of each release as one gesture. */
export const putPins = (executable: string, chosen: readonly PinChoice[], run: string) =>
  invoke<PinsRun>('put_pins', {
    executable,
    today: today(),
    chosen,
    run,
    language: i18n.language,
  })
