import { type FormEvent, useState } from 'react'
import { useTranslation } from 'react-i18next'
import { rewordIdea } from '@/lib/api/ideas'
import type { CoverIdea } from '@/lib/api/types'
import { keys } from '@/lib/query/keys'
import { useAppMutation } from '@/lib/query/useAppMutation'
import { Button } from '@/components/ui/button'
import { Field } from '@/components/ui/field'
import { Input } from '@/components/ui/input'
import { Textarea } from '@/components/ui/textarea'
import { Dialog } from '@/components/AppDialog'

/**
 * The words of an idea, edited where it lies on the board (v0.242): what it
 * is called, what sets it apart, what the cover says. Until then a word off
 * in a headline had to be lived with, or the idea taken into the constructor
 * to change it. What the idea is built from is the constructor's.
 */
export function RewordDialog({ idea, onClose }: { idea: CoverIdea; onClose: () => void }) {
  const { t } = useTranslation()
  const [headline, setHeadline] = useState(idea.headline)
  const [angle, setAngle] = useState(idea.angle)
  const [said, setSaid] = useState(idea.concept.idea)
  const save = useAppMutation({
    mutationFn: () => rewordIdea(idea.id, { headline, angle, idea: said }),
    failure: 'ideas.rewordFailed',
    refresh: [keys.coverBoard(idea.work_id)],
    onSuccess: onClose,
  })
  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (!save.isPending) save.mutate(undefined)
  }
  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      title={t('ideas.rewordTitle')}
      description={t('ideas.rewordHint')}
      footer={
        <Button type="submit" form="reword-idea" variant="primary" disabled={save.isPending}>
          {t('ideas.rewordSave')}
        </Button>
      }
    >
      <form id="reword-idea" onSubmit={submit} className="flex flex-col gap-3">
        <Field label={t('ideas.words.headline')}>
          <Input value={headline} onChange={(event) => setHeadline(event.target.value)} />
        </Field>
        <Field label={t('ideas.words.angle')}>
          <Input value={angle} onChange={(event) => setAngle(event.target.value)} />
        </Field>
        <Field label={t('ideas.words.idea')}>
          <Textarea
            rows={4}
            autoResize
            maxRows={12}
            value={said}
            onChange={(event) => setSaid(event.target.value)}
          />
        </Field>
      </form>
    </Dialog>
  )
}
