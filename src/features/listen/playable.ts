import type { QueryClient } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import type { Track } from '@/lib/player'
import { soundsOf } from '@/features/work/player'

const LABELS = { top: '', media: '' }

/** What a work is played by now: the file that was chosen while it is there,
 *  the file the work is finished as, its newest sound, its newest clip.
 *  Undefined for a work with nothing to play. */
export async function playableOf(
  client: QueryClient,
  { workId, file }: { workId: string; file?: string },
): Promise<Track | undefined> {
  const [files, cloud] = await Promise.all([
    client.fetchQuery(queries.files(workId)),
    client.fetchQuery(queries.workCloud(workId)),
  ])
  const finished = files.files.find((one) => one.roles.includes('finished'))?.path
  const all = [...soundsOf(files, LABELS, cloud), ...soundsOf(files, LABELS, cloud, 'clip')]
  return all.find((one) => one.name === file) ?? all.find((one) => one.path === finished) ?? all[0]
}
