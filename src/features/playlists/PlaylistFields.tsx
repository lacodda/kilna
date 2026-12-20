import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useQuery } from '@tanstack/react-query'
import { ExternalLink } from 'lucide-react'
import type { Playlist, PlaylistPatch } from '@/lib/api/types'
import { isWebLink, openExternal } from '@/lib/link'
import { queries } from '@/lib/query/queries'
import { Button } from '@/components/ui/button'
import { FieldGroup } from '@/components/ui/field'
import { useFieldDraft, type CommitAnswer } from '@/components/ui/field-draft'
import { Input } from '@/components/ui/input'
import { TagInput } from '@/components/ui/tag-input'
import { Textarea } from '@/components/ui/textarea'
import { SuggestField } from '@/components/SuggestField'
import { SeasonField } from './SeasonField'

/** A text as it is stored: nothing for a box left empty. */
const kept = (text: string | null) => {
  const said = (text ?? '').trim()
  return said === '' ? null : said
}

/**
 * What a playlist says of itself: the topic it is listed under, when it is in
 * season, its page, what goes in it and the text it stands under. Each is
 * kept on leaving it.
 */
export function PlaylistFields({
  playlist,
  onEdit,
}: {
  playlist: Playlist
  /** The save, for a field to wait on: a failed one keeps what was typed. */
  onEdit: (patch: PlaylistPatch) => Promise<unknown>
}) {
  const { t } = useTranslation()
  const save = (patch: PlaylistPatch): CommitAnswer => onEdit(patch).then(() => {})
  // A choice keeps no typed words to hold: its failure is the toast's to say.
  const choose = (patch: PlaylistPatch) => {
    onEdit(patch).catch(() => undefined)
  }
  return (
    // Two across at most, so the releases below start on the same screen.
    <div className="grid grid-cols-[repeat(auto-fit,minmax(max(14rem,40%),1fr))] gap-x-3 gap-y-2.5">
      <TopicField
        key={playlist.topic}
        topic={playlist.topic}
        onCommit={(topic) => choose({ topic })}
      />
      <PageField url={playlist.url} onCommit={(url) => save({ url })} />
      {playlist.kind === 'season' && (
        <div className="col-span-full">
          <SeasonField season={playlist.season} onChange={(season) => choose({ season })} />
        </div>
      )}
      <Paragraph
        label={t('playlists.rule')}
        placeholder={t('playlists.ruleHelp')}
        value={playlist.rule}
        onCommit={(rule) => save({ rule })}
      />
      <Paragraph
        label={t('playlists.description')}
        placeholder={t('playlists.descriptionHelp')}
        value={playlist.description}
        onCommit={(description) => save({ description })}
      />
      <FieldGroup label={t('playlists.hashtags')} className="col-span-full">
        <TagInput
          aria-label={t('playlists.hashtags')}
          value={playlist.hashtags}
          onValueChange={(hashtags) => choose({ hashtags })}
          removeLabel={(tag) => t('playlists.removeHashtag', { tag })}
          placeholder={playlist.hashtags.length === 0 ? t('playlists.hashtagsNone') : undefined}
        />
      </FieldGroup>
    </div>
  )
}

/** The playlist's page on the platform, and the way to it. */
function PageField({
  url,
  onCommit,
}: {
  url: string | null
  onCommit: (url: string | null) => CommitAnswer
}) {
  const { t } = useTranslation()
  const draft = useFieldDraft(url ?? '', (text) => onCommit(kept(text)))
  return (
    <FieldGroup label={t('playlists.url')}>
      <div className="flex items-center gap-1">
        <Input
          {...draft}
          aria-label={t('playlists.url')}
          placeholder={t('playlists.urlNone')}
          className="min-w-0 flex-1"
        />
        {url !== null && isWebLink(url) && (
          <Button
            variant="icon"
            size="icon-sm"
            title={t('playlists.openPage')}
            aria-label={t('playlists.openPage')}
            onClick={() => void openExternal(url)}
          >
            <ExternalLink aria-hidden />
          </Button>
        )}
      </div>
    </FieldGroup>
  )
}

/** The topic, with the ones the other playlists have offered as it is typed. */
function TopicField({
  topic,
  onCommit,
}: {
  topic: string | null
  onCommit: (topic: string | null) => void
}) {
  const { t } = useTranslation()
  const playlists = useQuery(queries.playlists())
  const [text, setText] = useState(topic ?? '')
  const known = [
    ...new Set((playlists.data ?? []).flatMap((one) => (one.topic === null ? [] : [one.topic]))),
  ]
  return (
    <FieldGroup label={t('playlists.topic')}>
      <SuggestField
        label={t('playlists.topic')}
        value={text}
        known={known}
        placeholder={t('playlists.topicNone')}
        onChange={setText}
        onCommit={() => {
          if (kept(text) !== topic) onCommit(kept(text))
        }}
      />
    </FieldGroup>
  )
}

/** A text of several lines, kept on leaving it. */
function Paragraph({
  label,
  placeholder,
  value,
  onCommit,
}: {
  label: string
  /** What the text is for, where nothing is written yet. */
  placeholder: string
  value: string | null
  onCommit: (text: string | null) => CommitAnswer
}) {
  const draft = useFieldDraft(value ?? '', (text) => onCommit(kept(text)), { multiline: true })
  return (
    <FieldGroup label={label}>
      <Textarea
        aria-label={label}
        placeholder={placeholder}
        autoResize
        maxRows={8}
        rows={2}
        {...draft}
      />
    </FieldGroup>
  )
}
