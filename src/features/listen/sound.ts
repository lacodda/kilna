import type { QueryClient } from '@tanstack/react-query'
import { queries } from '@/lib/query/queries'
import type { Track } from '@/lib/player'
import { soundsOf } from '@/features/work/player'

/** The sound a work is heard by now: the one that was chosen while it is
 *  there, the newest otherwise. Undefined for a work with nothing to play. */
export async function soundOf(
  client: QueryClient,
  { workId, file }: { workId: string; file?: string },
): Promise<Track | undefined> {
  const [files, cloud] = await Promise.all([
    client.fetchQuery(queries.files(workId)),
    client.fetchQuery(queries.workCloud(workId)),
  ])
  const sounds = soundsOf(files, { top: '', media: '' }, cloud)
  return sounds.find((one) => one.name === file) ?? sounds[0]
}
