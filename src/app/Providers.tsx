import { useEffect, useRef, type ReactNode } from 'react'
import { QueryClientProvider, useQueryClient, type QueryClient } from '@tanstack/react-query'
import { CSPProvider } from '@base-ui/react/csp-provider'
import { LocaleProvider } from 'dowel-ui'
import { Toaster } from '@/app/Toaster'
import { useLanguage } from '@/lib/language'
import { keys } from '@/lib/query/keys'
import { RunEventsBridge } from '@/lib/runEvents'

/*
 * The interface's language, handed to every dowel component that formats a
 * date, a month or a number - not the machine's. A Russian interface on an
 * en-US machine once drew the date picker's weeks from Sunday while the big
 * month grid beside it drew them from Monday, and two calendars on one screen
 * disagreeing about the week reads as a bug in the data. Left alone the
 * components read `<html lang>`, which follows the interface too, but only as
 * a value read during some render; the provider re-renders with the language,
 * so a month already on screen changes with the rest of the window.
 */
function AppLocale({ children }: { children: ReactNode }) {
  const { resolved } = useLanguage()
  usePluginsIn(resolved)
  return <LocaleProvider locale={resolved}>{children}</LocaleProvider>
}

/**
 * Ask the plugins what they are again once the window speaks another language
 * (v1.40, ADR 0216): each says itself in the one it is asked in. The backend
 * was told of it by then (`lib/language`).
 */
function usePluginsIn(language: string) {
  const client = useQueryClient()
  const asked = useRef(language)
  useEffect(() => {
    if (asked.current === language) return
    asked.current = language
    void client.invalidateQueries({ queryKey: keys.plugins })
  }, [client, language])
}

/**
 * Everything the app is rendered inside, apart from the router.
 *
 * One component rather than a nesting written out in `main.tsx`, because the
 * tests render the app too: a provider added here reaches both, and a test
 * cannot pass against a tree the window does not have. The router is left to
 * the caller - the window follows its address bar, a test starts at a path.
 */
export function Providers({ client, children }: { client: QueryClient; children: ReactNode }) {
  return (
    // Base UI makes no `<style>` of its own: the window's CSP refuses one made
    // at run time, and the rule it would hold is in dowel's theme.
    <CSPProvider disableStyleElements>
      <QueryClientProvider client={client}>
        {/* The assistant's runs are heard once, here, for every screen. */}
        <RunEventsBridge>
          <AppLocale>
            {/* Wraps the app rather than sitting beside it: a toast raised
                from anywhere inside has to reach the same provider. */}
            <Toaster>{children}</Toaster>
          </AppLocale>
        </RunEventsBridge>
      </QueryClientProvider>
    </CSPProvider>
  )
}
