---
title: Styles
description: One dictionary of the parts a picture prompt is built from — a look, a character, a place — each of a type that says what it contributes.
---

![The dictionary of styles, showing the space's own: a picture's style, a lettering and a light, each of its type](/kilna/screens/styles.png)

A picture prompt is not one idea. It is a render recipe, plus a character,
plus a place, plus the lettering, plus the angle the camera is at — and each
of those outlives the picture it was first written for. The same character
stands in thirty videos.

So kilna keeps them as **styles**: one dictionary, owned by the workspace
rather than by any work, that a prompt is built out of. Each style is a
brick of it.

The dictionary has two halves. **Picture** holds what a cover, a frame and a
scene are built from, and is what this page is about. **Sound** holds the
phrases a song's style prompt is written from - see
[The dictionary of sound](/kilna/guides/the-sound/). The switch at the top of
the screen moves between them.

## What a style is

A style has four things:

- **A type** — *Image style*, *Typography*, *Dressing*, *Background*,
  *Character*, *Look*, *Environment*, *Camera angle*, *Pose* in the Studio
  profile. The type is a word of the craft and lives in the profile
  document, so a craft that works differently names its own.
- **A name** — what you call it. Two styles of one type may not share a
  name; across types they may, so a character and a look can both be
  *Ranger*.
- **A description** — the text that goes into a prompt **word for word**.
  This is the whole of what a style contributes.
- **References** — the pictures it was written from. Drop them on the open
  style from a folder, paste one with `Ctrl+V`, or add them with **Add
  pictures**. They are copied into the workspace like every other file, so a
  style survives you tidying your downloads. Press one to see it large;
  copy it or drag it out of the window to hand it to a generator
  ([any picture](/kilna/guides/files-and-covers/#any-picture-anywhere)).

There is a fifth field, the **steer**, and it is the odd one: it says what
to look at when the style is *described* — "only the jacket", "ignore the
background". It reaches the assistant when it writes the description. It
never reaches a generator, because it is an instruction about the
description rather than part of one.

Beside those, a style says **when to take it** - "loud songs with one strong
figure; light grounds" - for whoever picks styles for a picture. The cover's
idea generator reads it. It is not the steer: the steer is about how a style
is described, this is about when it is the right one.

An open style shows its description first (v0.234) - it is what a style is
opened for, to copy or to correct - then the pictures it was written from, its
palette and its type. A background or an accent is its colour, so the colour
comes first there.

## What a style is made of

A type decides what its styles are made of, and so what their card shows:

- **Pictures** - an image style, a character, a place. The card leads with
  three references, or with the style's palette while it has none.
- **Lettering** - typography. The card draws a live sample of the typeface.
  The sample is for the eye only: on a picture the lettering is drawn by the
  generator from the description.
- **A treatment of the title** (v0.256) - how the letters are worked,
  whatever their typeface: what they are made of, an outline set off from
  them, paint running down, depth and light, what lies under the words. Its
  description begins *TITLE TREATMENT:*, and its card draws a sample as a
  lettering's does - the CSS of an effect, an offset shadow or a glow, on a
  ground of its own. A cover takes one beside its lettering, so any face can
  be worked any way: brush capitals with drips, a serif cut from metal.
- **A dressing** - the small furniture around a title: labels, numbers,
  stamps, stickers. Its description names captions as slots - `{brand}`,
  `{micro}`, `{micro.0}` for the first of several - and the editor says which
  of them the channel's card fills. A phrase in `[square brackets]` whose
  caption is empty drops out of the prompt whole: *a tiny line "{brand}"*
  with no brand is not an instruction to draw an empty label.
- **Colours** - a background, and an accent: one colour picked or typed as
  `#RRGGBB`, or up to four in order, which make a gradient. The card paints
  the gradient, and the description says it in words, stop by stop, since
  that is what the generator reads. A background is the ground a cover stands
  on; an accent is offered as the cover's accent, beside the channel's
  palette.

An image style's palette and the ground of a lettering sample are edited the
same way, one box per colour.

A style is also filed under a **family** - an image style under *Tattoo*,
*Classic*, *Street*, *Digital*, *Eras*; lettering under *Hand and brush*,
*Editorial serif*, *Retro poster*; a vocal under *Lead timbre* or
*Harmonies and effects* - and the dictionary narrows by it.

The channel's own - its mark, signature details, captions and palette - is
not a style: it lives on the **Channel** card of the
[canon](/kilna/guides/the-canon/).

## What a style is found by

A family is one drawer; a style is usually many things at once. Since v1.0
each carries **facets** - its **era**, from antiquity to the 2020s, its
**genre**, which takes in the mood, its **technique**, and for a lettering
its **script**: whether it holds in Cyrillic or in Latin letters only. The
box **Narrow by facets** above the dictionary takes any of them, and the
**packs** its styles came in beside them. Several values of one axis widen -
*1970s* and *1980s* - and another axis narrows: *1980s* and *Club* and *Holds
in Cyrillic*.

Every style of the starter set and of the packs comes with its facets, and
yours are given in the open style, under **Facets**, picked from the same
list. The list is closed: a word typed a little apart from its neighbour
would find nothing. A style of the set whose words you changed was given the
set's facets once, and what you tag it with after that is yours. A pack you
installed earlier brings its facets with its next update. Facets are for
finding: none of them goes into a prompt.

## Choosing a style

A place that holds a style - on a cover, a frame or a scene of a clip - opens
a window to choose it in (v1.6):

- **On the left, where to look**: all of them, your **favorites**, the ones
  taken **recently** on this machine, the channel's styles, the **packs** and
  the families.
- **In the middle, the grid**, each style by its picture or its palette, and
  a lettering by a sample of your publication's own title. The facets those
  styles have stand over it: values of one axis widen, another axis narrows.
- **On the right, the style you stand on**: its description, when to reach for
  it, its facets.

A click stands on a style; **Choose**, or a click on it again, takes it. The
search looks in the name first, then in what a style is filed under - its
type, family and facets - and in its description last, and every word you
type has to be there; the best answer is stood on, so Enter takes it. From
the search the down arrow goes into the grid, the arrows walk it, `Enter`
takes a style, `F` stars it where it is, and `Ctrl+F` goes back to the search.

The **Styles** screen searches the same way, narrows to the **Recent** ones,
and its cards take the arrows and `F` too.

## The starter set

A new workspace does not open on an empty dictionary. Studio ships three
hundred and fifty-one styles for pictures - image styles in eighteen families,
typography with live samples, dressings, backgrounds and accents, flat and
in gradients, looks, places, camera angles and poses, the light, the lens and
the grade - twenty movements for a frame that moves, and two hundred and
twelve phrases of sound, with names in English and Russian and descriptions
in English, the language a prompt is written in. The
families run from tattoo and the old masters through the street, the digital
and the eras to Japan, China, India, Eastern tales, world folk, antiquity
and what is in fashion now; since v0.206 also the photo studio, black and
white, design trends, dark science fiction, cover formats and animation -
the first styles of the packs of those names, which bring the rest. Every
image style names its medium, its grain, its light and its palette, and ends
on what it must not turn into; every lettering keeps its letters legible.

Since v0.207 the rest of the set is written to the same standard. An accent
says what its colour is made of and where it stops - the words the prompt
then says for it, see [the cover](/kilna/guides/the-cover/); a ground says
its surface and its grain and that nothing stands on it; a dressing says
where it sits and that it never covers the subject, printed in the title's
ink. The light, the lens and the grade each do their own job and never set
the picture's colours. A movement is one clause of the frame's loop: how it
moves, how often, and what holds still as far as it reaches - a rain keeps
still what it does not touch, never the subject a blink is chosen for. And
the first looks, places, camera angles and poses arrive, each asking for what
it needs: a look or a pose a person in the frame, a place a scene around it.

A phrase of sound stays the generator's own tag - *post-punk*, *female
vocal*, *tape saturation* - because the tag is what the generator knows.
Since v0.208 what is said beside it reaches the catalogue's level: how it
sounds and what it does in the mix, in both languages, and when to reach for
it instead of something else. The finer shades - a low smoky alto rather
than a female vocal - are styles of their own, in the set and in the packs.

Every other type is filed the way the style catalogue files it: lettering
in six families, the dressing in three, grounds in four, accents in three,
looks, places, angles and poses in the families their packs fill, and each
type of sound in its own. Since v0.205 a family the line merges or
renames is replaced in a workspace that already has it: its successor
stands where it stood - switched off if everything it takes over was - and
the styles filed under it move there, the owner's own included, with their
words untouched.

A newer kilna may bring more of them. They reach a workspace that already
exists at the next start, and so do the families they are filed under.

They are yours from the start: edit, retire or delete them. Each card says
where its style came from:

- **from the set** - nobody has touched it. A newer kilna may improve its
  wording at the next start.
- **changed from the set** - you edited it. It keeps your words; **Compare**
  in the open style reads them beside the set's, field by field and word by
  word, and says when the set has had newer words since you changed it;
  **Restore as in the set** puts the set's back, and `Ctrl+Z` takes that back
  too.
- **your own** - one you made.

A style of the set you delete stays deleted. Narrow the dictionary by where a
style came from, and by where it stands, with the chips under the types.

## Packs from a registry

Since v0.131 the dictionary also grows from **packs**: themed sets of styles
- film photography, light and angle, lo-fi textures, the sound of an era,
camera moves - published in a registry. **Get styles** on the Styles screen
opens the catalogue: packs by half (picture, motion, sound) and words, each
saying whether it is **Not installed**, **Installed** or has an **Update
available**, or is **Not for this space** when its profile has no type for
its styles. A pack opens into its styles; **Install the pack** puts them all
in, under a family of the pack's own, and **Install only this style** one of
them.

A half has **subcategories**, shown under it once it is chosen: *Photo
trends*, *Angles and light* or *Optics and grading* under Picture, *Frame
animation* under Motion, *Genres* or *In the spirit of* under Sound. Each
says how many packs it holds and, pointed at or chosen, what is in it; press
one to narrow the list and again to show the whole half. A subcategory
belongs to one half, so choosing another half lets go of it. The filters stay
where they are while the list scrolls, and so do **Back** and **Install the
pack** over an opened pack's styles.

A pack's style is a shipped entry like the starter set's: the same pack
never installs twice, one you never touched takes a pack's newer words, one
you reworded keeps yours, and one you deleted stays out of a pack installed
whole. **Bring it back** on that very style takes it out of the Trash - the
same style with its pictures, not a second one beside the deleted - and an
untouched one takes the pack's newer words on the way. Each install is
written as styles made by hand are, so the history says it and an undo takes
it back.

A style may move from a pack into the starter set as kilna grows. Since
v0.241 the set takes it over where it stands: it is the same style, so the
ideas and prompts it is in keep it, and from then on it takes the set's newer
words if you never touched it. One you reworded keeps your words, with the
set's beside them, and one you deleted stays deleted.

A style you reworded says which pack it came from - **changed from the pack
"Film photography"** - and, like a style of the set, can be read beside the
pack's words with **Compare**, in the open style or in the opened pack, and
given them back with **Restore as in the pack** (**Take the pack's words** in
the catalogue). The pack is read from the registries this machine reads; one
no registry has any more says so.

A pack whose sets you switched off says **Switched off** in the catalogue:
its styles are in the dictionary and no picker offers them. Opened, it has
**Switch its sets on**.

**Where packs come from.** kilna ships a snapshot of a registry beside the
application, read without a network. **Settings → General → Style packs**
adds folders and sites - any static site, GitHub Pages among them - that
serve a registry. Every file read from a site is kept on this machine, and a
site that cannot be reached - no network, no answer in time, a server that
is down - is read from that copy instead, said beside the source with the
moment it is from; the catalogue says it is reading while it does. Being
offline is found, not switched: since v0.175 there is no switch for it. A
source that cannot be read at all, and has no copy, is said with why.
Removing a site forgets its copy. A registry is an
`index.json` listing its packs (`id`, `version`, the SHA-256 `digest` of the
pack's file, `title` and `description` in every language, `half`,
`category`, `brick_count`, `updated_at`, `manifest_url`, an optional
`preview_webp_url`), and a file per pack listing its styles in the shape of
the starter set (`key`, `type`, `label`, `family`, `description` - in
English, naming no artist - `when`, `explanation`, `colours`, `sample`), with
an optional `preview_webp`, what a style `needs`, `provides` and
`conflicts` with, its `facets`, and the `framing` a frame holds. A pack whose file does not match its digest is refused.

Since v0.137 the snapshot holds thirty packs: black and white, a photo studio,
Soviet print, cinematic light, the city at night, film stocks, stage looks,
rain and snow, small movements of a hero, and sixteen sound packs **in the
spirit of** an artist - the name stands in the pack's title only; every style
in it is production tags, and a test keeps any artist's name out of them.
Since v0.209 there are thirty-eight: design trends, dark science fiction,
cover formats and animation bring the rest of the families every space has
the first of, and a herbarium and scientific atlas, metaphysical spaces,
ceramics, glass and textile, and sculpture and 3D materials open their own.
Since v0.210 there are forty-five: seven lettering packs - three more
neo-editorial faces, kinetic and distorted, tactile craft, HUD and tech
spec, Cyrillic heritage, experimental layouts and a Japanese brush with no
seal - each drawn on its card in a face the window ships, which a test
holds packs to as well as the set. A lettering a pack brings needs a title
on the picture (`title:present`). Since v0.211 there are fifty-six: eleven
more, under *Dressing, grounds and accents*, bring twenty-three dressings
that read the same slots as the set's own, seventeen grounds and fourteen
accents, each naming its colours in hex. Since v0.212 there are sixty-nine:
thirteen more fill the families the set opened in v0.207 and add industrial
places, lens and distance, and poses in motion - fifteen looks, nineteen
places, thirteen angles and thirteen poses, under *Looks, places and poses*
beside the stage looks and the city at night. A place never says there is
no one in it, only no crowds: the person on the cover stands in it. Since
v0.213 there are eighty-two: sixteen lights, twenty optics and eleven grades,
the light under *Angles and light* and the lens and the grade under *Optics
and grading*, where the film stocks now stand too. Projected light and
shooting through glass came from what the catalogue filed as layering, which
the built frame has done since v0.135. Since v0.215 there are ninety-three:
eight motion packs bring thirty-one movements - the air and the wind, a hand
and what it holds, the face, living light, water, machines and camera
reveals - and every move of *Camera moves* now says it moves the camera, so a
loop whose camera holds still leaves it out and says why. Since v0.216 there
are one hundred and eleven: eighteen sound packs bring ninety styles of the
catalogue's categories - ten packs of genres, and eight under *Voice, rhythm
and form*: duets and choirs, vocal effects, voices of a story, odd meters,
shades of mood, the feel of time, the dramaturgy of a song and arrangement
tricks. Since v1.10 there are one hundred and sixteen: five packs of
letterings under *Fonts* - *Blade and freestyle*, *Dry brush and kin*,
*Stretched grotesques*, *Glitch and pixel*, *Roman serif and signature* -
bring twenty-six, each written to the lettering standard and drawn as a
sample. Since v1.31 there are one hundred and eighteen: *Sound of the years*
and *Song shapes*, under *Voice, rhythm and form*, bring five styles each for
the new [era and form](/kilna/guides/the-sound/) of a track. The picture packs set their contracts: a monochrome style brings `color:mono`, a
place needs `scenery:yes`, a look needs a person shown to the bust. Whoever
keeps a registry of their own runs `node tools/style-registry.mjs` after
editing a pack: it writes each pack's digest, count and date into
`index.json` (`--check` says what is out of date).

**The standard a description is written to.** Since v0.205 every style kilna
ships - the starter set and each pack of the snapshot - is read against the
standard of the style catalogue: an image style names its medium, light and
grain at length and says what it must not turn into; a layer of the picture
starts with the name of its layer (`LIGHTING:`, `MOTION:`); lettering keeps
the `[, in {ink}]` slot and stays legible; a ground says what is not there;
an accent gives its colour as `#RRGGBB` and says where it stops; the dressing
holds each caption in brackets; a look, a place, an angle, a pose, the light,
the lens and the grade each end on what they keep out; a movement is one
clause of the loop that says how often it comes and what stays still - a
camera, what it never does; a sound is production tags with its explanation
in both languages and when to reach for it, naming no artist. Since v0.208
this is a gate: a style that misses a point does not ship, and the test that
refuses it lists every miss under the point it misses.

## Sets, stars and the switch

Every style kilna ships is filed under a **set** - since v0.132 the
lettering, the dressings, the backgrounds and accents and every phrase of
sound too: *Hand-drawn*, *Street*, *Scripts of the East* for lettering,
*Pastel* and *Gradients* for colours, *Voice* and *Backing* for vocals, and so
on. The sets stand in a panel beside the dictionary, type by type, each with
how many styles it holds. Pressing one narrows the dictionary to it; **No
set** is listed only where you have styles of your own filed under none.
The panel folds: whole, down to a strip that opens it again, and type by
type under each heading, which then says how many of its sets are off. The
folds are remembered on this machine.

Each set has a **switch**. Switched off, none of its styles is offered - not
by the cover constructor, the composer of a style prompt, the picker of a
background or an accent, nor to the assistant choosing styles - while every
style in it keeps its own status, so switching the set on again brings back
exactly what was there. The switch is part of the profile, written as one
change the history says and undo takes back.

A style already chosen when its set is switched off stays chosen - the
choice is yours until you make another - and is said where it is used: the
cover, the frame and a scene's frame say that it is of a set switched off,
and still put it in the prompt; a phrase of it in a style text is marked in
the list of known phrases, which **Phrases** over the text opens.

A card has two controls of its own over its top. The **star** marks a
favorite: favorites come first in every picker, right after the channel's
house styles, and the **Favorites** chip narrows the dictionary to them. The
**switch** takes one style out of the pickers - its status reads **Off** -
and back, without losing a word of it; a draft is offered once it is
described. Neither counts as a change to a shipped style: a starred or
switched-off style of the set still takes the set's newer words.

A style from a pack that ships a preview picture gets it as its first
picture when it is installed, kept in the space's own folder like any
reference.

**Phrases that say nothing of what they mean.** In the sound, **Explain N
phrases** at the top asks the profile's action about phrases for the meaning
of every phrase that has none, and an open phrase has **Write what it means**
for itself. Any number may be asked for at once: they are explained forty to
a task, as many tasks at once as the assistant has free slots, and the rest
wait in its queue - each batch answered in a chat of its own. **See what it
sends** turns through every one of those messages, and says how many start now
and how many wait. The answer is kept like any package of phrases; an item that is a
style already in the dictionary says so and, kept, writes what it means,
when to take it and its set onto that style - only where it says nothing,
never over your words.

## Motion

Since v0.133 the dictionary has a third branch beside the picture and the
sound: **Motion**, the movements of an animated frame. Its four types are
**Atmosphere** (rain, snow, fog, wind, dust), **Subject** (a blink, a glance,
breathing, hair and cloth), **World** (light and screens, water and glass,
machines) and **Camera** (a locked tripod, a breathing camera, a push-in, a
parallax slide, a rack focus). A movement is said in words - what moves, how
much, how often, and what stays still, because a frame that moves everywhere
is noise - and shown by its pictures once it has an animated preview, by its
words until then. The pack *Camera moves* from the snapshot installs into
Studio's Camera type. Every craft whose dictionary frames a picture has the
four types - Studio and the music channel today; a craft without a
dictionary gains them with its first frame. Over MCP every style says its `branch` - `picture`,
`motion` or the composition that writes a text out of it - and `styles` can
be narrowed to one.

## The form of a text

A craft of words keeps rules in its dictionary rather than looks (v1.40).
**Poetry** ships forms and metres - a villanelle, a ghazal, a sonnet, blank verse,
free verse - and **Newsletter** the formats of a letter: one thought, a digest, a
story, a how-to, answers, news. Each says how a text of that form is built and
what makes it work.

Name one in the work's own field, *Form* or *Format*: the box offers every entry
with a line of what it comes to. From then on its rules go to the assistant with
every action on that work - writing, a critique, the ways in - and stand under the
fields as they are sent, so you can see what it was told.

- **Correct a form** in the dictionary, and every work that names it is read by
  the corrected rules. Rename it, and the works say the new name.
- **Add one of your own** with **New style**: a name, its rules, and in *What it
  means* the line shown where it is chosen.
- **Or just type a word.** The field takes anything; for a form the dictionary
  does not have, the assistant gets that word and nothing else, and the card says
  so.

A profile of your own can have the same: see
[`style_types`](/kilna/reference/profile-document/#style_types).

## Heroes from the canon

A hero is written once, in the canon. Where the dictionary has the
*Character* type, it shows the canon's characters above that type's styles -
their portraits, their layers - each opening its card; nothing is copied into
the dictionary. In the cover constructor the hero picker offers the public
cards first and **Show every layer** adds the inner ones, each with its layer.
The dictionary's search finds heroes too, by their name or any of their other
names.
A hero picked by hand is shown on purpose: the cover takes its description,
its pictures and its bans whatever the card's layer, while each of its facts
keeps its own.

## Types the craft no longer builds from

*Layers* is retired in Studio: what sits over what is set by the cover
constructor now. Styles you made of it still read, with their word; new ones
are not made, and the type's chip says why.

*Frame composition* came back in v0.173 as the type a saved frame is kept in:
**Save this frame as a preset** in the cover constructor makes one, and its
card shows the layout, where the title goes and at what depth. A frame is
not written by hand here - it is saved from a cover, and picked again beside
the eight layouts.

Since v0.214 a pack can ship frames too. Three do - *Grids and thirds*,
*Symmetry and drama* and *Poster frames*, sixteen frames in all, none of them
one of the eight layouts. The catalogue draws each one as the constructor
draws a layout. Installed, a frame stands beside the layouts as a frame you
saved does, named in the window's language. A newer frame from the pack
renews one you have not changed. A pack's style holds a frame (`framing`, in
the shape a saved one has) only if its type is made of frames, and a style of
such a type always holds one; any other is not fit for the space.

A hero with a card in the canon needs no *Character* style either: the card's
description is built from its facts. The type stays for heroes without one.

## Making and editing a style

The dictionary is a grid of cards, each led by up to three of its pictures,
and the last card is dashed: **New style**. Drop pictures on it from a
folder, or paste one with `Ctrl+V` while no style is open, and a new style is
made around them and opened, called *Untitled style* with the name ready to
be typed over. Pressing the dashed card picks the pictures from disk instead;
**New style** at the top opens an empty one, made by the first words or the
first picture in it (v0.233): closed unwritten, it leaves nothing behind.

A style opens beside the dictionary rather than over it: the grid narrows to
a column, so the other styles stay in reach, and the open one takes the rest
of the window. There is no Save button - every field writes itself a moment
after you stop typing, and the line beside the name says when it has. A
picked type or status is written at once. `Escape` or the cross closes it.

A name the dictionary cannot take - none at all, or one another style of the
type already has - is said under it, and the style keeps its last name until
it has a new one; the rest of what you type goes on saving meanwhile.

## What a style needs and gives

Since v0.175 a style's **contract** is set in the open style itself - until
then only a pack, the starter set or the assistant could set one. Three
boxes of tags: what it **needs** of the picture (`subject:person`,
`crop:min:bust`), what it **gives** (`color:mono`, `camera:moving`) and what
it **cannot sit beside**. A tag is `namespace:value` in lower-case letters,
digits and dashes, typed and committed with `Enter`; a crop is one of
`detail`, `head`, `bust`, `waist`, `full`, as `crop:X`, `crop:min:X` or
`crop:max:X`. A tag written otherwise is said under its box, and the
contract keeps its last words until it is one. The picture itself speaks
`subject`, `crop`, `scenery`, `title`, `camera`, `color` and `depth`; a tag
of any other namespace - `time:night` - is met only by what another style
gives, so a rule of your own is data, not code. How the cover reads a
contract is in [the cover](/kilna/guides/the-cover/#layers-and-contracts).

Since v0.205 a tag need not be typed from memory. Under each box stand the
tags it can take in one press: **The picture says** - who it is of, the
least or the most of them that shows, whether the ground is a scene or flat,
whether a title is lettered and where it stands - for what a style needs or
cannot sit beside; and **Other styles give** - every tag another style of
the space gives, in the words it gives it, so a need never misses one by a
letter (`colour:mono` beside `color:mono`). A tag the box holds is offered
no more.

## The type is the point

The type is not a label for sorting. It carries a **hint**: what to describe
for a style of that type. Given the same photograph, `image-style` asks for
the render technique and `character` asks for the person — and never the
other way round.

That is what makes one dictionary richer than several flat ones. An
assistant told *"Environment: a flooded car park at dusk"* knows the
sentence is the place and not the person, and can write one prompt instead
of gluing three together.

The hint shows under the type picker while you are choosing, because it is
what the description will be held to.

## Describing a style so it is drawn the same

A generator fills in whatever a description leaves out, and fills it in anew
every time. *"Bold brush letters, expressive"* gives five pictures with five
different letterings. Since v1.7 a type can have a **standard**: the parts a
description says, each under its own label, in one order. Lettering has one,
and all 143 letterings kilna ships - the set's and the packs' - are written
to it:

| Part | What it says |
| --- | --- |
| `TYPOGRAPHY:` | The style in one line |
| `Proportions:` | How wide, tall and heavy the letters stand, their case, which are larger |
| `Stroke:` | How thick the stroke is, and how much it changes |
| `Terminals:` | How a stroke ends - a serif, a flat cut, a point, a drip |
| `Spacing:` | How close the letters stand; whether they touch, join or overlap |
| `Baseline:` | Level, rising, arched, bouncing, vertical |
| `Texture:` | The surface and the edges, or that there is none |
| `Colour:` | How colour lies on the letters, with its slots in brackets |
| `Never:` | What the style never has |

An **image style** has a standard too, since v1.8, and all 192 kilna ships
are written to it:

| Part | What it says |
| --- | --- |
| `STYLE:` | The style in one line |
| `Medium:` | What it is made with and on - paint, film, print, thread |
| `Line:` | Outlines or none, how thick and even; what an edge looks like |
| `Shading:` | How form is modelled - blended, stepped, hatched, flat |
| `Palette:` | The colours by name, how many, how strong |
| `Light:` | Where it comes from, how hard it is, what the shadows do |
| `Texture:` | The grain, the surface, the wear |
| `Figures:` | How people and things are drawn - proportions, faces, detail |
| `Space:` | Flat or deep, how the ground is treated, how much stays empty |
| `Never:` | What the style never has |

`Figures` is about the hand, never about who is in the picture: the hero and
the scene are other styles. It is what keeps one hero looking like the same
drawing from cover to cover. Where a cover has a frame, the prompt says after
such a style that sizes and places are the framing's, so a poster style of
tiny silhouettes still gives a close portrait when you ask for one.

Since v1.9 the layers of a picture have theirs, shorter, because up to eight
of them stand in one prompt:

| Type | Parts, after the line that names it |
| --- | --- |
| Look | Clothes, Fabric, Hair and face, Wear, Never |
| Environment | Near, Far, Space, Air, Never |
| Pose | Body, Head, Hands, Energy, Never |
| Angle | Camera, Lens, View, Never |
| Light | Source, Quality, Colour, Shadow, Never |
| Optics | Lens, Focus, Rendering, Never |
| Grading | Tone, Colour, Finish, Never |
| Background | Surface, Light, Never |
| Accent | Where, Amount, Never |

A **movement** has no labels: it is one clause of the loop's single sentence,
and says in it what moves, how far, how often and what holds still. A
**dressing** has none either, since its captions stand in brackets that drop
out; it says what is added, how it is printed, where it stands and what it
never covers. A layer you wrote yourself in a few words works as before.

What makes such a description work:

- **Write what can be seen and measured.** "Strokes two or three times wider
  than a pen's" is drawn the same twice; "powerful" is not.
- **Leave no part out.** Where a style has no texture, say so: silence is
  read as permission.
- **Never** names the *nearest* wrong looks - for a neon tube doubled glyphs
  and a filled letter body, not "bad quality".
- **Keep colour in its slots.** `[, in {ink}]` lets the cover choose the
  colour, and the bracket leaves with the slot when nothing is chosen.
- **Describe the letters, not the picture around them.** The place, the light
  and the hero are other styles' business.

**Describe from the references** gives the assistant this standard, and an
agent over MCP reads it in `workspace` and is told which parts its proposal
leaves out. Your own words are never refused for it.

A style of the set you never touched takes the fuller words when kilna
starts; one you reworded keeps yours, with the set's beside them. The packs'
styles come as an **Update available**.

## Where it stands

A style is a **draft** until it carries a description, **ready** once it
does, and **retired** when you put it away without losing what it was.

Only ready styles are offered when a prompt is being built. A draft is
unfinished by definition, and a picker quietly full of things nobody has
touched is how a dictionary rots.

Writing a description — by hand or from the references — lets a draft out
into ready in the same move. Describing a retired style does not revive it.

## Describing from references

Add the pictures, pick the type, and press **Describe from the
references**. The assistant is given the type's own question, your steer,
the pictures and whatever the style says today, and it writes the
description that style will carry. Whatever you typed is saved first, so the
description is written from the style as you left it — the steer you typed a
moment ago included. The style stays open while it is written.

The answer arrives in its own chat, the way every AI action's does, with
**Keep as its description** under it; the bell says it is waiting, and its
line opens that chat. Nothing is written until you keep it — the assistant
never touches the workspace itself. Kept, the answer becomes the style's
description word for word, lets a draft out into ready, and is an edit like
one made by hand: **Ctrl+Z** takes it back. A style open at the time shows
the kept description in its box, unless you are typing in that box yourself.

With no references at all, the prompt says so rather than pretending: it
asks for a description from the name and says plainly that there was
nothing to look at.

## Deleting a style

The bin beside the open style's name moves it to the
[Trash](/kilna/guides/the-trash/) together with its reference pictures, like
every other deletion: the message offers *Undo*, and the Trash restores the
style with its pictures for as long as you want.

To put a style away without deleting it, set it to **retired** instead: it
keeps its description and pictures and stops being offered.

## Building a prompt

On a video or a short, **Build a prompt from styles** — in the card's AI
actions — opens the picker: search the dictionary, click the parts you want,
and press build. Only **ready** styles are offered.

The action takes the styles you picked and writes one prompt out of them.

Each part reaches the assistant under the word for what it contributes:

```
Environment — Flooded car park
Standing water to the ankles, concrete pillars, sodium light from one working lamp.

Character — The keeper
Sixty, weathered, close-cropped grey hair, a long grey coat worn open.

Image style — Cold north
Grainy monochrome film, sodium streetlight, heavy vignette.
```

**The order you pick them in is kept.** A person who picks the character
first and the place second has said something about which matters more, and
re-sorting it would throw that away — so the first is the spine of the
picture and the last is a detail.

A style with no description yet still goes in, by name, marked as not
described. A silent gap would read as *"there is no character"*, and you
picked it on purpose.

## A style is not a style prompt

The `style` **version role** on a song — the production line kept beside its
lyrics — is a finished prompt for one work. A brick is a part that finished
prompts get built from: a song's style is written out of the phrases of
[the dictionary of sound](/kilna/guides/the-sound/), and read back against
them.

## Where the dictionary lives

**Styles** in the rail, under *Library*. The screen appears only where the
craft names style types; a profile with none has no dictionary, and kilna
does not offer a door to an empty room.
