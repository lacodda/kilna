# 0203 - A question about a work is told of the work

Date: 2026-12-25
Status: Accepted

## Context

The box on a work's card says "Ask about this work". What left with the question
was the question: no title, no text, nothing to say which work was meant. ADR
0008 has everything a run should know arrive in its prompt, and that held for the
actions, whose templates are filled from the work. For a typed question nothing
was filled. It was found by handing a run to a stand-in that wrote down what it
was given.

## Decision

**A chat about a work that no action opened is briefed with the work:** its
title, kind and status, its filled fields, and its text whole - the current
version, or the one the chat was opened on. Its other texts are named and not
given, so the assistant can ask for the style prompt rather than guess at it.

It goes where the method goes, into the system prompt, and is read at every
turn: a text rewritten between two questions is the one the second is answered
by. What was asked stays in the chat as it was typed.

A text is given up to forty thousand letters, and a longer one says that the rest
is left out. The question of what a book is asked by is not this one.

A chat an action opened is not briefed twice: its message carries what the action
needs, and its session remembers it.

## Consequences

- A typed question about a song costs about a thousand tokens more a turn.
- An agent's chat a person writes into is about its work, and is told of it too.
- Since v1.39 what goes is the person's to say, over the box: the text and the
  methods can be taken away, and the other texts, the neighbours in the
  collection and the canon added. The choice is kept on the chat (`chat.told`)
  and not in Settings: it is about one question and the ones that follow it. A
  text taken away is named among those to ask for.
