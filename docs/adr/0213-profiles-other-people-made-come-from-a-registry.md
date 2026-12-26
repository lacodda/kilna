# 0213 - Profiles other people made come from a registry

Date: 2026-12-26
Status: Accepted

## Context

kilna ships eight profiles, and a craft it does not know starts from the empty
one. A profile already travels as a file that holds only what differs from the
shipped one (ADR 0209), and is kept on a machine as a type that spaces follow
(ADR 0212). What was missing is a place to find one somebody else wrote, and a
way for its next version to arrive.

Style packs have had both since ADR 0101: a folder of a site with an
`index.json`, each file checked against a digest, and a copy kept for when the
site is out of reach.

## Decision

**A registry of profiles is read the way a registry of packs is.** The same
reader, the same cache, the same rules for a site that does not answer. Its
index lists the version of each profile, who made it, the shipped profile it
stands on and the oldest kilna that reads it.

**kilna's own is a public repository, `lacodda/kilna-profiles`,** and its
address can be changed to another repository, a site over https or a folder. One
address is read, not a list of them: a person looks for a profile once in a
long while, and one place is easier to vouch for than five. A plain `http`
address is refused, since the digests stand in the index and an index read in
the open vouches for nothing.

**The network is asked when the list is opened and not before.** Nobody who
makes a space of a shipped profile tells any site about it.

**What is taken becomes a type.** There is no third thing beside a shipped
profile and a type. A space is made of the type and follows it, and the type can
be renamed, exported and thrown away as any other.

**The type remembers what the registry said.** A newer version is laid under
what the person changed since, by the three-way rule a profile changes its base
with. It is taken when they ask, from the same list, and goes back in one
press like every renewal of a type. A profile is known by its id alone, so a
registry that moved to another address goes on being the same one.

**A stranger's skills are read before they are taken.** The text of a skill goes
to the person's assistant. The dialog counts the skills the author wrote or
reworded, marks the ones allowed on the web, and shows the text of each. kilna
does not judge them.

**A path in an index is held to the registry's folder, and a file to 16 MB,** for
packs and profiles alike.

## Consequences

- A profile that needs a newer kilna, or stands on one this build does not ship,
  is listed and cannot be taken; the dialog says which version it needs.
- Pictures of styles may come with a profile, named by a path in its document.
  One that cannot be read is left behind and the style is still taken.
- What the shipped profile gains reaches these profiles by itself, since they
  stand on it. An entry the shipped one drops or renames can leave a profile
  with a reference to nothing. It is then refused when read, with the reason, and
  is fixed in the registry.
- The registry's own check cannot run kilna's reading of a profile. An ignored
  test, `every_profile_of_a_registry_on_this_machine_is_taken`, does it by hand
  over a folder.
- A list that belongs to a kind of work - axes, tiers, roles, releases,
  statuses - is refused beside the kinds of a document that stands on a base.
  Four profiles written by hand after the shipped files did it, and the reason
  they were given was a missing label.
