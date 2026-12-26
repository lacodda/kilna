import { useMemo, useState } from 'react'
import { useNavigate, useParams, useSearchParams } from 'react-router'
import { useTranslation } from 'react-i18next'
import { useGrowingWindow } from '@/lib/useGrowingWindow'
import { useQuery } from '@tanstack/react-query'
import { Plus, TextSearch } from 'lucide-react'
import type { RegisterEntry, TermKind } from '@/lib/api/types'
import { queries } from '@/lib/query/queries'
import {
  FACETS,
  gatheredPath,
  gathersWords,
  inFacet,
  strictnessStatus,
  TERM_KINDS,
  type Facet,
} from '@/lib/register'
import { Button } from '@/components/ui/button'
import { Chip, ChipGroup } from '@/components/ui/chip'
import { EmptyState } from '@/components/ui/empty-state'
import { Input } from '@/components/ui/input'
import { RowButton } from '@/components/ui/list-row'
import { SkeletonList } from '@/components/ui/skeleton'
import { StatusDot } from '@/components/ui/status-dot'
import { Select } from '@/components/AppSelect'
import { Frame, ListDetail, Pane } from '@/components/ui/frame'
import { Loaded } from '@/components/Loaded'
import { GatheredDetail, GatheredLine, GatheredList } from '@/features/register/GatheredWords'
import { NewTermDialog } from '@/features/register/NewTermDialog'
import { TermDetail } from '@/features/register/TermDetail'
import { FromTextsDialog } from '@/features/words/FromTextsDialog'
import { useEntryState, useKeptScroll } from '@/lib/trail'
import { useProfile } from '@/lib/useProfile'

/**
 * The register of repeats (ADR 0044): what the works have spent, strictest
 * first, each term with how many works carry it now - and, since one word is
 * one record (ADR 0052), the same list read by its other facet: the words
 * sung their own way - and what the owner's sung texts already say about
 * singing, one button away.
 *
 * The count is the register's reason to be read by eye, so it stands at the
 * end of every row and the list can be ordered by it. It is read off the
 * works' current texts each time the list is asked for - nothing here stores
 * it - so a verse rewritten a minute ago is already counted.
 *
 * The open term is part of the address, so a term in a text's strip opens
 * here directly and back walks between terms.
 *
 * One facet is not of the terms at all: the words the register gathered by
 * itself (v1.38, ADR 0196), which stand here until the person says what each
 * one is. The open one is part of the address too, by its word: it has no id.
 */
export function RegisterView() {
  const { t } = useTranslation()
  const navigate = useNavigate()
  const { termId } = useParams()
  const terms = useQuery(queries.terms())

  // Kept on the entry of the history (v0.194), as every screen's filters.
  const said = useSearchParams()[0].get('gathered')
  const [kept, setKept] = useEntryState<Facet | 'gathered'>('register.facet', () =>
    said === null ? 'all' : 'gathered',
  )
  // A gathered word in the address is read among the gathered, whatever the
  // entry was left on.
  const facet = said === null ? kept : 'gathered'
  const [kind, setKind] = useEntryState<TermKind | ''>('register.kind', '')
  const [text, setText] = useEntryState('register.text', '')
  const scrolled = useKeptScroll('register')
  const [adding, setAdding] = useState(false)
  const [finding, setFinding] = useState(false)

  const all = useMemo(() => terms.data ?? [], [terms.data])
  const counts = useMemo(() => {
    const map = new Map<Facet, number>()
    for (const one of FACETS) map.set(one, all.filter((entry) => inFacet(entry, one)).length)
    return map
  }, [all])

  // Narrowed here: the register is one list the screen already holds, and a
  // hundred and fifty terms filter faster than a round trip.
  const rows = useMemo(() => {
    const needle = text.trim().toLowerCase()
    return all
      .filter(
        (entry) =>
          facet !== 'gathered' &&
          inFacet(entry, facet) &&
          (kind === '' || entry.kind === kind) &&
          (needle === '' || matches(entry, needle)),
      )
      .sort((a, b) => b.uses - a.uses || a.word.localeCompare(b.word))
  }, [all, facet, kind, text])
  // A long list is drawn a step at a time (v0.167), as the catalogue is: a
  // space with thousands of rows laid every one of them out before the first
  // could be read. The rest come as the list is scrolled toward them.
  const { shown, sentinel } = useGrowingWindow(rows.length, 'register')

  const gathered = useQuery(queries.gathered())
  const gathers = gathersWords(useProfile().config)
  const found = useMemo(() => {
    const needle = text.trim().toLowerCase()
    return (gathered.data?.words ?? []).filter((one) => one.word.includes(needle))
  }, [gathered.data, text])
  const word = gathered.data?.words.find((one) => one.word === said)
  // A word spoken of leaves the list, and the one after it is opened in its
  // place: the list is gone through, not returned to.
  const openNext = () => {
    const at = found.findIndex((one) => one.word === said)
    const next = found[at + 1] ?? found[at - 1]
    if (said !== null && next === undefined) setKept('gathered')
    void navigate(next === undefined ? '/register' : gatheredPath(next.word), { replace: true })
  }
  const choose = (next: Facet | 'gathered') => {
    setKept(next)
    if (said !== null) void navigate('/register')
  }

  const open = (id: string | null) => void navigate(id === null ? '/register' : `/register/${id}`)
  const selected = all.find((entry) => entry.id === termId)
  const filtered = facet !== 'all' || kind !== '' || text.trim() !== ''

  return (
    <Frame
      head={
        <>
          <ChipGroup
            aria-label={t('register.facet')}
            value={[facet]}
            onValueChange={(next) => choose((next[0] as Facet | 'gathered' | undefined) ?? 'all')}
          >
            {SCREEN_FACETS.map((one) => (
              <Chip
                key={one}
                value={one}
                count={one === 'gathered' ? (gathered.data?.words.length ?? 0) : counts.get(one)}
              >
                {t(`register.facets.${one}`)}
              </Chip>
            ))}
          </ChipGroup>
          {/* A gathered word is of no kind yet. */}
          {facet !== 'gathered' && (
            <Select
              value={kind}
              onChange={(next) => setKind(next as TermKind | '')}
              placeholder={t('register.anyKind')}
              options={TERM_KINDS.map((one) => ({
                value: one,
                label: t(`register.kinds.${one}`),
              }))}
              aria-label={t('register.kind')}
              className="w-44"
            />
          )}
          <Input
            value={text}
            onChange={(event) => setText(event.target.value)}
            placeholder={t('register.search')}
            aria-label={t('register.search')}
            className="w-56"
          />
          <Button
            size="icon-sm"
            variant="icon"
            className="ml-auto"
            title={t('words.fromTextsHint')}
            aria-label={t('words.fromTexts')}
            onClick={() => setFinding(true)}
          >
            <TextSearch aria-hidden />
          </Button>
          <Button variant="primary" onClick={() => setAdding(true)}>
            <Plus aria-hidden />
            {t('register.new')}
          </Button>
          {facet === 'gathered' && <GatheredLine gathering={gathered.data} />}
        </>
      }
    >
      {facet === 'gathered' ? (
        <ListDetail
          open={word !== undefined}
          list={
            <GatheredList
              gathering={gathered.data}
              rows={found}
              open={said}
              onOpen={(one) => void navigate(gatheredPath(one))}
            />
          }
          detail={
            word !== undefined ? (
              <GatheredDetail
                key={word.word}
                one={word}
                works={gathered.data?.works ?? 0}
                onSaid={openNext}
              />
            ) : gathered.isPending ? null : (
              <EmptyState
                className="flex-1"
                title={
                  // What is true of the whole list before what is of one word:
                  // a word is not gone while nothing is gathered at all.
                  !gathers || (gathered.data?.counted_at ?? null) === null
                    ? t(gathers ? 'register.gathered.uncounted' : 'register.gathered.offTitle')
                    : said !== null
                      ? t('register.gathered.settled', { word: said })
                      : found.length > 0
                        ? t('register.gathered.pick')
                        : t('register.gathered.nothing')
                }
                body={t('register.gathered.about')}
              />
            )
          }
        />
      ) : (
        <ListDetail
          open={selected !== undefined}
          list={
            <Pane label={t('nav.register')} bodyClassName="p-1.5" viewportRef={scrolled}>
              <Loaded
                query={terms}
                skeleton={<SkeletonList rows={6} />}
                isEmpty={() => rows.length === 0}
                emptyState={
                  <EmptyState
                    plain
                    variant={filtered ? 'filtered' : 'empty'}
                    title={filtered ? t('register.noMatches') : t('register.empty')}
                    className="p-2"
                  />
                }
                plain
              >
                {() => (
                  <ul className="flex flex-col gap-0.5">
                    {rows.slice(0, shown).map((entry) => (
                      <li key={entry.id}>
                        <RowButton
                          selected={entry.id === termId}
                          onClick={() => open(entry.id)}
                          start={
                            entry.strictness === null ? (
                              <StatusDot status="neutral" label={t('register.notSpent')} />
                            ) : (
                              <StatusDot
                                status={strictnessStatus(entry.strictness)}
                                label={t(`register.strictnesses.${entry.strictness}`)}
                              />
                            )
                          }
                          description={describe(entry, t)}
                          end={
                            <span
                              className="tabular-nums"
                              title={t('register.uses', { count: entry.uses })}
                            >
                              {entry.uses}
                            </span>
                          }
                        >
                          {entry.word}
                        </RowButton>
                      </li>
                    ))}
                    {shown < rows.length && <li ref={sentinel} aria-hidden className="h-8" />}
                  </ul>
                )}
              </Loaded>
            </Pane>
          }
          detail={
            selected !== undefined ? (
              <TermDetail
                key={selected.id}
                entry={selected}
                onGone={(openId) => open(openId ?? null)}
              />
            ) : termId !== undefined && !terms.isPending ? (
              <EmptyState
                title={t('register.gone')}
                body={t('register.goneBody')}
                className="flex-1"
              />
            ) : (
              <EmptyState
                className="flex-1"
                title={all.length === 0 ? t('register.empty') : t('register.pick')}
                body={all.length === 0 ? t('register.emptyBody') : undefined}
                action={
                  all.length === 0 ? (
                    <Button variant="primary" onClick={() => setAdding(true)}>
                      <Plus aria-hidden />
                      {t('register.new')}
                    </Button>
                  ) : undefined
                }
              />
            )
          }
        />
      )}
      <NewTermDialog open={adding} onOpenChange={setAdding} />
      {finding && <FromTextsDialog open onOpenChange={setFinding} />}
    </Frame>
  )
}

/** The facets in the order their chips stand: every term, the words gathered
 *  apart from them, and the terms by how they are kept. */
const SCREEN_FACETS: readonly (Facet | 'gathered')[] = [
  'all',
  'gathered',
  ...FACETS.filter((one) => one !== 'all'),
]

/** Whether a term is found by what was typed: its word, a form, its topic. */
function matches(entry: RegisterEntry, needle: string): boolean {
  return [entry.word, ...entry.forms, entry.topic ?? ''].some((one) =>
    one.toLowerCase().includes(needle),
  )
}

/** The line under a row: the kind, and the topic when there is one. */
function describe(entry: RegisterEntry, t: (key: string) => string): string {
  const kind = t(`register.kinds.${entry.kind}`)
  return entry.topic === null ? kind : `${kind} · ${entry.topic}`
}
