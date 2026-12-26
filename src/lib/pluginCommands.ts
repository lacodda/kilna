import type { PluginTarget } from '@/lib/api/plugins'
import type { Plugin, PluginCommand } from '@/lib/api/types'
import { inLanguage } from '@/lib/pluginWords'

/** A command a plugin offers at some place, in the window's words. */
export interface Offer {
  /** One of a kind among every plugin's commands. */
  id: string
  plugin: Plugin
  command: PluginCommand
  label: string
  description: string | undefined
}

/** What the plugins that can run and are left on offer at `target`. */
export function offersAt(
  plugins: readonly Plugin[],
  target: PluginTarget,
  language: string,
): Offer[] {
  return plugins.flatMap((plugin) =>
    plugin.usable && plugin.enabled && plugin.manifest !== null
      ? plugin.manifest.commands
          .filter((command) => command.target === target)
          .map((command) => ({
            id: `${plugin.executable}:${command.key}`,
            plugin,
            command,
            label: inLanguage(language, command.label, command.labels),
            description:
              command.description === null
                ? undefined
                : inLanguage(language, command.description, command.descriptions),
          }))
      : [],
  )
}
