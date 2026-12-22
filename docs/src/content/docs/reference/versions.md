---
title: Versions
description: What the three numbers of a kilna version mean, what an update does to your workspace, and what is not promised yet.
---

kilna is numbered `major.minor.patch` from 1.0.0 on.

| Number | Moves when |
| --- | --- |
| Patch - 1.4.**1** | Something that was broken works, and nothing else changed. |
| Minor - 1.**5**.0 | One theme landed: a new screen, a new gesture, a better way of doing what was there. Most releases are this. |
| Major - **2**.0.0 | Something you kept or wrote stops working and kilna cannot carry it forward by itself. |

## What an update does to your workspace

A new version opens the workspace an older one left, and brings it up to date
the first time it opens it. Nothing has to be exported first. Before it does,
kilna sets a copy of the database aside in `backups/` - see
[Data](/kilna/reference/data/).

It does not go the other way: a workspace a newer version has opened is not
read by an older one, which says so instead of guessing. Going back means
restoring the copy that was set aside.

## What is not promised yet

The layout of the database, the keys of the
[profile document](/kilna/reference/profile-document/) and the fields of an
export may still change in a minor release, as long as kilna carries what you
have to the new shape by itself. The page that names the thing says since
which version it has been so. A script or a plugin that reads them directly
should expect that.

They will be frozen - changed only by addition, until the next major - on the
day kilna is announced in public. This page will say so then.
