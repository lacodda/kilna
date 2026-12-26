//! Everything the bot says by itself, in the languages kilna speaks (ADR 0300).
//!
//! In one place, so that a word changed is one line changed. What kilna says
//! in its own window - the line of a notice, the title of a proposal - comes
//! from kilna and is not said over here.
//!
//! A sentence takes its values by name, `{title}`. One that depends on how
//! many has its forms side by side: `one|many` in English, `one|few|many` in
//! Russian.

/// A language the bot speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Russian,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Russian];

    /// By its tag, `ru` or `ru-RU`; English for one the bot does not speak.
    pub fn of(tag: &str) -> Self {
        match tag.split(['-', '_']).next() {
            Some("ru") => Self::Russian,
            _ => Self::English,
        }
    }

    /// Which of the forms of a sentence goes with a number.
    fn form(self, count: u64) -> usize {
        match self {
            Self::English => usize::from(count != 1),
            Self::Russian => match (count % 10, count % 100) {
                (1, tens) if tens != 11 => 0,
                (2..=4, tens) if !(12..=14).contains(&tens) => 1,
                _ => 2,
            },
        }
    }

    /// A day of the calendar, `2026-12-27`, as a sentence says it: `27
    /// December`. What is no day is left as it is.
    pub fn date(self, day: &str) -> String {
        let read = || {
            let mut parts = day.splitn(3, '-').skip(1).map(str::parse::<usize>);
            let (month, day) = (parts.next()?.ok()?, parts.next()?.ok()?);
            Some((MONTHS.get(month.checked_sub(1)?)?, day))
        };
        match (read(), self) {
            (Some(((english, _), day)), Self::English) => format!("{day} {english}"),
            (Some(((_, russian), day)), Self::Russian) => format!("{day} {russian}"),
            (None, _) => day.to_owned(),
        }
    }

    #[cfg(test)]
    fn forms(self) -> usize {
        match self {
            Self::English => 2,
            Self::Russian => 3,
        }
    }

    pub fn say(self, word: Word) -> String {
        self.say_with(word, &[])
    }

    /// A sentence with its values put in.
    pub fn say_with(self, word: Word, values: &[(&str, &str)]) -> String {
        put_in(word.said(self), values)
    }

    /// A sentence that depends on how many, which it takes as `{count}`.
    pub fn count(self, word: Word, count: usize, values: &[(&str, &str)]) -> String {
        let form = self.form(count as u64);
        let said = word.said(self);
        let said = said.split('|').nth(form).unwrap_or(said);
        put_in(&said.replace("{count}", &count.to_string()), values)
    }
}

/// The months, as a day of one is said.
const MONTHS: [(&str, &str); 12] = [
    ("January", "января"),
    ("February", "февраля"),
    ("March", "марта"),
    ("April", "апреля"),
    ("May", "мая"),
    ("June", "июня"),
    ("July", "июля"),
    ("August", "августа"),
    ("September", "сентября"),
    ("October", "октября"),
    ("November", "ноября"),
    ("December", "декабря"),
];

/// Values go in in one pass: a title that holds `{url}` stays a title.
fn put_in(sentence: &str, values: &[(&str, &str)]) -> String {
    let mut said = String::with_capacity(sentence.len());
    let mut rest = sentence;
    while let Some((before, after)) = rest.split_once('{') {
        said.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            said.push('{');
            rest = after;
            continue;
        };
        match values.iter().find(|(key, _)| *key == name) {
            Some((_, value)) => said.push_str(value),
            None => {
                said.push('{');
                said.push_str(name);
                said.push('}');
            }
        }
        rest = tail;
    }
    said.push_str(rest);
    said
}

macro_rules! words {
    ($($(#[$about:meta])* $word:ident { $en:literal, $ru:literal })*) => {
        /// A sentence of the bot's.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Word { $($(#[$about])* $word,)* }

        impl Word {
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$word,)*];

            fn said(self, language: Language) -> &'static str {
                match (self, language) {
                    $((Self::$word, Language::English) => $en,
                      (Self::$word, Language::Russian) => $ru,)*
                }
            }
        }
    };
}

words! {
    /// To whoever starts the bot while a code is out.
    Hello {
        "This is the bot of your kilna. To bind it to yourself, send the six-digit code from \
         kilna:\nSettings - Telegram",
        "Это бот вашей kilna. Чтобы привязать его к себе, пришлите шестизначный код из kilna:\n\
         Настройки - Telegram"
    }
    /// To a code that is not the one; how many tries are left.
    WrongCode {
        "This is not the code kilna shows. {count} try is left.|\
         This is not the code kilna shows. {count} tries are left.",
        "Это не тот код, что показывает kilna. Осталась {count} попытка.|\
         Это не тот код, что показывает kilna. Осталось {count} попытки.|\
         Это не тот код, что показывает kilna. Осталось {count} попыток."
    }
    CodeSpent {
        "This is not the code either, and it is good no more. Make a new one in kilna:\n\
         Settings - Telegram",
        "Код снова не тот и больше не действует. Сделайте новый в kilna:\nНастройки - Telegram"
    }
    /// The title of the first message to the account just bound.
    Bound {
        "Bound. I answer only you.",
        "Привязано. Отвечаю только вам."
    }
    WhatIDo {
        "I send: notices, proposals of the assistant and drafts of replies.\n\
         I take: text, voice messages and pictures - into the notes of a space.\n\
         I answer: what goes out this week and what is in work.",
        "Пришлю: оповещения, предложения ассистента и черновики ответов.\n\
         Приму: текст, голосовое и картинку - в заметки пространства.\n\
         Отвечу: что выходит на неделе и что в работе."
    }
    /// The one thing a person has to know of how a bot works.
    OneDay {
        "I work while kilna runs on the computer. If it is off for longer than 24 hours, what \
         you sent me meanwhile is lost: Telegram keeps messages no longer.",
        "Я работаю, пока kilna запущена на компьютере: если он выключен дольше 24 часов, \
         присланное мне за это время пропадёт, потому что дольше Telegram сообщения не хранит."
    }
    /// What is sent when the settings are asked to try the bot out.
    Trial {
        "This is a trial message from kilna. Notices will come here.",
        "Это пробное сообщение из kilna. Оповещения будут приходить сюда."
    }
    OpenPage { "Open page", "Открыть страницу" }
    InAnHour { "In an hour", "Через час" }
    Accept { "Accept", "Принять" }
    Reject { "Reject", "Отклонить" }
    Undo { "Undo", "Отменить" }
    Accepted { "Accepted.", "Принято." }
    Rejected { "Rejected.", "Отклонено." }
    TakenBack { "Taken back.", "Отменено." }
    /// To an answer that comes after the proposal was settled in the window.
    AnsweredAtTheDesk {
        "It was answered in kilna already.",
        "На это уже ответили в kilna."
    }
    /// Under a proposal the phone cannot take on: files to be moved, or what
    /// could not be taken back from here.
    OnlyAtTheDesk {
        "This one can be accepted only in kilna.",
        "Принять это можно только в kilna."
    }
    Was { "was: {text}", "было: {text}" }
    Becomes { "becomes: {text}", "станет: {text}" }
    /// The two buttons that stand under the chat.
    AskWeek { "What goes out this week", "Что выходит на неделе" }
    AskInWork { "What is in work", "Что в работе" }
    /// After a note that ends as a question does.
    QuestionsBelow {
        "The questions I understand are the two buttons below.",
        "Вопросы я понимаю с двух кнопок ниже."
    }
    /// The titles of the answers, and what is said when there is nothing.
    Week { "Goes out within seven days", "Выходит за семь дней" }
    WeekEmpty {
        "Nothing goes out within seven days.",
        "За семь дней ничего не выходит."
    }
    InWork { "In work", "В работе" }
    InWorkEmpty { "Nothing is in work.", "В работе ничего нет." }
    NotReady { "not ready", "не готово" }
    /// To what was sent, once it is a note.
    KeptIn {
        "Kept in the notes of “{space}”.",
        "Положил в заметки пространства «{space}»."
    }
    /// After it, for a voice message.
    KeptUnheard {
        "The recording is with the note. I do not write speech down.",
        "Запись лежит при заметке. Расшифровывать речь я не умею."
    }
    /// The words of the note itself.
    VoiceNote {
        "Voice message, {length}. Not transcribed.",
        "Голосовое сообщение, {length}. Не расшифровано."
    }
    Recording { "Recording", "Запись" }
    /// To what was sent and could not be kept, with why.
    NotKept { "Not kept. {why}", "Не сохранил. {why}" }
    IntoTrash {
        "It is in the trash of “{space}”.",
        "Лежит в корзине пространства «{space}»."
    }
    OnlyThese {
        "I take text, voice messages and pictures. This I cannot keep.",
        "Я принимаю текст, голосовые и картинки. Это сохранить не могу."
    }
    TooLarge {
        "This is over 20 MB: Telegram does not give a bot a file so large.",
        "Здесь больше 20 МБ: таких больших файлов Telegram боту не отдаёт."
    }
    /// To what was tried several times and let go.
    NotTakenIn {
        "I could not take this in. Send it once more, please.",
        "Не смог это принять. Пришлите, пожалуйста, ещё раз."
    }
    /// Under a message put off: when it comes again.
    WillRemind { "I will remind you at {time}", "Напомню в {time}" }
    /// The title of a digest.
    Held {
        "{count} message was held|{count} messages were held",
        "Отложено {count} сообщение|Отложено {count} сообщения|Отложено {count} сообщений"
    }
    /// The title of a digest the network kept back, not the hours.
    Several {
        "{count} notice|{count} notices",
        "{count} оповещение|{count} оповещения|{count} оповещений"
    }
    AndMore { "... and {count} more|... and {count} more", "... и ещё {count}|... и ещё {count}|... и ещё {count}" }
    OneByOne { "Show one by one", "Показать по одному" }
    /// Under a comment: to be given a draft of an answer to it.
    Reply { "Reply", "Ответить" }
    /// Over the chat, while there is no draft yet.
    Drafting {
        "The assistant is drafting a reply. It will come here.",
        "Ассистент пишет черновик ответа. Он придёт сюда."
    }
    NotDrafted {
        "The reply was not drafted. What went wrong is in its chat in kilna.",
        "Черновик ответа не написан. Что пошло не так, видно в его чате в kilna."
    }
    /// The comment an answer is to.
    Quoted { "{author}: “{text}”", "{author}: «{text}»" }
    /// To whoever asks for a draft in a space the assistant does not work in
    /// now.
    DraftedInTheOpenSpace {
        "The assistant drafts replies in the space that is open in kilna. Open “{space}” there first.",
        "Ассистент пишет ответы в том пространстве, что открыто в kilna. Сначала откройте там «{space}»."
    }
    Draft { "Draft of a reply", "Черновик ответа" }
    DraftOf {
        "Draft of a reply · variant {n} of {all}",
        "Черновик ответа · вариант {n} из {all}"
    }
    Another { "Another variant", "Другой вариант" }
    ReplyOn { "Reply on {service}", "Ответить на {service}" }
    /// The second question, before what cannot be taken back.
    MayPublish { "Publish the reply on {service}?", "Опубликовать ответ на {service}?" }
    PublishedForGood {
        "Everyone will see it, and kilna cannot take it back.",
        "Его увидят все, вернуть из kilna нельзя."
    }
    Publish { "Publish", "Опубликовать" }
    Cancel { "Cancel", "Отмена" }
    Cancelled { "Not published.", "Не опубликовано." }
    Publishing { "Publishing…", "Публикую…" }
    Published { "Published on {service}.", "Опубликовано на {service}." }
    NotPublished { "Not published. {why}", "Не опубликовано. {why}" }
    /// To a publication kilna ended in the middle of.
    PublishCutOff {
        "kilna was closed before it heard whether the reply went out. Look at the page before you press again.",
        "kilna закрылась раньше, чем узнала, вышел ли ответ. Прежде чем нажать снова, посмотрите страницу."
    }
    /// Under a note kept.
    MakeWork { "Make it a work", "Сделать произведением" }
    BecameWork {
        "The note of “{space}” became the work “{title}”.",
        "Заметка пространства «{space}» стала произведением «{title}»."
    }
    ToAnotherSpace { "To another space", "В другое пространство" }
    PictureIn { "The picture is in “{space}”.", "Картинка - в пространстве «{space}»." }
    /// Under a picture kept, with the spaces it could go to.
    MoveIt { "Move it?", "Перенести?" }
    /// The same of a text.
    MoveWhere { "Which space is it for?", "В какое пространство?" }
    LeaveIt { "Leave it", "Оставить" }
    OtherSpace { "Another", "Другое" }
    MovedTo {
        "Moved: it is in the notes of “{space}”.",
        "Перенёс: лежит в заметках пространства «{space}»."
    }
    FileMovedTo {
        "Moved: the file is with a note of “{space}”.",
        "Перенёс: файл лежит при заметке в пространстве «{space}»."
    }
    /// Over the chat, when a digest is opened and nothing of it is left.
    AllDealtWith {
        "All of it has been dealt with already.",
        "Со всем этим уже разобрались."
    }
    /// Over the chat, to a button that was not taken away in time.
    PastButton {
        "This button no longer does anything.",
        "Эта кнопка уже не действует."
    }
    /// To the account the bot answered until another was bound.
    BoundElsewhere {
        "This bot answers another account now.",
        "Этот бот теперь отвечает другому аккаунту."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(said: &str) -> std::collections::BTreeSet<&str> {
        said.split('{')
            .skip(1)
            .filter_map(|rest| rest.split_once('}').map(|(name, _)| name))
            .collect()
    }

    fn is_cyrillic(said: &str) -> bool {
        said.chars().any(|c| ('\u{400}'..='\u{4ff}').contains(&c))
    }

    #[test]
    fn every_sentence_is_said_in_every_language_with_the_same_values() {
        for word in Word::ALL {
            let english = word.said(Language::English);
            for language in Language::ALL {
                let said = word.said(language);
                assert_eq!(names(said), names(english), "{word:?} in {language:?}");
                // One that is all values and marks is in no language.
                let mut in_values = false;
                let has_words = said.chars().any(|c| {
                    in_values = c == '{' || in_values && c != '}';
                    !in_values && c.is_alphabetic()
                });
                assert_eq!(
                    is_cyrillic(said),
                    has_words && language == Language::Russian,
                    "{word:?} in {language:?}"
                );
                let forms = said.split('|').count();
                assert!(
                    forms == 1 || forms == language.forms(),
                    "{word:?} in {language:?} has {forms} forms"
                );
                assert_eq!(
                    said.contains('|'),
                    english.contains('|'),
                    "{word:?} depends on a number in one language only"
                );
                // A line continued without its backslash leaves a hole.
                assert!(!said.contains("  "), "{word:?} in {language:?}");
            }
        }
    }

    /// Words belong here: a sentence written into the logic is one that
    /// nobody finds when it is to be changed.
    #[test]
    fn nothing_is_said_in_russian_anywhere_else() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut read = 0;
        let mut folders = vec![src];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if !path.ends_with("words.rs") {
                    read += 1;
                    let text = std::fs::read_to_string(&path).unwrap();
                    assert!(!is_cyrillic(&text), "{}", path.display());
                }
            }
        }
        assert!(read > 8, "read only {read} files");
    }

    #[test]
    fn a_number_takes_its_form() {
        let said = |language: Language, count| language.count(Word::WrongCode, count, &[]);
        assert!(said(Language::English, 1).contains("1 try is"));
        assert!(said(Language::English, 4).contains("4 tries are"));
        for (count, expected) in [
            (1, "Осталась 1 попытка"),
            (3, "Осталось 3 попытки"),
            (5, "Осталось 5 попыток"),
            (11, "Осталось 11 попыток"),
            (21, "Осталась 21 попытка"),
            (112, "Осталось 112 попыток"),
        ] {
            let said = said(Language::Russian, count);
            assert!(said.contains(expected), "{said}");
        }
    }

    #[test]
    fn a_value_is_not_read_as_a_name() {
        assert_eq!(
            put_in(
                "{title} at {time}, {nobody}",
                &[("title", "{time} flies"), ("time", "19:00")]
            ),
            "{time} flies at 19:00, {nobody}"
        );
        assert_eq!(put_in("an open { stays", &[]), "an open { stays");
    }

    #[test]
    fn a_day_is_said_as_people_say_it() {
        assert_eq!(Language::English.date("2026-12-07"), "7 December");
        assert_eq!(Language::Russian.date("2026-05-09"), "9 мая");
        for none in ["", "soon", "2026-13-01", "2026-00-01", "2026-05"] {
            assert_eq!(Language::Russian.date(none), none);
        }
    }

    #[test]
    fn a_language_is_known_by_its_tag() {
        assert_eq!(Language::of("ru-RU"), Language::Russian);
        assert_eq!(Language::of("en"), Language::English);
        assert_eq!(Language::of("pt-BR"), Language::English);
    }
}
