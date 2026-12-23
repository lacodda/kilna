# 0184 - What the cloud holds is known of one cloud

Date: 2026-12-23
Status: Accepted

## Context

What this machine knows of a space's files in the cloud was written down of
"the cloud" (ADR 0113), when there was one storage plugin. With S3 and WebDAV
beside MEGA a space is set to another storage, or another folder, and the
knowledge stayed: every file stood as up in a cloud that held none of them,
**Send everything** sent nothing, and a file only the old one had was asked of
the new.

No file was in danger: one leaves the disk only once the cloud has shown it
again. It was a cloud that quietly stayed empty.

## Decision

1. The records speak of a place: the storage plugin and the folder in it.
2. When the profile names another, what is known is put aside under the old
   place, and what is known of the new one, from before, is put back. The same
   with the list of the space's own copies.
3. This is settled before anything is asked of the cloud, not where the
   profile is written: a save, an undo and a document taken all change it.
4. What waits to go up goes to the new place. What waits to come down, or to
   move, waited on the old one, and is asked for no longer.
5. Before the change is saved, Settings says how many files only the present
   cloud holds. kilna carries nothing from one cloud to another.

## Consequences

- An account or a bucket changed inside a plugin's own settings is not seen:
  **Take what is there** reads the truth.
- A file moved on the disk while the space was elsewhere is not followed in
  the place it returns to: it goes up again at its new steps.
