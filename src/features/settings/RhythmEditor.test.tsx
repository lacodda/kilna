import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, within } from '@testing-library/react'
import type { Rhythm } from '@/lib/api/types'
import { Providers } from '@/app/Providers'
import { createQueryClient } from '@/lib/query/client'
import { RhythmEditor } from '@/features/settings/RhythmEditor'
import { mockBackend } from '@/test/backend'
import { answersFor, studio } from '@/test/workspace'
import en from '@/i18n/locales/en.json'

/*
 * The two windows of a planned slot (v0.169, FR-11): how early it reminds
 * and how near its day a booking closes it - set in the window, where until
 * now they were only in the profile's file.
 */

function mounted(rhythm: Rhythm | null) {
  const workspace = studio()
  mockBackend(answersFor(workspace))
  const config = { ...workspace.profile.config, rhythm }
  const onChange = vi.fn<(next: Rhythm | null) => void>()
  render(
    <Providers client={createQueryClient()}>
      <RhythmEditor config={config} onChange={onChange} />
    </Providers>,
  )
  return onChange
}

const RHYTHM: Rhythm = { every_days: 3, monthly: [] }

describe('the windows of a planned slot in the rhythm', () => {
  it('stand at a week until they are set, and are told as whole days', () => {
    const onChange = mounted(RHYTHM)
    const lead = screen.getByRole('textbox', { name: en.editor.rhythmPlanLead })
    const near = screen.getByRole('textbox', { name: en.editor.rhythmPlanWindow })
    expect(lead).toHaveValue('7')
    expect(near).toHaveValue('7')

    fireEvent.change(lead, { target: { value: '10' } })
    fireEvent.blur(lead)
    expect(onChange).toHaveBeenLastCalledWith({ ...RHYTHM, plan_lead_days: 10 })

    fireEvent.change(near, { target: { value: '3' } })
    fireEvent.blur(near)
    expect(onChange).toHaveBeenLastCalledWith({ ...RHYTHM, plan_match_window_days: 3 })
  })

  it('are not offered while the profile keeps no rhythm', () => {
    mounted(null)
    expect(screen.queryByRole('textbox', { name: en.editor.rhythmPlanLead })).toBeNull()
  })
})

/*
 * The usual hours (v0.182): a rule a row - a kind or any, days or every day,
 * and the hour - and two rules that would both answer for one release said
 * beside the second.
 */
describe('the usual hours of the rhythm', () => {
  it('adds a rule for the first kind with no hour of its own, and changes it in place', () => {
    const onChange = mounted(RHYTHM)
    const workspace = studio()
    const first = workspace.profile.config.work_kinds[0]!.key

    fireEvent.click(screen.getByRole('button', { name: en.editor.rhythmHourAdd }))
    expect(onChange).toHaveBeenLastCalledWith({
      ...RHYTHM,
      hours: [{ kind: first, time: '12:00' }],
    })
  })

  it('names days, takes an hour as typed, and drops the last rule to no rules at all', () => {
    const rule = { kind: 'song', time: '10:00' }
    const onChange = mounted({ ...RHYTHM, hours: [rule] })

    const days = screen.getByRole('group', { name: en.editor.rhythmHourDays })
    fireEvent.click(within(days).getByRole('button', { name: en.editor.weekday.sat }))
    expect(onChange).toHaveBeenLastCalledWith({ ...RHYTHM, hours: [{ ...rule, days: ['sat'] }] })

    const hour = screen.getByRole('textbox', { name: en.editor.rhythmHourTime })
    fireEvent.change(hour, { target: { value: '8' } })
    fireEvent.blur(hour)
    expect(onChange).toHaveBeenLastCalledWith({ ...RHYTHM, hours: [{ ...rule, time: '08:00' }] })

    fireEvent.click(screen.getByRole('button', { name: en.editor.rhythmHourRemove }))
    expect(onChange).toHaveBeenLastCalledWith({ ...RHYTHM, hours: undefined })
  })

  it('says a rule that fits the same releases as one before it', () => {
    mounted({
      ...RHYTHM,
      hours: [
        { kind: 'song', days: ['tue', 'sat'], time: '10:00' },
        { kind: 'song', time: '11:00' },
        { kind: 'song', days: ['sat'], time: '08:00' },
      ],
    })
    const alerts = screen.getAllByRole('alert')
    expect(alerts).toHaveLength(1)
    expect(alerts[0]).toHaveTextContent(en.editor.rhythmHourClash.replace('{{n}}', '1'))
  })
})
