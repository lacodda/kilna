import { useTranslation } from 'react-i18next'
import type { Character } from '@/lib/api/types'
import { Button } from '@/components/ui/button'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { HoverCard } from '@/components/HoverCard'
import { RowContextMenu } from '@/components/RowMenu'
import { type CastProps, Waiting } from '@/features/characters/Cast'
import { DescriptionMark } from '@/features/characters/DescriptionMark'
import { Portrait } from '@/features/characters/Portrait'

/** The characters a row each, with a small face; resting on a name, or
 *  reaching it by the keyboard, shows the face larger and what is known. */
export function CastTable({ people, label, onPress, groupsOf, actionsOf }: CastProps) {
  const { t } = useTranslation()
  return (
    <div className="rounded-lg border border-line bg-raise">
      <Table aria-label={label} className="table-fixed">
        <TableHead>
          <tr>
            <TableHeader className="w-[24%]">{t('characters.column.name')}</TableHeader>
            <TableHeader className="w-[24%]">{t('characters.column.role')}</TableHeader>
            <TableHeader>{t('characters.column.groups')}</TableHeader>
            <TableHeader numeric className="w-16">
              {t('characters.column.works')}
            </TableHeader>
            <TableHeader numeric className="w-28">
              {t('characters.column.pictures')}
            </TableHeader>
            <TableHeader className="w-32">{t('characters.column.description')}</TableHeader>
            <TableHeader className="w-20">{t('characters.column.waiting')}</TableHeader>
          </tr>
        </TableHead>
        <TableBody>
          {people.map((one) => {
            const cells = (
              <>
                <TableCell>
                  <NameWithCard one={one} groups={groupsOf(one)} onPress={() => onPress(one)} />
                </TableCell>
                <TableCell className="truncate text-dim" title={one.role ?? undefined}>
                  {one.role}
                </TableCell>
                <TableCell className="truncate text-dim">{groupsOf(one).join(', ')}</TableCell>
                <TableCell numeric>{one.works}</TableCell>
                <TableCell numeric>{one.pictures}</TableCell>
                <TableCell>
                  <DescriptionMark state={one.description} />
                </TableCell>
                <TableCell>
                  <Waiting one={one} />
                </TableCell>
              </>
            )
            return actionsOf === undefined ? (
              <TableRow key={one.card.id}>{cells}</TableRow>
            ) : (
              <RowContextMenu key={one.card.id} actions={actionsOf(one)} render={<TableRow />}>
                {cells}
              </RowContextMenu>
            )
          })}
        </TableBody>
      </Table>
    </div>
  )
}

function NameWithCard({
  one,
  groups,
  onPress,
}: {
  one: Character
  groups: string[]
  onPress: () => void
}) {
  const { t } = useTranslation()
  const name = one.card.title ?? t('canon.untitled')
  return (
    <HoverCard
      align="start"
      title={name}
      note={one.role ?? undefined}
      picture={<Portrait one={one} across={144} className="w-36 rounded-lg text-5xl" />}
      text={one.features.length === 0 ? undefined : one.features.slice(0, 3).join(' · ')}
      facts={[
        ...(groups.length === 0
          ? []
          : [{ label: t('characters.column.groups'), value: groups.join(', ') }]),
        {
          label: t('characters.filter.reach'),
          value: `${t(`characters.reachName.${one.reach}`)} · ${String(one.works)}`,
        },
        { label: t('characters.column.pictures'), value: one.pictures },
      ]}
      trigger={
        <Button
          variant="link"
          size={null}
          onClick={onPress}
          className="max-w-full justify-start gap-2 font-semibold text-text"
        >
          <Portrait one={one} across={28} className="w-7 shrink-0 rounded-md text-xs" />
          <span className="truncate">{name}</span>
        </Button>
      }
    >
      <DescriptionMark state={one.description} className="mt-1 block" />
    </HoverCard>
  )
}
