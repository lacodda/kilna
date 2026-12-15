//! The words of every craft's demo, in English and in Russian: made up,
//! neutral, nobody's own.

/// One made-up work: its title, how far along it is, and its text - in
/// versions, oldest first, when it has any.
pub(super) struct Piece {
    pub(super) title: &'static str,
    pub(super) stage: i64,
    pub(super) versions: &'static [&'static str],
}

/// The words of one craft's demo.
pub(super) struct Corpus {
    pub(super) pieces: &'static [Piece],
    /// The text of the brief, for the piece still at its idea.
    pub(super) brief: &'static str,
    pub(super) notes: &'static [(&'static str, &'static str)],
    /// A card of the canon: its kind, name and what is known of it.
    pub(super) card: Option<(&'static str, &'static str, &'static str)>,
    /// Scenarios for the piece at its idea, rivals to write it by - a line,
    /// an image, an ending each; the first is starred (v0.203).
    pub(super) scenarios: &'static [[&'static str; 3]],
    /// A concept on the research board: its term, and what it is here.
    pub(super) concept: (&'static str, &'static str),
    /// Words the demo's texts spend, for the register: each with its forms,
    /// the word first.
    pub(super) terms: &'static [&'static [&'static str]],
    /// The collection the pieces gather in: its title and what it is.
    pub(super) collection: (&'static str, &'static str),
}

pub(super) const STUDIO: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Paper Lanterns",
            stage: 100,
            versions: &[
                "We hung paper lanterns on the fence\nand the wind took two of them by ten\n\nCount the ones that stayed\ncount the ones that stayed",
                "We hung paper lanterns on the fence\nthe wind took two before the rain came in\n\nCount the ones that stayed lit\ncount the ones that stayed",
            ],
        },
        Piece {
            title: "Low Tide Hours",
            stage: 75,
            versions: &[
                "The harbour shows its ribs at noon\nboats lean on mud like tired men\nI keep the hours the water keeps\nand wait for it to come again",
            ],
        },
        Piece {
            title: "Glass Orchard",
            stage: 50,
            versions: &[
                "Apples of glass on a wire tree\nring when the bus goes past\n(second verse - something about the frost)",
            ],
        },
        Piece {
            title: "Northbound",
            stage: 25,
            versions: &[],
        },
        Piece {
            title: "A song about the lift",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## What it is about\nA night train going north, and someone who will not say why they are on it.\n\n## Mood\nQuiet, steady, a little cold.",
    notes: &[
        ("phrase", "the ones that stayed lit"),
        ("phrase", "boats lean on mud like tired men"),
        (
            "note",
            "A song in which nothing happens but the light changes. Maybe the lift song.",
        ),
    ],
    card: Some((
        "channel",
        "The demo channel",
        "A small made-up studio that writes quiet songs about ordinary places: harbours, orchards, night trains.",
    )),
    scenarios: &[
        [
            "Nobody asks the man in seat nine where he is going",
            "frost growing on the inside of the window",
            "the train stops and he stays on",
        ],
        [
            "A conductor counts the stations out loud",
            "a cup of tea sliding on the table at every curve",
            "the last station has no name on its sign",
        ],
    ],
    concept: (
        "night train",
        "Somewhere between two lives, where nobody can ask you anything.",
    ),
    terms: &[
        &["lantern", "lanterns"],
        &["harbour", "harbours"],
        &["wind"],
    ],
    collection: (
        "Quiet Places",
        "The first album: songs about ordinary places at the hour nobody looks at them.",
    ),
};

pub(super) const NOVEL: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Chapter 1. The Keeper's Daughter",
            stage: 100,
            versions: &[
                "The lamp at Gull Point had not gone out in forty years. Mira checked it anyway, every night, the way her father had.",
                "The lamp at Gull Point had not gone out in forty years. Mira climbed the ninety steps anyway, every night, the way her father had, counting them under her breath.",
            ],
        },
        Piece {
            title: "Chapter 2. The Letter",
            stage: 50,
            versions: &[
                "The letter came on a Tuesday, which was wrong: the boat only came on Fridays.",
            ],
        },
        Piece {
            title: "Chapter 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## What happens\nMira finds out who sent the letter.\n\n## What it changes\nShe stops counting the steps.",
    notes: &[
        ("phrase", "counting them under her breath"),
        (
            "note",
            "Does the boat ever come on time? Decide before chapter 4.",
        ),
    ],
    card: Some((
        "character",
        "Mira",
        "Keeps the lighthouse at Gull Point after her father. Counts things when she is afraid.",
    )),
    scenarios: &[
        [
            "Mira reads the letter a second time, out loud, to the lamp",
            "the handwriting she knows from the logbook",
            "she climbs the stairs without counting",
        ],
        [
            "The boat comes early, and the man on it asks for the keeper",
            "a coat too thin for the Point",
            "Mira says the keeper is her",
        ],
    ],
    concept: (
        "the logbook",
        "What her father wrote every night: the only voice of his she has left.",
    ),
    terms: &[
        &["lamp", "lamps"],
        &["letter", "letters"],
        &["night", "nights"],
    ],
    collection: (
        "The Keeper's Daughter",
        "The first book: Mira's year at Gull Point.",
    ),
};

pub(super) const PODCAST: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Episode 1. Starting From Silence",
            stage: 100,
            versions: &[
                "Cold open: the sound of an empty room. HOST: This is what our studio sounded like before the first episode. Today: why we almost didn't start.",
            ],
        },
        Piece {
            title: "Episode 2. The Guest Who Never Came",
            stage: 50,
            versions: &[
                "HOST: We had a guest booked. We had questions. We had coffee. Here is what happened instead.",
            ],
        },
        Piece {
            title: "Episode 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## The question\nWhat do you do with the hour a guest leaves empty?\n\n## The way in\nStart with the coffee going cold.",
    notes: &[
        ("phrase", "here is what happened instead"),
        (
            "note",
            "A segment of listener questions, once there are listeners.",
        ),
    ],
    card: Some((
        "guest",
        "A guest to invite",
        "A made-up guest: a lighthouse keeper who records the sea every night.",
    )),
    scenarios: &[
        [
            "Play the hour back as it was: the clock, the coffee, the two of us waiting",
            "a microphone nobody speaks into",
            "the guest calls at the very end",
        ],
        [
            "Ask the listeners what they do with an hour that falls through",
            "voicemails read out one after another",
            "the host's own answer, last",
        ],
    ],
    concept: (
        "dead air",
        "The silence a show is afraid of - and here, the subject of it.",
    ),
    terms: &[&["guest", "guests"], &["studio"], &["coffee"]],
    collection: (
        "Season One",
        "The first season: how a small show starts from nothing.",
    ),
};

/// A music channel's month (v0.150): tracks from a sketch to one gone out,
/// each written as the prompt a generator is given.
pub(super) const TRACKS: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Salt Road",
            stage: 100,
            versions: &[
                "Slow desert blues, oud and frame drum, a dry electric guitar answering the oud, 78 BPM in D minor, wordless humming in the second half.",
                "Slow desert blues: a fretless oud carries the melody over a frame drum played with the fingers, a dry, slightly overdriven electric guitar answers each phrase. 78 BPM, D minor. Wordless low humming enters in the second half and fades with the drum.",
            ],
        },
        Piece {
            title: "Harbour at Five",
            stage: 75,
            versions: &[
                "Calm lo-fi, a felt piano and brushed drums, distant gulls, tape hiss, 70 BPM in F major, no vocals.",
            ],
        },
        Piece {
            title: "Northern Lights Waltz",
            stage: 50,
            versions: &[
                "A waltz for accordion and nyckelharpa, a soft upright bass, 3/4 at 96 BPM in A minor (bridge still to decide).",
            ],
        },
        Piece {
            title: "Monsoon Window",
            stage: 25,
            versions: &[],
        },
        Piece {
            title: "A track for the long night",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## What it is about\nThe last hour before a monsoon: heavy air, a window open, a radio in the next room.\n\n## Sound\nTabla and a rhodes piano, rain later.",
    notes: &[
        ("phrase", "a radio in the next room"),
        ("phrase", "the drum played with the fingers"),
        (
            "note",
            "This month leans warm and slow: keep one track fast, maybe the monsoon one.",
        ),
    ],
    card: Some((
        "channel",
        "The demo channel",
        "A made-up channel that publishes instrumental tracks from the world's traditions three times a week, gathered into monthly packs.",
    )),
    scenarios: &[
        [
            "Start dry, and let the rain arrive halfway",
            "a radio crackling behind a wall",
            "the rain is all that is left",
        ],
        [
            "Tabla and Rhodes in a loop that keeps tightening",
            "a curtain pulled straight by the wind",
            "the loop breaks on the first thunder",
        ],
    ],
    concept: (
        "petrichor",
        "The smell of the first rain on dry ground: what the track should feel like at its turn.",
    ),
    terms: &[&["oud"], &["piano"], &["drum", "drums"]],
    collection: (
        "December pack",
        "The month's tracks, gathered to go out together.",
    ),
};

pub(super) const TRACKS_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Соляная дорога",
            stage: 100,
            versions: &[
                "Slow desert blues, oud and frame drum, a dry electric guitar answering the oud, 78 BPM in D minor, wordless humming in the second half.",
                "Slow desert blues: a fretless oud carries the melody over a frame drum played with the fingers, a dry, slightly overdriven electric guitar answers each phrase. 78 BPM, D minor. Wordless low humming enters in the second half and fades with the drum.",
            ],
        },
        Piece {
            title: "Гавань в пять",
            stage: 75,
            versions: &[
                "Calm lo-fi, a felt piano and brushed drums, distant gulls, tape hiss, 70 BPM in F major, no vocals.",
            ],
        },
        Piece {
            title: "Вальс северного сияния",
            stage: 50,
            versions: &[
                "A waltz for accordion and nyckelharpa, a soft upright bass, 3/4 at 96 BPM in A minor (bridge still to decide).",
            ],
        },
        Piece {
            title: "Окно в муссон",
            stage: 25,
            versions: &[],
        },
        Piece {
            title: "Трек для долгой ночи",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## О чём\nПоследний час перед муссоном: тяжёлый воздух, открытое окно, радио в соседней комнате.\n\n## Звук\nТабла и родес, позже дождь.",
    notes: &[
        ("phrase", "радио в соседней комнате"),
        ("phrase", "барабан, на котором играют пальцами"),
        (
            "note",
            "Этот месяц тёплый и медленный: оставить один трек быстрым, может, муссонный.",
        ),
    ],
    card: Some((
        "channel",
        "Демо-канал",
        "Выдуманный канал, который трижды в неделю выпускает инструментальные треки из традиций мира и собирает их в месячные подборки.",
    )),
    scenarios: &[
        [
            "Начать сухо, а дождь пусть приходит к середине",
            "радио, потрескивающее за стеной",
            "в конце остаётся только дождь",
        ],
        [
            "Табла и родес в петле, которая всё сжимается",
            "занавеска, вытянутая ветром в струну",
            "петля рвётся на первом громе",
        ],
    ],
    concept: (
        "петрикор",
        "Запах первого дождя на сухой земле: таким трек должен быть на повороте.",
    ),
    terms: &[&["oud"], &["piano"], &["drum", "drums"]],
    collection: (
        "Декабрьская подборка",
        "Треки месяца, собранные, чтобы выйти вместе.",
    ),
};

pub(super) const BLOG: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Why Small Tools Win",
            stage: 100,
            versions: &[
                "Small tools do one thing. That is the whole argument, and it is enough.",
                "Small tools do one thing, and you can see all of it. That is the whole argument, and it turns out to be enough.",
            ],
        },
        Piece {
            title: "A Week Without Notifications",
            stage: 50,
            versions: &[
                "Day one: I turned everything off. Day two: I turned one thing back on, and here is why.",
            ],
        },
        Piece {
            title: "Notes on Writing Every Day",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## The point\nWriting every day matters less than writing on the bad days.\n\n## For whom\nAnyone who stopped after a week.",
    notes: &[
        ("phrase", "you can see all of it"),
        (
            "note",
            "A post on what to cut from a draft, with a real draft cut on the page.",
        ),
    ],
    card: None,
    scenarios: &[
        [
            "Open with the worst day of writing, word for word",
            "a draft with half its lines struck out",
            "why that day counted more than the good ones",
        ],
        [
            "A list of the excuses, each answered in one line",
            "a calendar with every day ticked but three",
            "the three days, and what they taught",
        ],
    ],
    concept: (
        "the bad day",
        "The day the writing is worst - the one the habit is for.",
    ),
    terms: &[&["tool", "tools"], &["thing", "things"], &["day", "days"]],
    collection: (
        "Small Tools",
        "A series of posts on tools that do one thing.",
    ),
};

pub(super) const POETRY: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Inventory of a Kitchen at Night",
            stage: 100,
            versions: &[
                "the kettle cooling\nthe knife asleep on the board\none cup turned down",
                "the kettle cooling\nthe knife asleep on its board\none cup face down, waiting",
            ],
        },
        Piece {
            title: "Winter Ferry",
            stage: 50,
            versions: &[
                "The ferry leaves at six and no one waves.\nThe water folds the town back into grey.",
            ],
        },
        Piece {
            title: "A poem about the stairwell",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## The image it starts from\nA light left on in an empty stairwell.\n\n## What it turns on\nWho it was left on for.",
    notes: &[
        ("phrase", "one cup face down, waiting"),
        ("note", "Try the ferry poem in couplets."),
    ],
    card: None,
    scenarios: &[
        [
            "Start from the switch, warm under the hand",
            "a light on a timer that clicks off mid-stair",
            "the dark finishing the climb",
        ],
        [
            "Name everyone the light could have been left for",
            "a door on every landing, all of them shut",
            "the speaker turns it off themself",
        ],
    ],
    concept: (
        "the timer light",
        "A light that keeps a little company, then leaves.",
    ),
    terms: &[&["cup", "cups"], &["kettle"], &["ferry"]],
    collection: (
        "Night Inventory",
        "A cycle of poems about rooms after dark.",
    ),
};

pub(super) const NEWSLETTER: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Issue 1. Why I Started This",
            stage: 100,
            versions: &[
                "Hello. This is a letter about small tools, sent once a week.",
                "Hello. This is a weekly letter about small tools - the ones you can see all of.",
            ],
        },
        Piece {
            title: "Issue 2. Three Tools I Stopped Using",
            stage: 50,
            versions: &[
                "This week: three tools I dropped, and the one thing each of them did better than its replacement.",
            ],
        },
        Piece {
            title: "Issue 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## What this issue is about\nThe tool I use every day and never mention.\n\n## The one thing to take away\nBoring tools are the ones that last.",
    notes: &[
        ("phrase", "the ones you can see all of"),
        ("note", "A reader asked about backups - an issue on that."),
    ],
    card: None,
    scenarios: &[
        [
            "Admit it in the first line: it is a text editor from 1998",
            "a window that has not changed in twenty years",
            "the readers' own boring tools",
        ],
        [
            "Tell of the week it nearly broke and nothing else would do",
            "a backup folder named 'old old final'",
            "why boring is a feature",
        ],
    ],
    concept: (
        "a boring tool",
        "One that never asks for attention, and so keeps it.",
    ),
    terms: &[&["tool", "tools"], &["week", "weeks"]],
    collection: ("Season One", "The first ten issues."),
};

// The same demos in Russian, the window's second language (v0.130): what a
// person who reads the window in Russian is given, in place of the English.
pub(super) const STUDIO_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Бумажные фонари",
            stage: 100,
            versions: &[
                "Мы повесили фонари на забор\nи два из них ветер унёс к десяти\n\nСчитай те, что остались\nсчитай те, что остались",
                "Мы повесили фонари на забор\nдва унесло, пока не пошёл дождь\n\nСчитай те, что горят\nсчитай те, что остались",
            ],
        },
        Piece {
            title: "Часы отлива",
            stage: 75,
            versions: &[
                "В полдень гавань показывает рёбра\nлодки легли на ил, как усталые люди\nя держу часы, что держит вода\nи жду, когда она вернётся",
            ],
        },
        Piece {
            title: "Стеклянный сад",
            stage: 50,
            versions: &[
                "Стеклянные яблоки на проволочном дереве\nзвенят, когда проходит автобус\n(второй куплет - что-то про иней)",
            ],
        },
        Piece {
            title: "На север",
            stage: 25,
            versions: &[],
        },
        Piece {
            title: "Песня про лифт",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## О чём это\nНочной поезд на север и человек, который не скажет, зачем он в нём.\n\n## Настроение\nТихое, ровное, чуть холодное.",
    notes: &[
        ("phrase", "те, что горят"),
        ("phrase", "лодки легли на ил, как усталые люди"),
        (
            "note",
            "Песня, в которой ничего не происходит, только меняется свет. Может, это песня про лифт.",
        ),
    ],
    card: Some((
        "channel",
        "Демо-канал",
        "Небольшая выдуманная студия, которая пишет тихие песни про обычные места: гавани, сады, ночные поезда.",
    )),
    scenarios: &[
        [
            "Никто не спрашивает человека на девятом месте, куда он едет",
            "иней, растущий на окне изнутри",
            "поезд стоит, а он не выходит",
        ],
        [
            "Проводница вслух считает станции",
            "стакан чая едет по столу на каждом повороте",
            "у последней станции нет названия на табличке",
        ],
    ],
    concept: (
        "ночной поезд",
        "Место между двумя жизнями, где никто ни о чём не может спросить.",
    ),
    terms: &[
        &["фонарь", "фонари", "фонарей"],
        &["гавань", "гавани"],
        &["дождь", "дождя"],
    ],
    collection: (
        "Тихие места",
        "Первый альбом: песни про обычные места в час, когда на них никто не смотрит.",
    ),
};

pub(super) const NOVEL_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Глава 1. Дочь смотрителя",
            stage: 100,
            versions: &[
                "Маяк на Чаячьем мысу не гас сорок лет. Мира всё равно проверяла его каждую ночь, как отец.",
                "Маяк на Чаячьем мысу не гас сорок лет. Мира всё равно поднималась на девяносто ступеней каждую ночь, как отец, считая их вполголоса.",
            ],
        },
        Piece {
            title: "Глава 2. Письмо",
            stage: 50,
            versions: &[
                "Письмо пришло во вторник, и это было неправильно: катер приходил только по пятницам.",
            ],
        },
        Piece {
            title: "Глава 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## Что происходит\nМира узнаёт, кто прислал письмо.\n\n## Что это меняет\nОна перестаёт считать ступени.",
    notes: &[
        ("phrase", "считая их вполголоса"),
        (
            "note",
            "Приходит ли катер хоть раз вовремя? Решить до четвёртой главы.",
        ),
    ],
    card: Some((
        "character",
        "Мира",
        "Смотрит за маяком на Чаячьем мысу после отца. Считает, когда ей страшно.",
    )),
    scenarios: &[
        [
            "Мира перечитывает письмо вслух, для лампы",
            "почерк, знакомый по вахтенному журналу",
            "она поднимается по лестнице и не считает",
        ],
        [
            "Катер приходит раньше, и человек с него спрашивает смотрителя",
            "пальто слишком тонкое для мыса",
            "Мира отвечает, что смотритель - она",
        ],
    ],
    concept: (
        "вахтенный журнал",
        "То, что отец записывал каждую ночь: всё, что осталось от его голоса.",
    ),
    terms: &[&["маяк", "маяка"], &["письмо", "письма"], &["ночь", "ночи"]],
    collection: ("Дочь смотрителя", "Первая книга: год Миры на Чаячьем мысу."),
};

pub(super) const PODCAST_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Эпизод 1. Начать с тишины",
            stage: 100,
            versions: &[
                "Холодное начало: звук пустой комнаты. ВЕДУЩИЙ: Так звучала наша студия до первого эпизода. Сегодня - почему мы чуть не начали.",
            ],
        },
        Piece {
            title: "Эпизод 2. Гость, который не пришёл",
            stage: 50,
            versions: &[
                "ВЕДУЩИЙ: У нас был гость. У нас были вопросы. У нас был кофе. Вот что вышло вместо этого.",
            ],
        },
        Piece {
            title: "Эпизод 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## Вопрос\nЧто делать с часом, который гость оставил пустым?\n\n## Вход\nНачать с остывающего кофе.",
    notes: &[
        ("phrase", "вот что вышло вместо этого"),
        (
            "note",
            "Рубрика вопросов слушателей - когда появятся слушатели.",
        ),
    ],
    card: Some((
        "guest",
        "Гость, которого стоит позвать",
        "Выдуманный гость: смотритель маяка, который каждую ночь записывает море.",
    )),
    scenarios: &[
        [
            "Проиграть этот час, как он был: часы, кофе, мы вдвоём ждём",
            "микрофон, в который никто не говорит",
            "гость звонит в самом конце",
        ],
        [
            "Спросить слушателей, что они делают с часом, который сорвался",
            "голосовые, прочитанные одно за другим",
            "ответ ведущего - последним",
        ],
    ],
    concept: (
        "тишина в эфире",
        "Пауза, которой боится любая передача, - а здесь она и есть тема.",
    ),
    terms: &[&["гость", "гостя"], &["студия", "студии"], &["кофе"]],
    collection: (
        "Первый сезон",
        "Первый сезон: как маленькая передача начинается с нуля.",
    ),
};

pub(super) const BLOG_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Почему маленькие инструменты выигрывают",
            stage: 100,
            versions: &[
                "Маленький инструмент делает одно дело. Вот и весь довод, и его хватает.",
                "Маленький инструмент делает одно дело, и его видно целиком. Вот и весь довод, и его, оказывается, хватает.",
            ],
        },
        Piece {
            title: "Неделя без уведомлений",
            stage: 50,
            versions: &[
                "День первый: выключил всё. День второй: включил одно обратно, и вот почему.",
            ],
        },
        Piece {
            title: "Заметки о том, чтобы писать каждый день",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## Мысль\nПисать каждый день важно меньше, чем писать в плохие дни.\n\n## Для кого\nДля всех, кто бросил через неделю.",
    notes: &[
        ("phrase", "его видно целиком"),
        (
            "note",
            "Пост о том, что вырезать из черновика, - с настоящим черновиком, вырезанным на странице.",
        ),
    ],
    card: None,
    scenarios: &[
        [
            "Начать с худшего дня письма, слово в слово",
            "черновик, где зачёркнута половина строк",
            "почему этот день значил больше хороших",
        ],
        [
            "Список отговорок, и на каждую - ответ в одну строку",
            "календарь, где отмечены все дни, кроме трёх",
            "эти три дня и чему они научили",
        ],
    ],
    concept: (
        "плохой день",
        "День, когда пишется хуже всего, - ради него и нужна привычка.",
    ),
    terms: &[
        &["инструмент", "инструменты", "инструментов"],
        &["довод", "довода"],
        &["день", "дни", "дня"],
    ],
    collection: (
        "Маленькие инструменты",
        "Серия постов об инструментах, которые делают одно дело.",
    ),
};

pub(super) const POETRY_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Опись ночной кухни",
            stage: 100,
            versions: &[
                "чайник остывает\nнож уснул на доске\nчашка вверх дном",
                "чайник остывает\nнож уснул на своей доске\nчашка вверх дном и ждёт",
            ],
        },
        Piece {
            title: "Зимний паром",
            stage: 50,
            versions: &[
                "Паром уходит в шесть, и никто не машет.\nВода складывает город обратно в серое.",
            ],
        },
        Piece {
            title: "Стихотворение про лестницу",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## Образ, с которого начинается\nСвет, оставленный в пустом подъезде.\n\n## На чём поворот\nДля кого его оставили.",
    notes: &[
        ("phrase", "чашка вверх дном и ждёт"),
        ("note", "Попробовать паром двустишиями."),
    ],
    card: None,
    scenarios: &[
        [
            "Начать с выключателя, тёплого под рукой",
            "свет на таймере гаснет посреди пролёта",
            "темнота сама доходит до верха",
        ],
        [
            "Перечислить всех, для кого могли оставить свет",
            "на каждой площадке дверь, и все закрыты",
            "говорящий выключает его сам",
        ],
    ],
    concept: (
        "свет на таймере",
        "Свет, который немного побудет рядом и уйдёт.",
    ),
    terms: &[
        &["чашка", "чашки"],
        &["чайник", "чайника"],
        &["паром", "парома"],
    ],
    collection: ("Ночная опись", "Цикл стихов о комнатах после темноты."),
};

pub(super) const NEWSLETTER_RU: Corpus = Corpus {
    pieces: &[
        Piece {
            title: "Выпуск 1. Зачем я это начал",
            stage: 100,
            versions: &[
                "Привет. Это письмо о маленьких инструментах, раз в неделю.",
                "Привет. Это еженедельное письмо о маленьких инструментах - тех, что видно целиком.",
            ],
        },
        Piece {
            title: "Выпуск 2. Три инструмента, которые я бросил",
            stage: 50,
            versions: &[
                "На этой неделе: три инструмента, от которых я отказался, и то, что каждый делал лучше замены.",
            ],
        },
        Piece {
            title: "Выпуск 3",
            stage: 0,
            versions: &[],
        },
    ],
    brief: "## О чём этот выпуск\nИнструмент, которым я пользуюсь каждый день и никогда не упоминаю.\n\n## Что унести\nСкучные инструменты живут дольше всех.",
    notes: &[
        ("phrase", "те, что видно целиком"),
        (
            "note",
            "Читатель спросил про резервные копии - выпуск об этом.",
        ),
    ],
    card: None,
    scenarios: &[
        [
            "Признаться в первой строке: это текстовый редактор 1998 года",
            "окно, которое не менялось двадцать лет",
            "скучные инструменты самих читателей",
        ],
        [
            "Рассказать про неделю, когда он чуть не сломался, а другого не нашлось",
            "папка резервных копий с названием «старое старое финал»",
            "почему скучное - это достоинство",
        ],
    ],
    concept: (
        "скучный инструмент",
        "Тот, что никогда не просит внимания и потому его удерживает.",
    ),
    terms: &[
        &["инструмент", "инструменты", "инструментов"],
        &["неделя", "недели", "неделю", "неделе"],
    ],
    collection: ("Первый сезон", "Первые десять выпусков."),
};
