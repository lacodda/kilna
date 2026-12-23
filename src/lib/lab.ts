import type { ProfileConfig } from '@/lib/api/types'

/** The first kind of work whose works are experiments (v0.95). */
export const labKind = (config: ProfileConfig): string | undefined =>
  config.work_kinds.find((kind) => kind.lab != null)?.key

/** Whether the craft tries things out on a board. */
export const hasLab = (config: ProfileConfig): boolean => labKind(config) !== undefined
