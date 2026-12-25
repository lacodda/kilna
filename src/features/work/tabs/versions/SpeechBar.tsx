import { useEffect, useEffectEvent, useMemo, useState, type ReactNode } from 'react'
import { useQuery } from '@tanstack/react-query'
import { useTranslation } from 'react-i18next'
import { ChevronLeft, ChevronRight, Pause, Play, X } from 'lucide-react'
import { queries } from '@/lib/query/queries'
import { fromSpace, isString, keepInSpace } from '@/lib/spaceStore'
import { languageOf, spokenLines, voicesFor } from '@/lib/speech'
import { say } from '@/lib/toast'
import { Select } from '@/components/AppSelect'
import { Button } from '@/components/ui/button'
import { useReadAloud, useVoices } from '@/features/work/tabs/versions/useReadAloud'

const RATES = ['0.75', '1', '1.25', '1.5']
/** One of them, of whatever the space kept. */
const isRate = (value: unknown): value is string => isString(value) && RATES.includes(value)

interface Props {
  text: string
  markdown: boolean
  /** Whether it is sung: said the way the public reads it, without the marks
   *  of the stresses. */
  sung: boolean
  /** Its lines nobody sings, as the check counts them: how an instrumental is
   *  played is not read out. */
  unsung?: readonly number[]
  /** The line of the text to begin with, from 0. */
  from: number
  /** The line being said, as it moves. */
  onLine: (line: number | null) => void
  onClose: () => void
}

/**
 * A text read aloud (v1.38): the foot of its pane while a voice of the system
 * says it, line after line. A line the ear stumbles on is one the eye went
 * past ten times.
 */
export function SpeechBar(props: Props) {
  const { t } = useTranslation()
  const { text, sung, onClose } = props
  const clean = useQuery({ ...queries.cleanText(text), enabled: sung })
  // Which voice, kept for the language: a Russian one cannot read English.
  const language = languageOf(text, 'en')
  const voices = useVoices()
  const able = voicesFor(voices, language)

  if (sung && clean.data === undefined && !clean.isError) return null
  if (able.length === 0) {
    return (
      <Foot>
        <span className="text-dim">
          {t(`speech.noVoice.${language === 'ru' ? 'ru' : 'other'}`)}
        </span>
        <Button
          variant="icon"
          size="icon-sm"
          className="ml-auto"
          title={t('speech.stop')}
          aria-label={t('speech.stop')}
          onClick={onClose}
        >
          <X aria-hidden />
        </Button>
      </Foot>
    )
  }
  return <Reader {...props} said={clean.data ?? text} language={language} voices={able} />
}

function Foot({ children }: { children: ReactNode }) {
  const { t } = useTranslation()
  return (
    <div
      role="group"
      aria-label={t('speech.title')}
      className="flex shrink-0 flex-wrap items-center gap-1.5 border-t border-line px-3 py-2 text-xs"
    >
      {children}
    </div>
  )
}

function Reader({
  markdown,
  unsung,
  from,
  onLine,
  onClose,
  said,
  language,
  voices,
}: Props & {
  said: string
  language: string
  voices: readonly SpeechSynthesisVoice[]
}) {
  const { t } = useTranslation()
  const [name, setName] = useState(() => fromSpace(`speech.voice.${language}`, isString))
  const [rate, setRate] = useState(() => fromSpace('speech.rate', isRate) ?? '1')
  const voice = voices.find((one) => one.name === name) ?? voices[0]
  const lines = useMemo(
    () => spokenLines(said, markdown).filter((one) => unsung?.includes(one.line) !== true),
    [said, markdown, unsung],
  )
  const reading = useReadAloud({
    lines,
    from: Math.max(
      0,
      lines.findIndex((one) => one.line >= from),
    ),
    voice,
    rate: Number(rate),
    onFailed: (cause) => say.failedTo(t('speech.failed'), cause),
  })
  const line = lines[reading.at]?.line ?? null
  const tell = useEffectEvent(onLine)
  useEffect(() => tell(line), [line])

  return (
    <Foot>
      <Button
        variant="icon"
        size="icon-sm"
        title={t('speech.previous')}
        aria-label={t('speech.previous')}
        disabled={reading.at === 0}
        onClick={() => reading.go(reading.at - 1)}
      >
        <ChevronLeft aria-hidden />
      </Button>
      <Button
        variant="primary"
        size="icon-sm"
        title={reading.playing ? t('speech.pause') : t('speech.play')}
        aria-label={reading.playing ? t('speech.pause') : t('speech.play')}
        disabled={lines.length === 0}
        onClick={reading.playing ? reading.pause : reading.play}
      >
        {reading.playing ? <Pause aria-hidden /> : <Play aria-hidden />}
      </Button>
      <Button
        variant="icon"
        size="icon-sm"
        title={t('speech.next')}
        aria-label={t('speech.next')}
        disabled={reading.at >= lines.length - 1}
        onClick={() => reading.go(reading.at + 1)}
      >
        <ChevronRight aria-hidden />
      </Button>
      <span className="text-dim tabular-nums">
        {lines.length === 0
          ? t('speech.nothing')
          : t('speech.line', { line: reading.at + 1, count: lines.length })}
      </span>
      <span className="ml-auto flex items-center gap-1.5">
        <Select
          aria-label={t('speech.voice')}
          className="w-44 @max-xl:w-28"
          value={voice?.name ?? ''}
          options={voices.map((one) => ({ value: one.name, label: shortName(one.name) }))}
          onChange={(next) => {
            setName(next)
            keepInSpace(`speech.voice.${language}`, next)
          }}
        />
        <Select
          aria-label={t('speech.rate')}
          className="w-20"
          value={rate}
          options={RATES.map((one) => ({ value: one, label: `${one}×` }))}
          onChange={(next) => {
            setRate(next)
            keepInSpace('speech.rate', next)
          }}
        />
        <Button
          variant="icon"
          size="icon-sm"
          title={t('speech.stop')}
          aria-label={t('speech.stop')}
          onClick={onClose}
        >
          <X aria-hidden />
        </Button>
      </span>
    </Foot>
  )
}

/** `Microsoft Irina Desktop - Russian` is Irina. */
function shortName(name: string): string {
  return name
    .replace(/^Microsoft\s+/, '')
    .replace(/\s+Desktop\b/, '')
    .replace(/\s+-\s+.*$/, '')
}
