---
title: The assistant
description: How the AI panel works in kilna — it runs through your own Claude Code installation, a run belongs to its chat rather than to the screen you were on, and you can leave it working and come back.
---

kilna has a panel on a work's card that talks to an assistant about that work,
and a button in the title bar that opens the same conversations from any
screen. It does not carry a model of its own: it runs the
**Claude Code** CLI you have installed, under your own subscription and your
own session. If you have not installed it, the panel says so and everything
else in kilna carries on working.

The buttons above the composer come from your profile's prompts — *Critique the
lyrics*, *Suggest a title*, whatever the profile defines. Each one is a
template filled in with the work in front of you, so the same button means the
right thing in a music profile and in a novel one. Pressing one in the panel
does not send anything: it fills the composer with the rendered prompt, so you
read — and edit — exactly what is about to be sent and paid for. Enter does the
sending. See [The profile document](/kilna/reference/profile-document/) for how
the templates are written.

Typing **`/`** in the composer opens the same actions as a list you can filter:
a few letters of the name, arrows to move, Enter to choose, Escape to close. It
does what the button does — fills the composer — so the shortcut never means
something different from the thing it is a shortcut for. Matching is by word
starts, so `lyr` finds *Critique the lyrics*; a `/` anywhere but at the very
start of an empty composer is just a slash, because paths and dates have them
too.

The same actions appear a third time, on the work's **Overview** tab, where they
behave the other way round — see [Actions without the
panel](#actions-without-the-panel).

## Actions without the panel

Reading the prompt first is right when you are in the panel and the answer is
the point. It is in the way when you are working on the piece itself and simply
want the thing done.

So the profile's actions sit on the **Overview** tab as well, and there a click
starts the work immediately. Nothing opens, nothing waits for you: kilna says
which action went and leaves you where you were. Only the actions for the
work's kind are there — a critique of lyrics is not offered on a video,
because the profile says which kinds each action is for.

Beside every button is an **eye**. It opens exactly what the click would send:
the message with the work's text filled in and the instruction kilna appends,
and the method the run is briefed with. It is the same text, composed by the
same call — the preview and the run cannot part. From there you can also hand
the run **reference files**: paths, one per line, or chosen with the file
dialog. They are named in the message with an instruction to read them first,
and the run is given leave to read their folders; a path that is not a file is
refused in the preview, not by a run ten minutes later. **Start** sends it.

They sit under the text on the **Versions** tab too, and there they are about
the revision you have open — not whichever is current. The template reads that
revision, and what comes back is bound to it: a score applied from that chat is
a snapshot of that revision, a critique kept as a version says which revision
it discusses and is shown beside it. The line over the buttons names the
revision, so there is no guessing which text a critique read.

Each one gets a **chat of its own**, named after the action and the work —
*Critique the lyrics · Harbour lights*. The action's word in the name is said
in the window's language, like the button that started it, in chats made
before v0.118 too; the rest of the name is what it was about, as written. It never lands in a conversation you
already have going, for two reasons: it would bury the answer under someone
else's subject, and it would hand the action that conversation's session as
context, so the reply would be shaped by whatever was being discussed.

While an action is working, its button says so and cannot be pressed again. The
same action on the same work will not start twice at once — and that holds even
if you close the card and open it again, because it is the run itself that is
remembered, not the screen. Another action on the same work, or the same action
on a different one, is a different thing and starts normally.

When it ends you are told wherever you are, with a link straight to the chat
holding the answer. A run you stopped by hand says nothing — you already know.

What comes back is an answer in a chat. The assistant never writes to your work
itself — **Insert as version** is how an answer becomes a version, and an action
that proposes a score puts the numbers in front of you with a button. You press
it, or you do not.

## Asking for many at once

The same actions are offered in the
[catalogue](/kilna/guides/the-catalogue/). Tick the works you mean and the bar
that appears carries the profile's actions next to **Delete** — a click asks
that action of every ticked work.

Each one becomes exactly the task a click on its own card would have made: its
own chat, its own answer, applied by you the same way. Nothing is done in bulk
except the asking.

Only so many runs happen at a time - three, unless
[you say otherwise](#the-assistants-settings) - so a larger batch **queues**. kilna tells you
what it did with it — *"3 started, 37 waiting for a free slot"* — and a bar
across the top of the window counts down what is left, from whatever screen you
are on. **Drop the queue** clears what has not started yet; runs already going
are left alone, since their answers are already half paid for. Stop those from
the panel, one at a time, if you mean to.

A work already running that action is passed over rather than asked twice, and
so is one already waiting in the queue. That is why the number kilna reports
back can be smaller than the number you ticked.

The queue lives only as long as the application. Closing the window with works
waiting does not drop them: the window goes behind the tray and the queue
carries on (see [Closing the window while it works](#closing-the-window-while-it-works)).
Quitting kilna drops what is still waiting. Nothing has been asked of those
works yet, and an application that spawned forty processes on startup for a
session you had finished with would be worse.

## When it stops to ask

An action can come back with a question rather than an answer — it needed a
decision only you can make. That is the one thing about walking away that could
go wrong: the question would sit in a chat you are not looking at, and the work
would sit with it.

So it does not sit quietly. A banner appears above whatever screen you are on —
*the assistant is waiting on you in …* — with the chat one click away. It stays
until you answer or dismiss it, because it is asking for a decision and a
notification that fades is not. **Answer** opens the chat; **Nothing is needed**
clears it. Saying anything in that chat clears it too: replying *is* the answer.

The chat lists mark a waiting chat as well, in the card and in the dock.

kilna works this out two ways. Every action asks the assistant to end with a
marker when it needs you, and — because an instruction can be ignored — the last
lines of the answer are read for a question as well. That second reading errs
towards asking: a banner you dismiss with one click costs a glance, a question
you never noticed costs the hour the work stood still. Only actions are read
this way. A question you asked yourself in the panel is already on your screen.

## An action's method

A message with placeholders says *what* to do. How it is done — the role the
assistant takes, what it checks and in what order, the shape of the answer,
what it must never say — is the action's **method**: a markdown document of
its own, shipped with the profile and edited in Settings beside the message.
It reaches the model as a system instruction on every turn of the chat the
action opened, so a follow-up question in a critique chat is still answered
by the critic.

Studio ships two: a critique of lyrics in blocks — rhymes, images, structure,
singability, fit with the craft's DNA — with a section on the craft's DNA
written to be rewritten for your own project; and a way of judging finished
work along the profile's axes. The other profiles ship the second. Rewrite
them in **Settings → Skills**; the key of an action stays fixed, because a
running task and its chat are recognised by it. An action can also be added
there, or removed.

What holds for every action - whose editor this is, the language to answer in,
what never to praise - need not be said in each. It is written once, at the top
of **Settings → Skills** as **Who answers** (since v1.39; the profile's
[persona](/kilna/reference/profile-document/#persona)): every run is briefed
with it before the method, and so is a question you type. **What a run is
handed** under it reads it back with the methods a typed question has at hand.

A question typed on a work's card is told of the work (v1.38): its title, kind
and status, its filled fields and its text - the current version, or the one the
chat was opened on. The other texts it has are named and not sent, so the
assistant can ask for one. A text is read anew at every question: rewrite a verse
and ask again, and the answer is about the new one.

**Goes with the question**, over the box, says all of it and lets you change it
(since v1.39). The text and the methods go until you press them away. The work's
other texts, the works beside it in its collection and the canon are offered with
a plus, and go once pressed. Beside them stands about how many tokens that is in
all; each part says its own under the pointer. A chat keeps what you chose for the
questions after it. The chat of an action asks nothing: its message carries what
the action needs.

It has the methods too. Ask to *score this
the way we do*, and the assistant reads the scoring method of your profile
before it answers. It is given those for the kind of work the chat is about,
written out for the one run and removed after it; your own Claude Code is not
touched. A method it read is named under the question, so you see it was answered
your way. The answer stays in the chat: to have marks offered as a score, press
the button.

## Skills

Since v0.126 the profile's actions are its **skills**, and they have a section
of their own: **Settings → Skills**. A skill is one of two things:

- **a button** - the window offers it on a card, the panel, the storyboard,
  wherever its scope says - with the message it sends and its method;
- **a method only** - a playbook the assistant and agents read, never a
  button on a card. Turn off **Show as a button in the window** and the
  button goes; its message is kept for the day it is turned back on.

The list is grouped - writing, critique, scoring, video, cover, styles,
canon, release, workflow - and each row says the skill's key, its name, the
trigger it is reached for (`when`), whether it is a button or a method, the
kinds it is for, and where it stands against what kilna ships: **Standard**,
**Changed**, **Update** (a newer version waits beside yours) or **Own**. Find
one by a word of its key, name, trigger or method, and narrow by kind, by
what it is about, by button or method, and by where it stands.

A row opens into the whole skill: its name, description and trigger, its
group, kinds and scope, its [model](#the-model-of-a-skill), what it answers
with - every one of the eleven
things a skill can be about and every answer kilna reads - the button switch
and the message, and the method. **Preview what the assistant is handed**
shows the method and the shape of the answer said with the profile's live
words: a score names every axis with its rubric. **Reset to the standard**
puts back what kilna ships, **Duplicate** copies the skill under a free key,
and the set can be exported to a file and imported from one - a skill with a
key the profile has replaces it, one it does not have joins at the end.
Everything is part of the profile's draft and saved by the same bar as the
profile.

Since v0.181 the section works on that draft throughout. The preview is
said from the profile as it stands in the editor, saved or not: rename an
axis, and the preview of a scoring skill names the new one before you save.
A skill is moved within its group by dragging its grip, or with **Alt+↑**
and **Alt+↓** on the row; skills a filter hides keep their places. The method
is written in an editor that marks what it names: a tool of kilna's
(`` `catalogue` ``, `` `propose_cover` ``) shaded, another skill of the
profile underlined, headings, bold and code as markdown shows them. The
braces button beside it lists what a method can name - what an agent reads,
what it proposes through, what it records what happened outside kilna with,
the profile's other skills - each in one line, and puts the name in at the
caret.

### The model of a skill

Marking two hundred songs and taking one apart are different work, and need not
be done by one model (since v1.39). A button's **Model** is the one in
**Settings → Assistant** until you say otherwise: the newest **opus**,
**sonnet** or **haiku**, or one by its full name. It holds for every answer in a
chat the button opened, and its name stands at the skill's row.

The line under it says what that comes to: how many times the skill ran in
thirty days, and the average price and time of a run on each model that
answered. Runs from before v1.39 did not keep their model, and stand apart as
*model not kept*.

A shipped skill you deleted is not lost: **Shipped entries you deleted** at the
foot of the section lists them, and **Bring back** puts one back where it
ships, as an edit an undo takes away. The same list stands under **Settings
→ Profile** for the other shipped lists.

Since v0.128 every shipped skill says **when** to reach for it, in both
languages, and has a method; and each craft ships a **playbook** of its
whole cycle - a skill that is a method only, naming the other skills in
order: Studio's `song-workflow` (idea, lyrics, judgement, sound, singing,
going out) and `ai-video-pipeline` (plot, board, prompts, cover, release),
and `novel-workflow`, `podcast-workflow` and `blog-workflow`. An agent asked
to take a work all the way opens the playbook with `guide` and follows it.
Since v0.144 every craft with a canon also ships two playbooks of the canon:
`canon-onboarding` - an interview, or a pasted description, turned into the
passport and the first cards as one proposal - and `canon-curate`, which
reads the canon card by card in parts and proposes the merges, moves,
retirements and summaries it needs.
None of the shipped methods names an author, a project or a path: what is a
channel's own - who sings, the world, the words already spent - is read from
the canon and the register of the space.

A newer version kilna ships of a skill you changed waits at the head of the
section, field by field, to keep or take, and the count of what waits is
beside the section's name - see
[the profile document](/kilna/reference/profile-document/#where-the-vocabulary-lives).

Where an action is started from the panel's composer, the method does not
ride along: the composer is for reading the message before it is sent, and
the message is all that goes. Start the action from a card to have the
method with it — the eye on the card shows the method too.

An action is refused before it opens a chat when it would send a hole: a role
the work has no version in yet (*“Harbour lights” has no Plot yet: write it
first*), a donor the work is not made from, a scene action started without a
scene. And a template cannot lose the placeholder that carries the text
without Settings saying so at save — see
[the profile document](/kilna/reference/profile-document/#template-placeholders).

## Actions that come back with a score

Most actions answer in prose and you decide what to do with it. An action can
also ask for something kilna knows how to act on — the profile's `score` action
does, and any action can by declaring `"produces": "score"`.

The instruction kilna appends names the axes as your profile defines them —
label, the question each asks, the marks of its rubric, its weight — and the
tiers with what the total means, so the model judges by your rubric rather
than by its own idea of a hook.

Such an answer arrives with the numbers laid out under it, axis by axis, with
the assistant's one-line reason and a button that applies them. Applying writes
an ordinary score — same snapshot, same history, tied to the revision the
action was started on (the current one, from the overview), carrying that
reason as its note. Nothing marks it as machine-suggested, because once you
have pressed the button it is your score.

An action can also produce a **version**: `"produces": "version:critique"`
offers the whole answer as a version in that role, with the same *Insert as
version* button an agent's proposal gets. Studio's critique does, so a
critique is kept beside the text it read rather than lost in a chat.

An action can produce **words** for the
[register of repeats](/kilna/guides/the-register/): `"produces": "words"`
offers what the answer found as a package kept word by word. Studio's
**Neighbours in meaning** does. It reads the lyric beside the register
(`{register}`) and beside the few works whose words stand closest to it
(`{neighbours}`), says which lines repeat a spent image in other words and
which works say the same thing, and proposes the links: the meaning, the
works it is in, and the line that says it in each. The register catches words;
this is the check for meanings. Studio's critique and revision read
`{register}` too, so a banned word is a finding rather than a suggestion.

An action can produce **what a work is filed under**: `"produces": "properties"`.
Studio's **File it away** (since v1.39) reads a finished lyric and proposes its
title, tags, tier, mood and collection, each as it is and as it would become,
with the reason above. Untick what you do not want and apply the rest; one undo
takes all of it back. How finished the song is, its star and its day in the plan
are yours to say and are never proposed by it.

An action about a style — `"scope": "style"`, started from the
[dictionary](/kilna/guides/styles/) — produces a **description**:
`"produces": "description"` keeps the whole answer as the description of the
style it was started on. It is the only thing such an action may produce, the
way an action about a comment reads one or drafts its reply: an answer with
nowhere to go would be a button that ends in a copy and paste.

If the answer judged an axis your profile does not have, or skipped one it does,
the panel says so rather than quietly dropping it. A proposal that only half
fits is still worth applying — but not without knowing.

## Actions on the board

A kind with a storyboard — Studio's *Video* and *Short* — has its actions on
the **Scenes** tab as well, above the board, and an action can produce
**scenes**: `"produces": "scenes"` asks for the whole board, and the answer
comes back as the same proposal an agent's `propose_scenes` makes — the board
as a table, every block under it, **Replace the board** under that. Studio
ships three:

- **Plot from the source** reads the lyrics of the song the video is
  [made from](/kilna/guides/made-from/) and writes the plot — kept as a
  version in the `plot` role. A video made from nothing is told to link its
  source first.
- **Storyboard from the plot** reads the plot, the context and the board as it
  stands, and proposes the board: sections, kinds of shot, descriptions — no
  prompt blocks, those come per scene.
- **Prompts for the scene** sits on each row of the board. It reads the
  context, the board for continuity and the scene itself, and proposes the
  scene's prompt blocks as a **revision** — only that scene, only the blocks;
  the rest of the board is not touched. Scene 2's prompts can be written while
  scene 1's are still going.

An empty board is an entrance to these, not an empty tab: it says to write the
plot and the context and let the action draw the board. When an answer's block
cannot become a proposal — a kind of shot the profile does not have, a
revision that numbered another scene — the chat says why under the answer
rather than showing nothing. The methods behind the three are in **Settings →
Skills** like any other, and the words they use — the kinds of
shot, the blocks — are the profile's own.

The rule underneath is the same one everywhere in kilna: **the assistant
proposes, you apply.** It is never given a way to write to your workspace, which
is why a proposal is something you read before it becomes a fact.

## Chats

A work can carry several chats — one per question worth keeping apart. The
row of chips above the conversation switches between them; **+** starts
another, and the menu next to the chips renames or deletes the open one.
Deleting a chat is one of the few truly irreversible acts in kilna, and it
asks first.

A chat does not exist until something is asked in it: the first message
creates it, and an unnamed chat borrows its first question as its name.

The dock lists every chat of the space. An agent's chat on a work - the
one its proposals land in - is named there by the work, with the agent under
it; on the work's own card it keeps the agent's name. Past a dozen chats a box
at the top of the list finds one by its name, its work, its first question or
the agent.

Answers render as text with formatting — headings, lists, code. Every code
block carries a copy button, and every answer has one for the whole reply.
The header shows what the open chat has cost so far, summed from what each
of its runs cost, a run that failed included. Beside it is what the runs have
cost today and this week, every chat's together; see
[What the runs cost](#what-the-runs-cost).

**Insert as version** on an answer keeps it properly: the answer becomes a
version of the work, under the role you pick, exactly as written. It does not
become the current version unless you say so — an answer worth keeping is not
yet an answer worth standing behind. The assistant itself never writes to
your data; this button is you doing it.

Before you keep it, the dialog shows what the answer changes: the answer
against the version it would follow in the role you picked — the version the
chat was started on when it is of that role, otherwise the one that stands for
the role (the current text, the style prompt marked main). Lines it brings in
are on green, lines it drops are struck through on red, and the count of each
sits above. Pick another role and the comparison follows it; a role with
nothing in it yet says the answer would be its first version.

**Save as Markdown…** in a chat's menu writes the whole conversation to a file
you pick: each question and answer under its heading, what an answer proposed
and what became of it. It is the same page the workspace's
[export](/kilna/reference/data/) writes for every chat into `chats/`.

### The workings

What kilna wrote and what a run did on the way are kept to one line over the
answer: the action whose prompt was sent and how many tool steps it took. The
line opens to the whole prompt and every step, and while a run is going the
step in hand stands beside it. A question you typed is always shown in full,
and so is an action's prompt you edited before sending: those are your words.

To have every line open, turn on *Always show prompts and tool steps* in
**Settings → Assistant**. It is kept on this computer, for every space.

### Starred answers

The star at the foot of an answer marks it as one to come back to; press it
again to take the star off. The star beside the cost in the panel's header
swaps the chats for the starred answers, newest star first, each with the chat
it was said in — and in the dock, the work. Choosing one opens its chat on
that answer, ringed. On a card the list holds the answers of the card's own
chats; the dock holds every chat's.

## What the runs cost

Claude Code prices every run it makes, and kilna keeps the price on the run:
the figure under an answer, the chat's total in the header, and the day's and
the week's beside it. A run that ends in an error is priced too, since the
tokens were spent all the same; a run you stop by hand reports no price, and
none is made up for it. On a subscription the price is what the run would
have cost through the API, a measure of how much was asked rather than a bill;
paying by the token, it is the bill.

The day and the week are yours, not the clock's in some other place: today is
counted from your midnight and the week from your Monday.

**A weekly budget is soft.** Click the day's and the week's figures to set
what a week of runs may cost, or **No budget** to take it away. Nothing is
refused for crossing it. The week's figure turns red, the
[history](/kilna/guides/the-history/) gets one line the first time the week
goes over, and kilna says so once, as a message in the window or, when the
window is not in front, as a notification. Raising the budget and going over
it again is said again; the same crossing noticed by the next run is not.

## From anywhere

The assistant's button in the title bar, beside the bell, carries a badge
while runs are in flight, and opens the assistant in
[the dock](/kilna/concepts/the-interface/#the-dock) (v1.29) with every chat of the space - the ones about
works and the ones about nothing in particular. **New chat** there starts a
conversation that belongs to no work; a chat about a work links back to its
card. Ask something and go on working beside it, or put it away: the badge says when the
answer has landed.

The conversation stays as you go from screen to screen. In a narrow dock the
list of chats and the open chat take turns: **Chats** over the conversation
leads back to the list. The same button, `Ctrl+J` or the cross puts the dock
away.

It is also what tells you an action from a card has finished, and the **Open**
on that message takes you straight into the chat holding the answer.

**When the window is not in front** (hidden behind the tray, minimised, under
another program) a message inside it would come and go unseen, so the system
says it instead: a notification, and a click on it brings the window back on
the chat. Out of sight, a question you typed before you looked away is told
too, not only an action. One run ending is told the moment it ends; a batch is
told together, as soon as its last run is over and at most a minute and a
half after the first of them, so forty answers are a few notifications and
not forty.

While runs are going the number of them sits on kilna's icon in the taskbar,
as it does on the assistant's button.

## A run belongs to the chat

Asking something starts a **run**. The run belongs to the work's chat, not to
the screen you happened to be on when you asked: you can leave the card, open
another work, go to the calendar and come back. The run keeps going, and the
panel picks it up where it is.

That also means nothing is lost when you look away. Everything a run says is
stored as it arrives, so coming back replays what happened rather than showing
a gap — the same view you would have seen had you stayed.

## Watching one work

While a run is going the panel shows what it is doing rather than a spinner:

- the tools it uses, one line each, with the telling argument — the file being
  read, the pattern being searched for;
- blocks of the answer, as they arrive.

The reply lands in the chat when the run finishes, with what it cost and how
long it took — the two facts the CLI reports about a finished turn, under the
answer it belongs to.

**Stop** ends a run. What it had already said stays — a stopped run is a short
answer, not an erased one. Stopping is not instant: if the answer arrives in
the moment between the click and the process ending, kilna keeps the answer
rather than throwing away something you can read.

## Several at once

Up to **three** runs can be going at the same time, until you change it in
**Settings → Assistant**. Each one is a separate CLI process costing a few
hundred megabytes, so the limit is about your machine rather than about
queueing: asking for one more is refused with a sentence saying so, and nothing
is sent.

## Where a run starts

A run is a process, and a process starts somewhere. kilna starts every run in
a dedicated `assistant/` directory next to your workspace, kept empty on
purpose: everything the assistant should know about a work arrives in the
prompt itself, so there is nothing for it to find on disk — and a run that
decides to look around sees an empty folder rather than kilna's own files.

This is a default, not a sandbox: the CLI's tools can still read a file by its
full path if you ask them to. Files a run creates land in that same folder,
where you can inspect or delete them; kilna never reads them back.

## The assistant's settings

**Settings → Assistant** holds what you decide about the assistant on this
workspace. Each saves as you answer it.

- **Claude Code** says which version answered, or why none did. **Check again**
  asks at once: this is where to come straight after installing it.
- **Model** is a name as the CLI takes it - an alias such as `opus` or `sonnet`,
  or a model's full name. Left empty, a run starts with what Claude Code itself
  is set to. kilna does not keep a list of models: the CLI knows which exist, and
  answers a name it does not know in the chat, in its own words.
- **Runs at once** is from one to eight. A higher number has room at once, so
  what waits in the queue starts straight away. A lower one stops nothing that
  is going, and starts nothing more until there is room under it.
- **What a run reads** has two answers. *Only its prompt* is the empty folder
  above. *The work's files too* gives a run on a work the work's
  [folder on disk](/kilna/guides/files-and-covers/#the-works-folder-on-disk) and
  the folder of what is attached to it, and tells it where they are - at every
  turn, follow-ups included. It is told to change nothing there. The preview of
  an action names the same paths before you start it. A run that
  [reads the web](/kilna/guides/the-conception/) never gets them, and a chat about
  no work has none to get. This is what a run is told it may read, not a sandbox:
  it is your own Claude Code, with whatever it is allowed elsewhere.
- **Weekly budget** is the same form as the figures in the assistant's head.
- **Scoring by itself** - see [below](#scoring-a-text-by-itself).

## Scoring a text by itself

A score describes a text as it stood when it was scored. With **Score texts
by themselves** on, a text is scored again when it has been left alone - so
the catalogue's numbers describe the texts as they are, not as they were the
last time you remembered to ask. It is off until you turn it on: a score is
a run, and a run costs money.

**Which texts.** A work is scored by itself only when all of this holds:

- its kind is scored along axes, has a text that is sung, and the profile has
  a `score` action for it - a song, in Studio;
- it has not gone out and is not on the shelf;
- it stands at the stage you name in **From the stage** or further (half way
  by default, so a first draft is not worth a run);
- its current text is written - not empty, and not the bare skeleton its
  role opens with;
- no score describes the text as it stands, and when one described an
  earlier state of it, the text has changed by more than a typo: fifteen
  characters, or a line come or gone. A score keeps the text it judged, so
  this is measured the same after kilna was closed and opened again.

**When.** An edit starts a silence - ten minutes by default, set in
**Minutes of silence after an edit** - and every further saved edit starts
it over, so a text you are still writing is not scored line by line. Some
things are a reason at once, with no silence: a new text that is the work's
current one from the start, another version made the current one, a stage
raised to where texts are scored from - and a proposal you keep that does
any of these, whether the assistant made it in the window or an
[agent outside it](#an-agent-outside-the-window). The silences are kept by the window,
not by a screen of it: leaving the card cancels nothing. Closing kilna does -
a text edited before that is scored when it is next edited.

**How.** It is the same task the **Score** button starts, in a chat of its
own, so one that is already going or waiting is one request. It waits behind
everything you asked for yourself and never takes the last free slot: you do
not find the machine busy with something you did not ask for. When Claude
Code is not there, or your week has cost more than the weekly budget - every
space counted, since the Monday the window knows as yours - it stays quiet:
no error, no line in the history. A run that comes to nothing leaves no chat
behind either; the log says why. A text that changes again while it is being
scored is scored once more when the run ends.

**What comes of it.** By default, a
[proposed score](/kilna/guides/scoring-a-work/#a-proposed-score) that waits
on the Score tab until you keep it or turn it down - the assistant proposes,
you decide. With **Keep the score at once** on, it is kept without you, as
an **AI opinion**: a row in the history under a muted badge of that name,
which never stands over a score of your own
([Who judged](/kilna/guides/scoring-a-work/#who-judged)).

Turning it on scores nothing that is already there. **Score the unscored and
the stale now** lines up every text the conditions above let through, and
says how many joined the line and how many were left alone.

## An agent outside the window

The same rule works the other way round. `kilna --mcp` serves your workspace
to an agent outside kilna — a Claude Code session in a terminal, say — over
the Model Context Protocol: it can read your works, their versions, scores
and calendar, and it can *propose* a version, a score, a note, a storyboard
for a video, or a whole work as one package. The proposal lands in a chat on
the work, named after the agent, with the same buttons the panel's own
proposals have: **Insert as version**, **Apply**, **Add as note**, **Add to
the board**, **Create the work**. The bell counts each one, and
[Proposals](/kilna/guides/proposals/) gathers them from every space, to be gone
through one after another. See [MCP server](/kilna/reference/mcp/)
for the tools and how to register it; the **Settings** screen shows the
command for the build you are running.

**What you keep of a proposal is kept whole or not at all.** Everything in it is checked before
anything is written, and every problem is named at once — a role the kind does
not have *and* a release the work does not ship, not one per click. If a part
still fails while it is being written, nothing of it stays: no half-made work,
no line in the history, and the proposal keeps waiting for you.

### Read before it is applied

In a space that keeps
[quotas or a bank](/kilna/guides/the-canon/#quotas-and-banks), a package for a
work carries a **checklist** above its button (v0.179), as a month's drafts do:
the work is read as it would stand with the package on it, and nothing is
written by reading. The checklist names the rules it would break with the
numbers, the bank's items it takes while they rest or are locked on the day
the work goes out, and the register's spent words it says. Since v0.180 the
rules about many works are read too - those of the month the work goes out in,
or of the month its collection is, and those of the whole space - and only for
what the package does to them: a month already short of something is not this
work's to answer for, while a third track of a genre allowed twice is. The
whole month is read in
[its own pass](/kilna/guides/planning-a-release/#a-month-in-one-pass).
The button stays in use: a breach is yours to allow.

## Closing the window while it works

Closing the window while a run is going, a task is waiting in the queue or a
plugin is working does not end them. The window goes, and kilna's icon
appears in the tray in its place, with the number of runs going on it and in
its tooltip. The work carries on, and each answer is told by a notification
as it lands.

- **Click the icon**, or **Open kilna** in its menu, to bring the window back
  where it was. A click on a notification does the same, and starting kilna
  again from the Start menu brings back the window that is already open rather
  than opening a second one on the same workspace.
- **Quit kilna** in the icon's menu leaves, and stops whatever is still going.

When everything has finished the icon stays, saying so, until you open the
window or quit: the answers are waiting, and an icon that vanished would leave
you to guess. Since v1.13 kilna stays in the tray with nothing going as well,
unless you say otherwise: see
[With the window closed](/kilna/concepts/the-interface/#with-the-window-closed).

## When kilna stops mid-run

A run is a separate process kilna started, and it does not stop by itself when
kilna goes: quitting stops the runs it was carrying, so nothing keeps working
(and spending) for an answer nobody will read.

If kilna is ended some harder way — a crash, or the task manager — there is no
chance to stop anything, and a run can carry on in the background with nowhere
to put its answer. Either way, runs left over are marked as interrupted the
next time you open kilna, and the panel says so rather than showing work that
nothing is doing. What a run had said before it stopped is still there to
read.
