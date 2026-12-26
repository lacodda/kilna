---
title: kilna in Telegram
description: A bot of your own that brings what waits for you to your phone and takes what you send it into your notes - how to bind it, what it sends, and when.
---

kilna can reach you on your phone, and take a word from you while you are away
from the desk (v2.0). It does so by a bot in Telegram which is yours alone: you
make it, kilna runs it, and it answers nobody else. What it is and what it is
not is told on [one page](/kilna/concepts/the-telegram-bot/); this one is how to
use it.

Everything is in **Settings → Telegram**.

## Make a bot and bind it

1. In Telegram, write to
   [BotFather](https://t.me/BotFather): `/newbot`, a name, a username. It
   answers with a **token**.
2. Paste the token into **The bot's token** and press **Save**. The token is
   kept on this computer only: it is in no space, no copy, no export and no
   log, and it is not shown again. **Replace the token** puts another in its
   place.
3. Press **New code**. kilna shows six digits and how long they are good for:
   ten minutes, and one use.
4. Open the bot - its name is a link beside the code - press **Start** and send
   it the digits. The page says **The bot is bound**, and the bot answers.

**Send a trial message** proves the way to the phone. **Unbind** lets the
account go: the bot answers nobody until it is sent a new code. A new code sent
from another account binds that one and lets the first go - there is never more
than one.

## What it sends

**What to send to Telegram** lists the same kinds the
[bell](/kilna/concepts/the-interface/) has, and chooses for the phone alone:
what the window shows is set in **Settings → Reminders**. One line more has no
place in the bell: **Releases that went out**.

A message comes with the buttons that fit it:

- **Open page** - the thing on the platform where it lives.
- **In an hour** - put off, in kilna as well as on the phone.
- **Accept** and **Reject** under a [proposal](/kilna/guides/proposals/) of the
  assistant, with two lines of what would change. **Undo** follows for as long
  as kilna can take it back.

What you answered in the window meanwhile is not asked again: a message still
waiting is not sent, and a button of one already sent says that kilna has the
answer.

### Answering a comment

**Reply** under a [comment](/kilna/guides/comments/) brings a draft of an
answer: the one that waits for you already, or one the assistant writes now - it
comes in a minute or two. The draft is whole, under the comment it is to.

- **Another variant** shows the next of the drafts, and after the last the first
  again.
- **Reply on YouTube** - or whichever platform the comment came from - does not
  publish yet. It brings a second message with the words that will go out and
  the question whether to publish them: everyone will see the answer, and kilna
  cannot take it back. Only **Publish** in that message sends it.
- **Reject** puts the draft away, and **Undo** brings it back.

What goes out is what the question shows, by the same plugin and into the same
history as from the window. If it could not be published, the bot says why, and
the question stays to be answered again.

The assistant drafts in the space that is open in kilna. Where no plugin can put
an answer up, the draft has **Accept** instead: it is kept with the comment for
you to post by hand. An answer longer than 2,000 characters is published from the
window.

## When it is quiet

**Quiet hours** are the ones of **Settings → General**, for the window and the
phone alike. What they held comes after them as one message, like "4 messages
were held".

**The queue** says how many messages wait: held by the quiet hours, or by a
network that is not there. **Send now** does not wait for the morning.

## What you send it

- **Text** becomes a [note](/kilna/guides/notes/), always: the bot does not
  guess whether you meant a question.
- **A voice message** is kept as a note with the recording on it. Nobody writes
  the speech down.
- **A picture** is kept as a note with the picture in it, and its caption as the
  text.

It lands in the notes of the space chosen in **What you send** - the one that is
open, unless you choose another - and the answer names the space. Under it:

- **Make it a work** - the note becomes a work of the first kind your space has,
  called by its first line, as in [the window](/kilna/guides/notes/).
- **To another space** - the note goes there with its files. Under a picture the
  other space is offered at once.
- **Undo** takes back the last of these, and at the end puts the note into the
  trash.

The window shows what came from the phone as soon as it is there.

Two buttons stand under the chat, and they are the questions the bot
understands: **What goes out this week** and **What is in work**.

## When it does not answer

The top of the page says how the bot is:

| It says | What to do |
| --- | --- |
| Telegram does not take the token | The token was revoked or the bot deleted: take a new one from BotFather and replace it |
| Another program reads this bot | Only one can read a bot: close it there, or make a bot for kilna alone |
| The bot is stopped in Telegram | Open its chat and press **Start** |
| Telegram cannot be reached | Nothing: what there is to say waits for the network |

And if it says nothing at all, kilna is not running on the computer. Closing the
window leaves it [in the tray](/kilna/concepts/the-interface/#with-the-window-closed),
and the bot with it; quitting stops both. Telegram keeps what you sent for 24
hours - what is older than that when kilna starts again is lost.
