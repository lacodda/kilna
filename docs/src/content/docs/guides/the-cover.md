---
title: The cover
description: Building a publication's cover from parts - the idea, the hero, a built frame, the styles, the channel's mark and details - starting from a board of ideas, and the prompt written from them.
---

![The Cover tab of a clip on its board of ideas: the person's own idea starred, and two of the assistant's beside it](/kilna/screens/cover.png)

A clip, an audio release and a short go out under a picture, and the picture
is drawn by a generator from a prompt. The **Cover** tab builds that prompt
from parts instead of having you write it whole: what the cover says, who is
on it, how they stand in the frame, the styles it is drawn in, the channel's
mark and signature details. Every choice is kept on the publication, and the
prompt is written from them on the spot.

The tab has two halves, switched at its top: **Ideas**, a board of ideas for
the cover, and **Constructor**, where one is built. A cover with nothing in it
opens on the ideas; one that holds anything opens on the constructor.

The constructor has two columns. On the left, what the cover is built from.
On the right, what that makes: the frame drawn in the shape of the release,
the prompt to copy, the files to hand the generator, and what came back.

## The board of ideas

There is no wizard: every cover starts here or straight in the constructor.

**Your idea** is optional - a sentence of what the cover could show, in your
own words. **Generate** puts it on the board as your own, and asks the
assistant for ideas: as many of its own as you pick (0 to 5), and, with
**Work my idea out** ticked, your idea worked out into one more - your hero
and your moment, with a frame, objects, a style and a mark added. With no
ideas asked from the assistant, the button just puts your idea on the board.
The eye beside it shows what will be sent before anything is.

While the assistant writes, skeletons stand where the ideas will be, with the
time it has taken and **Stop**. The ideas land on the board as the answer
comes, marked *new* - as is every idea of the assistant's that came since you
last looked at this board, whether it was open or not. The mark goes when you
judge the idea, or when later ones arrive; it survives closing kilna.

Each card shows where the idea came from - yours, worked out, the
assistant's, a neighbour's - and its angle, the frame drawn small with the
style's picture in its corner, its headline and idea, and what it is built
from: the style and the ground, the layout and the status of the mark, what
the picture is of, a disc of the accent, and the layers it names - the light,
the lens, the pose. What you can do with it:

- **★ To the shortlist** - the ideas you like; they also show the direction
  for more;
- **✕ Not that** - turned down: the card steps back, and the assistant is told
  to stay away from it. A turned-down idea can be taken off the board, into
  the trash;
- **Edit the words** - the pencil: the headline, what sets the idea apart,
  what the cover says. The scene and the styles stay as they are;
- **Into the constructor** - the cover becomes what the idea decides: its
  idea, its scene and what the scene keeps out, the hero, the frame, the four
  bricks, the accent, the mark's variant and the captions. What belongs to
  the publication stays: the lettered title, where and how the mark goes, the
  switches of the channel's details and your own words. An idea of words
  alone changes only the idea.
  It is an ordinary edit of the cover - undo takes it back.

**More in this direction** asks for new ideas with the shortlist as examples
of what is wanted and the turned-down ones as what is not.

**From neighbours.** The covers of the other publications of the same song -
the clip's, the audio's, a short's - lie on the board as cards of their own,
fitted to this publication's shape: in a tall frame a layout built around a
side is centred, and a title kept to a side goes to the top. Taken into the
constructor, the neighbour's cover is copied, not linked; starred or turned
down, it is copied onto the board as it stands.

The filters - all, the shortlist, mine, from neighbours, turned down - count
what each holds. Once an agent's proposal has been put on the board, **Last
proposal** shows only the ideas it brought, so three new ones are not lost
among twenty older ones. Until then the proposal waits in a line above the
cards, with what the agent said about its ideas. An agent may put an idea on the board already
starred, which is the same star as yours and comes off the same way, and may
propose a cover with no mark. Taking such an idea in removes the mark from
the publication; taking an idea that names a variant later puts the mark
back. In the constructor, the shortlist is a row of squares at the end of the
top line: one press builds the cover from another starred idea. An idea taken in brings its
picture, its frame, its bricks, its accent, its captions and its title's
colour. The title's words and where the mark sits stay the publication's.

**Make… starts the ideas.** Making a clip, an audio or a short from a song
asks for ideas for its cover beside its release meta, and lands on the board
while both are written. How many is a setting of the profile - three unless
it says otherwise, 0 for none - in **Settings → Profile**.

### How the assistant thinks of a cover

The action is the profile's - **Cover ideas** in Studio, with its method in
**Settings → Skills**. It is given what is asked and what stands on
the board, the song the publication is made from, the canon a picture may
see, and everything a cover is built from, each with the id to name it by:
the layouts and their settings, the bricks with when to reach for each (the
channel's house styles marked), the palette, the variants of the mark with
what each means, the heroes of the canon, and what the channel never shows in
a picture. Its method asks for one moment of the song, and first for what
the picture is of - a person, a thing or nobody, not always a hero (since
v0.174, after [ADR 0084](https://github.com/lacodda/kilna/blob/main/docs/adr/0084-a-frame-places-a-subject-not-a-hero.md)).
It also asks for a scene that says what is in the picture and never where:
the frame says where. Ideas should differ by angle rather than colour. The
layers above the style come only when the idea needs them. The mark's status
is chosen by the song's meaning, the house styles come more often, and
nothing the channel bans is ever proposed. A workspace that kept the method
as v0.173 shipped it gets the new wording; a method you rewrote stays yours.

An idea can name everything the constructor holds:

- `subject`, `disc` and `ground`;
- each layer under `layers` (`layers.lighting`, `layers.optics`...), since
  an idea's own `angle` is the words that set it apart;
- a ground typed as a colour (`#RRGGBB` or a palette name);
- the title's colour: contrast, harmonious or a colour.

It answers with a block of concepts. Every name in it is looked up by id or
by name; one that is not in the workspace is left out of its idea and said,
and the rest of the idea lands. See
[ADR 0050](https://github.com/lacodda/kilna/blob/main/docs/adr/0050-an-idea-is-a-concept-on-the-publications-board.md).

## What a cover is built from

**Idea.** What the cover says, in your own words and language. It is never
sent to a generator; it is what you write the scene from.

**Scene.** What the picture shows, in English, for the generator.

**Keep out.** What this scene must not show beyond the channel's bans, in
English: what the scene itself risks - a detail the song's lines invite and
the channel never shows, a word a generator's filter trips on. It belongs to
the idea: it comes into the constructor with the scene, and goes into the
negative of the cover and of the still drawn from it, after the channel's
bans and before your own words.

**Heroes.** Either the one the scene describes, or up to four cards of the
[canon](/kilna/guides/the-canon/). A card brings its description for a
generator - written from its facts - and, if you tick it, its pictures as
references. Press a chosen card to open it in the canon (v0.247); **Back**
returns to the cover. Only public cards are offered: a cover reads the public layer of
the canon and nothing else. A card with no description yet is not named in
the prompt; the tab says so, and the place to fix it is the card.

**Add a hero** puts another card after the ones chosen (since v0.254,
[ADR 0149](https://github.com/lacodda/kilna/blob/main/docs/adr/0149-a-cover-has-heroes-the-first-placed-by-the-frame.md)). The
first stands where the frame says, and everything the frame says of "the
hero" - its third, its size, how much of it shows, the title behind its head
- is said of the first. Each hero after it has its own place: a third, a
height, and a size against the first - *same*, *smaller* (a step behind) or
*far* (small, far behind). Until you change one of them, kilna puts it in a
third the frame leaves open and says so under it: not the first's, and not
the side a title beside the subject keeps free, however many heroes there
are. **Let kilna place** gives a
hero you placed back. The arrows move a hero up and down the list; moved
first, it stands where the frame says, and the one it changed places with is
placed by kilna again. The scheme draws every hero where the prompt puts
them, the farthest behind. A hero you place where the title goes is said
under the prompt, with what to move; so is a first hero who fills the frame -
a face up close, a detail - with others who have nowhere to stand beside
them.

With no card chosen, **The picture is of** says what the frame places: *a
person* the scene describes, *a thing*, or *nobody*. It decides the frame's
words. A person is "the hero", with a head a title can stand behind and a
chest it can cross; a thing is "the main subject" and has neither; a picture
of nobody places nothing and frames the scene - *a wide view of the entire
scene*, *the focal point sits in the centre*. A cover with no hero never says
*hero*, *head*, *chest*, *face*, *figure*, *eyes* or *skin*, in any block
(since v0.115; until then every frame said "the hero" whatever the picture
showed). Unset, the picture is of a thing.

**Frame.** Eight built-in layouts - an emblem on the right or the left, a
centre at full height, a hype poster, a title behind the head, a close-up, a
figure in the void, a split. Picking one sets the rest to its own: where the
hero stands on a three by three grid, how big (from small to past the edge of
the frame), how much of them shows (full figure to a detail), where the
title goes and at what depth. Each can then be moved on its own.

**Saved frames** (v0.173). **Save this frame as a preset** keeps the frame as
it stands - layout and every setting - under a name, as a brick of the
dictionary's **Frame composition** type. From then on it is offered after
the eight layouts in every constructor, drawn from its own settings, starred
on its brick and searched by its name; picking it copies the frame into the
picture, as picking a layout does. It is renamed, starred and deleted on the
[Styles](/kilna/guides/styles/) screen like any brick.

A frame is geometry: where, how big, how much shows, how the frame is
composed. It says nothing of what is in the picture - that is the scene's -
or of how it is drawn, which is the style's. The layouts used to add their
own motifs to every prompt (symbolic objects interlocked, splatters and
doodles around them, marks on the skin in a close-up); they do not since
v0.115.

**Styles.** The picture's style, the typography, the title's treatment and
the dressing - the small captions around the title - are bricks of the
[style dictionary](/kilna/guides/styles/), and the background is one of its
colours. A place asks for a kind of brick by what it is made of: the style is
an image style, the typography a lettering, the treatment a treatment, the
dressing a dressing. Each is chosen in [one window](/kilna/guides/styles/#choosing-a-style),
with the letterings written in this cover's own title and the channel's house
styles first.

A light, a look, a place, an angle, a pose, a lens and a grade are drawn as
pictures too, and until v0.266 the style's list offered them beside the image
styles. Each is a [layer](#layers-and-contracts) and is offered there, under
its own name; the same holds for a frame's and a scene's own style. A cover
that had one of them as its style has it in its layer since the update - or
has the style left empty, where that layer was taken already.

A chosen background is the picture's **palette and mood** - its colours set
the picture, and the scene keeps the place it describes - or, switched to
**flat ground**, the whole ground as the background's description says it: a
studio backdrop with no scenery. Palette is where it starts: a scene on a
street was otherwise told, two lines later, to have no scenery.

The background picker (v0.173) offers the channel's palette first, then the
dictionary's grounds in groups by their set, each swatch the colour itself.
A colour of the palette, or one typed as `#RRGGBB`, is kept on the cover as
a ground of its own - no brick is made for it; as a flat ground it is said
*perfectly flat solid deep teal (#0F4C5C), no scenery*.

**Title.** The words lettered on the cover are the song's, not the
publication's - "the song - clip" is a name for the catalogue. Write other
words, or tick *no title* for a cover of captions alone. A lettering letters
a title: on a cover with none it is left out of the prompt, and the tab says
so.

**Where the title goes** (v0.173): a cell of a three by three grid - a corner
holds a small label, an edge a block, the middle a line across - or a title
across the whole frame: **Vertical** along the side the hero leaves,
**Diagonal** rising from the lower left corner to the upper right,
**Scattered** letters over the whole frame, or a **Poster band** across the
top with a second line at the bottom. A title in the same corner as the
channel's mark is warned about.

**Depth** is apart from the place: **In front** of the subject, over it
where they meet; **Beside** it, on a part of the frame of its own; or
**Behind** it, the subject hiding part of the letters - then a band at the
top, the bottom or the middle is set huge, two fifths of the height, so what
is left still reads. Behind needs a subject: on a picture of nobody the stop
is shut, and a cover that has it anyway is told the title stands beside the
scene, with one press to make it so. A frame written before v0.173 reads as
it meant: *behind the head* is the top band behind the subject, *over the
hero* the middle in front of it.

**Colour of the title** (v0.173): **Auto-contrast** - off-white on a dark
ground, black on a light one, nothing while no ground is chosen - is where it
starts, as before; **Harmonious** takes colours from the picture's own
palette; **Own colour** is a swatch of the channel's palette or of the
dictionary's accents, or a colour typed. The colour is said once: through a
lettering's `{ink}` where its words have a place for it, else in the title's
own sentence - or a treatment's, where it has one.

**Title treatment** (v0.256): how the letters are worked, over whichever
lettering - thick brush strokes traced by offset outlines with paint running
down, solid letters cut from worn metal or stone, neon tubes, layered cut
paper. It is a place of its own under the typography, so a face and a
treatment are picked apart and any face can be worked any way; the prompt says
the face first and then *TITLE TREATMENT: …*, in the picture or in the title's
own prompt when it goes apart. Like a lettering it works a title: with no
title it is left out. The starter set ships four, and an assistant can
propose more, each with the sample it is drawn by (see
[ADR 0151](https://github.com/lacodda/kilna/blob/main/docs/adr/0151-a-title-is-treated-apart-from-its-typeface.md)).

**Captions.** A dressing names slots - `{brand}`, `{micro}`, `{num}` - and
each is filled with the cover's own lines first and the channel's card
second. A slot with nothing in either drops out of the prompt with the
phrase around it. The tab says which only for a slot the dressing cannot do
without: one written in `[square brackets]` is an offer, and an offer nobody
took is nothing to report.

**Accent.** The colour the composition and the lettering lean on, with the
words a generator is given for it: from the channel's palette, from the
**Accent** styles of the dictionary, or written by hand. An accent of the
dictionary may be a gradient - *Sunset gradient*, *Gold foil*, *Chrome* - and
the prompt then names every stop in order. A colour typed by hand is one
colour.

Since v0.207 an accent of the dictionary also brings its own words of what
it is made of and where it stops - *ACCENT: tactile fluorescent risograph
pink pigment (#FF48B0), applied strictly to secondary key details* - and the
prompt says them as the accent's line. The cover keeps those words with the
name and colours it copied; if they no longer name the colour the cover holds,
the prompt says the plain sentence below instead, never a colour the picture
does not have.

The accent is a colour - *used for highlights, light edges and key accents* -
unless **A flat disc of the accent behind the subject** is switched on, which
asks for the circle and draws it in the scheme. Off by default: five of the
eight layouts used to put that circle behind every picture with an accent.

**Mark.** A variant of the channel's mark - the status whose meaning fits the
song - where it goes (a corner, hidden in the picture, none) and how it gets
there. **Laid over** by default: a generator distorts a logo, so the mark's
own file is put on the final picture when it is exported. **Drawn**, its
description goes into the prompt and its file to the generator as a
reference. Hidden in the picture, it can only be drawn.

**Signature details.** The channel's card lists its signature details, each
with where it belongs - covers, frames, scenes - and whether it is on by
default. They appear here as switches, in the card's order. A switch starts
where the channel puts it, and the cover remembers its own. A detail goes
into the prompt as its template says it, in the generator's English; one
whose words are in the channel's own language is marked, left out, and named
among the tab's notes until its template is written in the channel's card.

## The constructor's two sides

**The left side is what the cover is made of**, one section open at a time
(v0.234). Every other section is a line: its name and what is chosen in it,
or a dash when nothing is. Pressing a line opens it and shuts the one before,
so the whole cover is read from top to bottom without scrolling, and the
section being worked in has the room. Which one is open is remembered for the
whole application, not per work: going over ten covers to change their
lettering, the **Lettering** section is open on each. In **Scene, look and
optics** a layer with nothing in it is one line too.

**The shortlist** stands over both sides, a row of squares beside the button
that gives the constructor the whole window (v1.0), under the card and on the
whole window alike. Each square is a starred idea: the picture that was made of
it, or, until there is one, its own colours and its number. The one the cover
is built from is ringed; a press on another builds the cover from that. Resting
on a square says the whole idea: what it says, its style and ground, its
layout, its hero and its layers. What does not fit is past the edge, with an
arrow at each end that has more.

A picture is of the idea that was in the constructor when it arrived, and stays
its picture when the next idea is taken in - so a round of ideas, each sent to
the generator, is chosen from by what came back.

**The right side is what the cover gives**, in one scroll. The prompt stands
over it as one line: **Copy all**, how it begins, whether it changed since it
was last copied, and the button that has it checked - Studio's action that
reads the built prompt for contradictions and answers in the chat. Nobody
reads a prompt on its way to a generator, so its blocks come out only when
asked for: a press on the line shows them below at their full length, each
copied on its own, with your own words for it, and another press puts them
away. When a second prompt letters the title, its copy button is on the line
beside the first. A cover written before the constructor shows its prompt
always: it is the field it is written in.

Under the line stand what the prompt leaves out and why, what came back from
the generator, and the sketch of the frame - the sketch first while there is
no picture. On a wide window the last two stand side by side.

**What came back** is shown large: the cover, or the picture that has just
arrived. The others are small beneath it, and a press on one shows it large,
where it can be made the cover or removed. A press on the large one opens it at
full size (v0.173), where the arrows walk through them all, **Esc** closes it
and **Make it the cover** chooses it. Any of them can be copied and dragged
out of the window, [as every picture can](/kilna/guides/files-and-covers/#any-picture-anywhere). Pictures are dropped onto the panel,
pasted with `Ctrl+V` anywhere in the tab, or picked from disk.

**A cover to redraw** (v0.147). The brush beside the switch marks the
work's cover as one to redraw - the mark **Cover to redraw** every shipped
profile has, which the [Catalogue](/kilna/guides/the-catalogue/) filters
by. While it is raised the tab says **To redraw**; its cross takes the mark
off once the cover is new.

The button at the end of the Ideas and Constructor switch gives the constructor the whole window, as
the text editor's does; **Esc** brings it back to the card, with everything
in it as it was. The arrows there, and <kbd>Alt+PageUp</kbd> and
<kbd>Alt+PageDown</kbd>, go to the work before or after in the list the card
was opened from, and the next one comes up on the whole window too (v0.235):
a round of covers is gone through without leaving the constructor. The
catalogue [drawn as covers](/kilna/guides/the-catalogue/#rows-or-covers) is
where such a round starts.

The frame's layouts are searched, a starred layout comes first on every
work, and **No frame** clears the frame in one press. How big the subject is
and how much of it shows are two scales of named stops; the second starts at
**No subject**, a picture of the scene alone. **Scene, look and optics**
holds a place per layer the craft makes - look, environment, angle, pose,
lighting, optics, grading - each chosen in the same window as the style,
starred styles first, opening on the one chosen, with what the contract says
beside the place.
The **Lettering** section says everything about the words in one place: the
title, where it goes and at what depth, whether a second prompt letters it
and whether its room is kept, its colour, and the typeface.

**From neighbours** (v0.173). After the starred ideas, past a line, the
shortlist has a square for each cover the publications made from the same song
offer and that is not yet copied here - one press builds this cover from one,
as on the board.

## Layers and contracts

Since v0.134 a cover holds, beside its style, lettering, dressing and ground,
nine **layers** - each a brick of the type of its own name: composition,
environment, look, pose, angle, layering, lighting, optics and grading.
Studio ships the light, the lens and the grade (*Window light*, *Golden
hour*, *85 mm portrait lens*, *Macro lens*, *Bleach bypass*, *Black and
white*, and more); the pickers for all nine come with the next version of
the constructor.

A brick can carry a **contract**: what the picture must be for it to apply
(`needs` - `subject:person`, `crop:min:bust`, `scenery:yes`,
`title:present`), what it brings (`provides` - `color:mono`,
`camera:moving`) and what it cannot stand beside (`conflicts`). Crops run
detail < head < bust < waist < full, so a pose that needs the hero to the
waist does not go into a head-and-shoulders picture. One rule reads every
chosen brick in its order - the style, the ground, the layers, the
lettering - against the picture's tags and what the bricks before it
brought. A brick the picture cannot take is **left out of the prompt and
kept in the cover**: the constructor says which and why, with one button
that makes the change letting it in - show more of the hero, make the
picture of a person, take the ground as a palette, or take the brick that
stands in its way out. A monochrome style (`color:mono`) with an accent is
selective colour: the accent is the one colour in the picture.

New rules are data: tags in a set, a pack or a style of your own - set in
the open style since v0.175 - never code. A problem names its place by the
type's word, *Lighting* rather than `lighting`.

## The frame and the prompt agree

The scheme on the stage is the frame the prompt asks for, drawn: the
subject's box - a figure for a person, a shape for a thing, nothing for a
picture of nobody - the title's blocks, the accent's disc when it is asked
for, the mark's corner. Both are
written from the same numbers on the Rust side - the part of the frame kept
for the title is one rectangle that the blocks are drawn in and the sentence
"keep the left 40% of the frame free" is written from. A test runs every
combination of layout, title place, size, crop, position and shape against
it. See
[ADR 0049](https://github.com/lacodda/kilna/blob/main/docs/adr/0049-a-cover-is-a-concept-its-prompt-is-built-from.md).

The shape is the release's: YouTube's 16:9, Shorts' 9:16, a streaming
service's square. A work that goes out in two places shows both shapes; one
it does not go out through yet is offered and said to be so.

## Where it goes out sets the title

The place a cover goes out to can say how its title is set (v0.255): the band
it stands in - the top, the middle, the bottom, or where the frame puts it -
what the place cuts off or covers, the most lines a long title breaks into,
its smallest letters and how its lines run. You say it once, on the door, in
**Settings → Profile**, under the kind's **Cover title**; the line under the
shapes on the stage says what holds for the shape shown.

Every cover prompt of that shape keeps it. A title place outside the band
moves into it - a corner in the top band keeps its corner, anything else
becomes the band's line across the frame - and the place you picked is kept on
the cover for its other shapes; moved onto the rows the hero stands in, the
title stands in front of them. What the place cuts off is kept out: the
title's part and the mark's corner are fitted inside what is shown, the prompt
says in a *SAFE AREA* paragraph that the title, the hero's face and anything
to be read stay out of the rest, and the scheme dims it. The title's sentence
ends with the rules: *Break a long title into up to 3 lines rather than
setting it smaller. Centre its lines.*

A cover of one shape goes out to every door of that shape, so it keeps the
strictest rules of them: the most cut off of each side, the fewest lines, the
largest smallest letters. Two doors of one shape that set the band or the run
two ways are refused when the profile is saved.

A tall cover's title stands in the middle band unless its door says
otherwise: it is the one band a feed's crop leaves. Shorts ship saying the
middle band, three lines and centred lines; nothing says what a feed cuts off
until you do - kilna does not know a platform's numbers and does not guess.
See
[ADR 0150](https://github.com/lacodda/kilna/blob/main/docs/adr/0150-a-place-sets-its-covers-title.md).

## The prompt

Three blocks, each copied on its own or all at once:

- **picture** - the frame's shape, its framing in one paragraph (where the
  subject stands, how big, how the frame is composed, the accent, the part
  kept for a title), the style, the heroes, the scene, the ground, the
  details, the mark when it is drawn, and the title with its lettering, its
  treatment and dressing. One hero is said as *HERO:*; with more, each after the first by
  its place - *SECOND FIGURE, in the centre of the frame, vertically centred,
  a little smaller than the hero, a step behind: …* - and one sentence says
  the pictures handed over are of the hero and the figures, in the order they
  are named;
- **negative** - what every cover keeps out, the channel's bans for pictures
  and every hero's, what the scene keeps out, and your own words;
- **typography** - only when *the title as a second prompt* is on: the
  picture then asks for no text and keeps no part of the frame for a title,
  and this block is an edit of the finished picture that letters it. **Keep
  the title's place clean in the picture** puts the sentence that keeps it
  back into the first prompt.

The tab warns when the title and the channel's mark are both sent to the
same corner.

How a prompt reads is held to the letter: sixteen pictures - with a hero,
two heroes, a thing, nobody, a disc, a title apart, a frame, a scene, a
slanted title in its own colour on a ground of its own, a short whose place
sets its title, a title worked by a treatment - are kept whole in
the repository and compared on every change, so a reworded sentence shows as
a difference to read before it ships.

Under each block, **your own words** for it, added at the end as written. A
cover written by hand before the constructor existed is exactly its own words,
and nothing is added to it until you choose something on the left.

Every quotation mark in a built prompt is a plain one: *TITLE: the words
"Harbour lights"*. A generator draws the marks it reads, and guillemets or
curly quotes around a title - or around a sign the scene names - came out on
the picture beside the letters. Whoever wrote the part they stood in, the
title, a brick, the channel's captions or your own words, they reach the
generator as `"`. A cover written by hand keeps its marks as
you typed them.

Copying keeps the prompt on the cover: what the picture was drawn from stays
with it if the channel's card or a style changes later, and the tab says when
the prompt has moved on since.

## Files to hand over

The heroes' pictures, the mark's file when it is drawn, the style's
references: each goes to the generator's page from here (v0.247). Drag it
out of kilna onto the page with the mouse, or press the copy button under it
and paste it there; the folder button beside it shows the file, for a page
that only takes uploads. Pressed, a picture opens large, and the arrows walk
the rest. A hero's picture says whose likeness it is, and the heroes'
pictures come in the order the prompt names the heroes: hand them over in
that order.

A generator takes so many pictures with one prompt. Say how many yours takes
in **Settings → Profile → Pictures your image generator takes**, and the list
shows *5 of 4 the generator takes*; past the limit the tab says so under the
prompt, and the place to fix it is a hero's **Hand over the card's pictures**.
Not said, kilna counts nothing against it: it does not know your generator,
and a number it made up would read as the truth about it.

## What came back

Drop the generator's pictures onto the **Result** panel, pick them with
**Add a picture**, or paste one with Ctrl+V. Each arrives as a candidate.
**Make it the cover** chooses one: it becomes the release's preview - the
picture the catalogue, the calendar and the card's header show - and the
cover it replaces is a candidate again. Undo takes the choice back.

**Export** saves the cover for the platform, with the mark laid over it in
its corner when the mark goes on that way.

## The frame of an audio release

An audio release's [frame](/kilna/guides/files-and-covers/#the-frame) is
built from its cover by default: the same idea, hero, style, ground and mark,
no title and no dressing, in a layout of its own if the cover's does not suit
a picture with nothing written on it. The still's text is your own words
about what it shows, and is said with the scene. **Own scene** keeps the still as you write it, whole - the way every
frame written before v0.88 stays.

Since v0.174 the frame's layout has three states:

- **as the cover's**;
- **its own**;
- **No frame**: no built frame where the cover has one, so the still is
  staged by its scene and its bricks alone.

**As the cover** goes back from either of the last two. The labels follow
what the picture is of: *Where the thing is* and *Of the thing* for a thing,
and a title *behind the subject* rather than *behind the head*.

**Accent and background** gives the frame its own accent, or none. It also
gives the frame its own ground, from the channel's palette or the
dictionary, taken as a palette or flat. With an accent there is a disc of its
own too (v1.36): on or off behind the frame's subject, whatever the cover has.
Each stays the cover's until you
change it here. A ground of its own makes the frame's bricks its own,
because the bricks are kept as one set. **As the cover** gives them all
back.

The tab is laid out as the cover's is (v0.234): one section open on the left,
the others a line each; on the right the prompt as one line with its copy
buttons - all of it, and the loop on its own, which is a message apart - and
under it, in one scroll, the sketch of the frame and what came back.

What came back for the frame can be picked from disk, dropped from a folder
onto its panel, or pasted with Ctrl+V anywhere in the tab. It is shown large,
and a loop plays there. A press opens it full size, and a loop plays with its
controls, over and over. See
[ADR 0093](https://github.com/lacodda/kilna/blob/main/docs/adr/0093-a-frame-says-none-a-scene-stages-itself-a-parcel-names-its-bricks.md).

## Movements in the loop

A frame's loop is built from **movements** of the dictionary's Motion branch
- up to five - read by their contracts like any brick: a camera push-in stays
out of a frame whose camera holds still, a blink out of a picture of a
thing. The loop says the kept ones in their order, then the person's own
words for what moves: `LOOP (6 s): rain falls...; the subject blinks...; a
curtain stirs.` A frame can also hold its own subject, hero, bricks, accent
and ground over the cover's; whatever it leaves empty is the cover's.

Since v0.136 the Frame tab picks them: **Add a movement** lists the ready
movements of the Motion branch, starred first, up to five. The arrows on a
chosen movement move it a place earlier or later in the loop (v0.174). One that moves
the camera says so while the camera holds still, and the frame says why it
is left out with the one change that lets it in. The frame's layout uses the
same list, scales and **No subject** as the cover; **Own bricks** gives the
frame its own style and layers, starting from a copy of the cover's, and
switching it off draws the frame in the cover's again. What came back - a
still or an mp4 loop - is kept among the work's files.

## A scene of a clip

A scene of a clip can take a built frame too, in its drawer on the
[board](/kilna/guides/scenes/): the cover's layouts without a title, written
around the scene's picture block in the clip's style, with the characters the
scene is about as its heroes. Until a layout is picked the scene's blocks are
copied as written.

Since v0.134 a scene has its own bricks over the clip's style - its light,
its pose - and its own movements, written as the shot's loop, as long as
the shot.

Since v0.174 the drawer sets all of it; before, only an agent could:

- **The shot is of**: *as its cast says* (a person when the scene names a
  character, a thing otherwise), *a person*, *a thing* or *nobody*. A shot of
  a thing or of nobody draws none of the characters it names, and none of
  their bans.
- **A flat disc of the accent** of its own, where the clip's cover has an
  accent.
- **Own bricks**: style, layers and a ground, taken as a palette or flat. A
  place left empty is the clip's.
- **Movements of the shot**, in their order.

The built still and the built loop are shown with a copy button each.
