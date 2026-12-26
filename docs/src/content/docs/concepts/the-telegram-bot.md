---
title: The Telegram bot
description: What kilna's bot in Telegram does, what it does not, where it lives, and what of yours goes through it.
---

kilna reaches you on your phone and takes a word from you while you are away
from the desk. How to set it up is in
[kilna in Telegram](/kilna/guides/telegram/).

## What it does

- **Brings the notices of kilna**, with buttons for what can be done about each
  from a phone. What the quiet hours held comes as one message.
- **Lets you accept or reject** what the assistant proposed.
- **Answers a comment for you**: brings a draft to choose, and publishes it after
  a second question.
- **Keeps what you send it** in the notes of the space chosen in the settings:
  text and a voice message as a note, a picture as a file with a note. From there
  it can become a work or go to another space.
- **Answers two questions** by two buttons: what goes out this week, and what
  is in work.
- **Keeps what it could not send** and sends it when it can.

## What it does not do

- **It does not edit texts.** That is work for the window.
- **It does nothing on one press that cannot be taken back.** An accepted
  proposal can be undone. An answer to a comment cannot, so it goes out only
  after a separate question that shows what will be published.
- **It does not guess** whether you asked or noted: free text is always a note.
- **It talks to nobody but you.** Anyone else who writes to it is not answered.

## Where it lives

Inside kilna, on your computer: there is no server of kilna's in between. It
works while kilna runs, the tray included.

Telegram keeps messages to a bot for no longer than 24 hours. If the computer is
off for longer than that, what you sent meanwhile is lost. The bot says so when
it is bound, and the settings say it above everything else.

## What goes through it

- The bot is bound by a code that is shown in kilna, works once and for ten
  minutes, and to one account only.
- The whole text of a work is not sent unless you ask for it. A proposal shows
  two lines of the change.
- The keys and passwords of plugins are never sent.
- The bot's own token stays on the computer.
- Everything the bot sends and receives goes through Telegram's servers: a chat
  with a bot is not a secret chat.
