# 0113 - A cloud is a plugin, and a file leaves the disk only once it is there

Date: 2026-12-14
Status: Accepted; amended by ADR 0122 - a file only the cloud holds is drawn
by the picture its cloud keeps, and opening it shows that picture, with
*Download* beside it

## Context

A content maker's files outgrow one disk. Renders, takes and stems of a
year of work are hundreds of gigabytes, and most of them are not opened
again after the work is out. The owner's studio alone is 86 GB, and the
four music channels add a month folder each month. Those files belong in a
cloud they already pay for, and they should come back when wanted, in the
place they were taken from, without the person keeping two lists by hand.

Sync clients do part of this and get the rest wrong for this use. A two-way
sync turns a file deleted to free space into a file deleted from the cloud;
a sync client cannot tell "keep it only there" from "I no longer want it".
Moving a folder under a sync pair is a deletion and an upload. And a sync
client knows files, not works: it cannot say which work a file belongs to,
or keep a picture of it on the tile while it is away.

kilna already knows each work's folder (ADR 0086), every file in it (ADR
0110) and the media folder they hang from (ADR 0112). What it does not do
is talk to a cloud. Cloud services differ in every way that matters to an
integration - accounts, clients, limits, how an upload is confirmed - and
the core does not carry integrations (ADR 0004).

## Decision

**A cloud is a plugin.** A manifest may declare a `storage` block, naming
the service it keeps files in. Such a plugin answers six commands through
the ordinary `run` call, with `"target": "storage"`:

| command  | subject                       | answer `entries`                 |
|----------|-------------------------------|----------------------------------|
| `put`    | `local`, `remote`, `size`     | the file as it stands there now  |
| `get`    | `remote`, `local`, `size`     | the file as it stood there       |
| `list`   | `remote` (a folder)           | every file and folder under it   |
| `stat`   | `remote`                      | the one entry, or none           |
| `remove` | `remote`                      | none                             |
| `cancel` | `command`, `subject`          | none                             |

An entry is `{ path, size, folder }`. A remote path is absolute, `/`
between its steps, composed (NFC). `remove` puts the file where the
service keeps what is deleted, when it has such a place. Progress comes
as it does for any command, as lines on stderr.

A `put` or a `get` that kilna stops - by hand, or by the clock - is
followed by one `cancel` naming the command and its subject. A service
that moves files in a server of its own goes on once the plugin is
gone: MEGAcmd's server finishes a download into the folder seconds after
its client was killed. Only the plugin can tell that server to stop, so
the protocol asks it to; kilna does not wait on the answer.

**Nothing a plugin says is taken on its word.** A `put` is done when the
entry it answers with has the size of the file sent; a `get` when the file
on the disk has the size asked for. A reply without the entry, or with
another size, is a failed transfer, and the file stays where it was. Cloud
clients report success for uploads that never happened (a client that
dedupes by hash, a transfer that stalls at 100 %), so the size is read
back, every time.

**A space names its place in the cloud**, in Settings - Files - Cloud: the
plugin, the folder (`/Channels/{channel}`), and what happens to a file
once it is safely there and its place is freed - deleted, or moved to the
system's recycle bin. A file under the media folder goes to the same steps
under the cloud folder, so the cloud looks like the disk and either can be
read without kilna. These are the space's settings, kept, logged and
exported with its profile: a second machine finds the same place.

**What is in the cloud is a record of this machine**, like the file index
it sits beside (ADR 0110): a file's steps below the media folder, its size
and moment when it went up, whether it is still on this disk, and the
picture kept of it. Never logged, merged or exported. It can always be
read again from the cloud: **Take what is there** lists the cloud folder
and marks every file whose path and size match the disk as already up,
without sending a byte, and every file the disk does not have as one that
lives only there.

**A file leaves the disk only once it is there.** *To the cloud* sends a
file and keeps it. *Free space* sends it when it is not up yet, reads its
size back, keeps a picture of it - the picture itself, or a frame of the
video, about 400 px, drawn by the window and kept in the space's own files
- and only then deletes it from the disk. A file only in the cloud stays
on its tile in its place, drawn from that picture, with *Download* - to
the same place, with progress and a way to stop. Opening it downloads it
first.

**Transfers wait in a queue that outlives the window.** One at a time:
cloud clients that take several uploads at once into a folder not there
yet make twin folders. A transfer interrupted - by a quit, a crash, a lost
connection - is waiting again when kilna starts, and the plugin is asked
first what the cloud already has, so a file already up is not sent again.
The queue is shown in the window while anything is in it.

**The run ends when the plugin does** (v0.193 fix to ADR 0004): a cloud
client may start a server of its own and leave it running. The wait is for
the plugin, not every program it started, and its output is taken until
its pipes fall silent - the server it left holds them open.

## Consequences

- The first service is MEGA, through `kilna-plugin-mega` over MEGAcmd: a
  repository and a release of its own. What MEGAcmd gets wrong - uploads
  queued and reported done before they start, `exit 0` for a transfer that
  did nothing, decomposed names found nowhere, twin folders from parallel
  `mkdir` - is the plugin's to know; the protocol only asks it to say what
  is there.
- Deleting from the disk is past the log, like every file gesture: it
  cannot be undone from the journal, and does not need to be - the file
  is in the cloud, and *Download* brings it back.
- A file changed on the disk after it went up shows as changed, not as up;
  *To the cloud* sends it again.
- A plugin's settings stay its own (ADR 0075). The account, the client and
  its login are the plugin's business; the space only names the plugin and
  the folder.
- Files outside the media folder have no place in the cloud, as they have
  no steps below it.
