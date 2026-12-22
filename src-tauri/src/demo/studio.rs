//! What Studio's demo adds so that each screen the documentation shows has
//! something on it (v0.203): the canon beyond its passport, an experiment
//! in the lab, a board of cover ideas drawn in styles of the library, the
//! clip's storyboard and the first comments. Made up and neutral, in
//! English and in Russian, like the rest of the demo.

use rusqlite::Connection;

use crate::actions;
use crate::error::Result;
use crate::note::{Being, CastPart, NewNote, NotePatch};
use crate::profile::config::ProfileConfig;

/// The works the rest of the demo made that this one builds on.
pub(super) struct Found<'a> {
    /// The works made from it, each with its kind.
    pub derived: &'a [(String, String)],
}

/// The words of Studio's screens, in one language.
struct Words {
    voice: &'static str,
    place: Card,
    theme: Card,
    people: [Person; 4],
    /// What the first of them is to the second, and the second to the third.
    beside: [&'static str; 2],
    experiment: &'static str,
    trials: [Trial; 3],
    styles: [Style; 3],
    ideas: [Idea; 3],
    scenes: [Scene; 4],
    comments: [Comment; 3],
}

struct Card {
    name: &'static str,
    body: &'static str,
    /// Facts, each a section and what it says.
    facts: [(&'static str, &'static str); 2],
}

/// Somebody the songs are about.
struct Person {
    name: &'static str,
    role: &'static str,
    part: CastPart,
    being: Being,
    group: &'static str,
    starred: bool,
    looks: &'static str,
}

struct Trial {
    angle: &'static str,
    body: &'static str,
    outcome: &'static str,
    kept: Option<bool>,
}

struct Style {
    type_key: &'static str,
    family: &'static str,
    name: &'static str,
    description: &'static str,
}

struct Idea {
    angle: &'static str,
    headline: &'static str,
    idea: &'static str,
    scene: &'static str,
    starred: bool,
    mine: bool,
}

struct Scene {
    section: &'static str,
    shot: &'static str,
    from: f64,
    to: f64,
    description: &'static str,
}

struct Comment {
    author: &'static str,
    body: &'static str,
    reply: Option<&'static str>,
}

const ENGLISH: Words = Words {
    voice: "Quiet and close, as if the singer sat in the next seat. No shouting choruses.",
    place: Card {
        name: "The harbour at low tide",
        body: "A small harbour that empties at noon: boats on the mud, gulls, a café that opens late.",
        facts: [
            (
                "identity",
                "A made-up harbour town in the north; the songs come back to it.",
            ),
            (
                "looks",
                "Grey mud, green hulls leaning, rope and rust, a low white sun.",
            ),
        ],
    },
    theme: Card {
        name: "Light that stays",
        body: "What is left lit when everyone has gone: lanterns, a window, a lamp on a timer.",
        facts: [
            (
                "identity",
                "The thread through the album: small lights that outlast the evening.",
            ),
            (
                "motifs",
                "Paper lanterns, a lit window seen from a train, a kettle's red dot.",
            ),
        ],
    },
    people: [
        Person {
            name: "The lantern keeper",
            role: "Lights the bridge every evening",
            part: CastPart::Main,
            being: Being::Human,
            group: "The harbour",
            starred: true,
            looks: "Fifty, a wax-stained apron, a brass lighter on a string.",
        },
        Person {
            name: "Fen",
            role: "Runs the café that opens late",
            part: CastPart::Supporting,
            being: Being::Human,
            group: "The harbour",
            starred: false,
            looks: "A red scarf, sleeves rolled up, flour on one elbow.",
        },
        Person {
            name: "Button",
            role: "The café's cat, asleep in every other song",
            part: CastPart::Episodic,
            being: Being::Animal,
            group: "The harbour",
            starred: false,
            looks: "Black, one white paw, a torn ear.",
        },
        Person {
            name: "The last train",
            role: "Heard more often than seen",
            part: CastPart::Episodic,
            being: Being::Other,
            group: "The road",
            starred: false,
            looks: "Three lit windows moving along the far shore.",
        },
    ],
    beside: ["neighbour of", "keeps"],
    experiment: "Lantern light, three ways",
    trials: [
        Trial {
            angle: "gouache",
            body: "Paper lanterns on a wooden fence at dusk, soft gouache, visible brush strokes, warm light against cold blue.",
            outcome: "Warm and quiet - the album's look.",
            kept: Some(true),
        },
        Trial {
            angle: "photograph",
            body: "Paper lanterns on a wooden fence at dusk, 35 mm film photograph, shallow focus, grain.",
            outcome: "Too real: the lanterns read as a shop display.",
            kept: Some(false),
        },
        Trial {
            angle: "linocut",
            body: "Paper lanterns on a wooden fence at dusk, two-colour linocut, cream paper, rust ink.",
            outcome: "Strong for a single; to try on the next one.",
            kept: None,
        },
    ],
    styles: [
        Style {
            type_key: "image-style",
            family: "classic",
            name: "Soft gouache",
            description: "Matte gouache with visible strokes, warm lights on cool grounds, edges left soft.",
        },
        Style {
            type_key: "typography",
            family: "editorial-serif",
            name: "Hand-set serif",
            description: "A small serif set by hand, slightly uneven, letter-spaced, never bold.",
        },
        Style {
            type_key: "lighting",
            family: "",
            name: "Lantern glow",
            description: "Low warm point lights in a blue hour, long soft shadows, no hard highlights.",
        },
    ],
    ideas: [
        Idea {
            angle: "the fence",
            headline: "Two missing",
            idea: "A row of paper lanterns on a fence, with two gaps where the wind took them.",
            scene: "Dusk in a back garden, warm paper light against a cold blue sky.",
            starred: true,
            mine: true,
        },
        Idea {
            angle: "one lantern",
            headline: "The one that stayed lit",
            idea: "A single lantern still burning, the rest gone dark around it.",
            scene: "Light rain, the lantern close up, the fence blurred behind.",
            starred: false,
            mine: false,
        },
        Idea {
            angle: "the morning after",
            headline: "Counting",
            idea: "A child's hand pointing at the lanterns left on the fence.",
            scene: "Grey morning, wet grass, the lanterns unlit.",
            starred: false,
            mine: false,
        },
    ],
    scenes: [
        Scene {
            section: "Verse 1",
            shot: "wide",
            from: 0.0,
            to: 12.0,
            description: "The garden at dusk: the fence, the lanterns being hung one by one.",
        },
        Scene {
            section: "Verse 1",
            shot: "close",
            from: 12.0,
            to: 24.0,
            description: "Hands lighting a lantern; the paper catches the glow.",
        },
        Scene {
            section: "Chorus",
            shot: "medium",
            from: 24.0,
            to: 40.0,
            description: "The wind rises; two lanterns lift off the fence and drift away.",
        },
        Scene {
            section: "Chorus",
            shot: "detail",
            from: 40.0,
            to: 52.0,
            description: "The gaps on the fence; rain starts on the paper of the ones that stayed.",
        },
    ],
    comments: [
        Comment {
            author: "@harbour_lights",
            body: "The second chorus got me. Is the album out this year?",
            reply: Some("Thank you! In the spring - the clip comes first."),
        },
        Comment {
            author: "@nightferry",
            body: "Count the ones that stayed - I have been singing it all day.",
            reply: None,
        },
        Comment {
            author: "@glass_orchard_fan",
            body: "Please make a slowed version.",
            reply: None,
        },
    ],
};

const RUSSIAN: Words = Words {
    voice: "Тихо и близко, будто поющий сидит на соседнем месте. Без кричащих припевов.",
    place: Card {
        name: "Гавань в отлив",
        body: "Маленькая гавань, которая пустеет к полудню: лодки на иле, чайки, кафе, которое открывается поздно.",
        facts: [
            (
                "identity",
                "Выдуманный портовый городок на севере; песни возвращаются к нему.",
            ),
            (
                "looks",
                "Серый ил, накренившиеся зелёные борта, канаты и ржавчина, низкое белое солнце.",
            ),
        ],
    },
    theme: Card {
        name: "Свет, который остаётся",
        body: "То, что горит, когда все ушли: фонари, окно, лампа на таймере.",
        facts: [
            (
                "identity",
                "Нить через весь альбом: маленькие огни, которые переживают вечер.",
            ),
            (
                "motifs",
                "Бумажные фонари, окно, увиденное из поезда, красная точка чайника.",
            ),
        ],
    },
    people: [
        Person {
            name: "Фонарщица",
            role: "Каждый вечер зажигает мост",
            part: CastPart::Main,
            being: Being::Human,
            group: "Гавань",
            starred: true,
            looks: "Лет пятьдесят, фартук в пятнах воска, латунная зажигалка на шнурке.",
        },
        Person {
            name: "Фен",
            role: "Хозяин кафе, которое открывается поздно",
            part: CastPart::Supporting,
            being: Being::Human,
            group: "Гавань",
            starred: false,
            looks: "Красный шарф, закатанные рукава, мука на локте.",
        },
        Person {
            name: "Пуговица",
            role: "Кошка из кафе, спит в каждой второй песне",
            part: CastPart::Episodic,
            being: Being::Animal,
            group: "Гавань",
            starred: false,
            looks: "Чёрная, одна лапа белая, рваное ухо.",
        },
        Person {
            name: "Последний поезд",
            role: "Его чаще слышно, чем видно",
            part: CastPart::Episodic,
            being: Being::Other,
            group: "Дорога",
            starred: false,
            looks: "Три освещённых окна движутся вдоль дальнего берега.",
        },
    ],
    beside: ["соседи", "хозяин"],
    experiment: "Свет фонарей, три способа",
    trials: [
        Trial {
            angle: "гуашь",
            body: "Paper lanterns on a wooden fence at dusk, soft gouache, visible brush strokes, warm light against cold blue.",
            outcome: "Тепло и тихо - это облик альбома.",
            kept: Some(true),
        },
        Trial {
            angle: "фотография",
            body: "Paper lanterns on a wooden fence at dusk, 35 mm film photograph, shallow focus, grain.",
            outcome: "Слишком всерьёз: фонари читаются как витрина.",
            kept: Some(false),
        },
        Trial {
            angle: "линогравюра",
            body: "Paper lanterns on a wooden fence at dusk, two-colour linocut, cream paper, rust ink.",
            outcome: "Сильно для сингла; попробовать на следующем.",
            kept: None,
        },
    ],
    styles: [
        Style {
            type_key: "image-style",
            family: "classic",
            name: "Мягкая гуашь",
            description: "Матовая гуашь с видимыми мазками, тёплые огни на холодном фоне, мягкие края.",
        },
        Style {
            type_key: "typography",
            family: "editorial-serif",
            name: "Ручной набор с засечками",
            description: "Небольшая антиква, набранная вручную, чуть неровная, в разрядку, никогда не жирная.",
        },
        Style {
            type_key: "lighting",
            family: "",
            name: "Свет фонарей",
            description: "Низкие тёплые точки света в синий час, длинные мягкие тени, без жёстких бликов.",
        },
    ],
    ideas: [
        Idea {
            angle: "забор",
            headline: "Двух не хватает",
            idea: "Ряд бумажных фонарей на заборе и два пустых места, где их унёс ветер.",
            scene: "Сумерки в саду, тёплый бумажный свет на холодном синем небе.",
            starred: true,
            mine: true,
        },
        Idea {
            angle: "один фонарь",
            headline: "Тот, что горит",
            idea: "Один фонарь ещё горит, остальные вокруг погасли.",
            scene: "Мелкий дождь, фонарь крупно, забор размыт позади.",
            starred: false,
            mine: false,
        },
        Idea {
            angle: "утро после",
            headline: "Считаем",
            idea: "Детская рука показывает на фонари, оставшиеся на заборе.",
            scene: "Серое утро, мокрая трава, фонари не горят.",
            starred: false,
            mine: false,
        },
    ],
    scenes: [
        Scene {
            section: "Куплет 1",
            shot: "wide",
            from: 0.0,
            to: 12.0,
            description: "Сад в сумерках: забор, фонари вешают один за другим.",
        },
        Scene {
            section: "Куплет 1",
            shot: "close",
            from: 12.0,
            to: 24.0,
            description: "Руки зажигают фонарь; бумага ловит свет.",
        },
        Scene {
            section: "Припев",
            shot: "medium",
            from: 24.0,
            to: 40.0,
            description: "Поднимается ветер; два фонаря срываются с забора и уплывают.",
        },
        Scene {
            section: "Припев",
            shot: "detail",
            from: 40.0,
            to: 52.0,
            description: "Пустые места на заборе; дождь начинается на бумаге тех, что остались.",
        },
    ],
    comments: [
        Comment {
            author: "@ogni_gavani",
            body: "Второй припев зацепил. Альбом выйдет в этом году?",
            reply: Some("Спасибо! Весной - сначала клип."),
        },
        Comment {
            author: "@nochnoy_parom",
            body: "«Считай те, что остались» - пою весь день.",
            reply: None,
        },
        Comment {
            author: "@steklyanny_sad",
            body: "Сделайте, пожалуйста, замедленную версию.",
            reply: None,
        },
    ],
};

/// Put Studio's screens into the space, counting into `report` the works
/// (the experiment) and the notes (the canon's cards) it made.
pub(super) fn seed(
    conn: &Connection,
    config: &ProfileConfig,
    russian: bool,
    found: &Found<'_>,
    report: &mut super::DemoReport,
) -> Result<()> {
    let words = if russian { &RUSSIAN } else { &ENGLISH };
    report.notes += canon(conn, config, words)?;
    let styles = styles(conn, config, words)?;
    // The ideas are for what goes out under a cover - the clip, which the
    // documentation's picture of the board opens.
    let clip = found.derived.iter().find(|(kind, _)| kind == "video");
    if let Some((_, covered)) = clip.or_else(|| {
        found
            .derived
            .iter()
            .find(|(kind, _)| config.vocabulary(kind).cover)
    }) {
        ideas(conn, covered, words, &styles)?;
    }
    if let Some((_, clip)) = clip {
        scenes(conn, clip, words)?;
        comments(conn, clip, words)?;
    }
    report.works += experiment(conn, config, words)?;
    Ok(())
}

/// The canon beyond its passport: how the channel sounds, a place and a
/// theme of its songs, each with what is known of it, and the theme tied
/// to the place. Answers with how many cards it made.
fn canon(conn: &Connection, config: &ProfileConfig, words: &Words) -> Result<usize> {
    use crate::canon::fact::NewFact;
    let profile_id = actions::active_profile_id(conn)?;
    if let Some(passport) = crate::note::root_card(conn, &profile_id, config)? {
        actions::canon::add_fact(
            conn,
            NewFact {
                note_id: passport.id.clone(),
                section: "voice".into(),
                body: words.voice.into(),
                ..NewFact::default()
            },
        )?;
    }
    let mut made = Vec::new();
    for (kind, card) in [("location", &words.place), ("theme", &words.theme)] {
        if config.card_kind(kind).is_none() {
            continue;
        }
        let note = actions::canon::create_card(
            conn,
            NewNote {
                body: card.body.to_owned(),
                kind: Some(kind.to_owned()),
                title: Some(card.name.to_owned()),
                ..NewNote::default()
            },
        )?;
        actions::canon::add_facts(
            conn,
            card.facts
                .iter()
                .map(|(section, body)| NewFact {
                    note_id: note.id.clone(),
                    section: (*section).to_owned(),
                    body: (*body).to_owned(),
                    ..NewFact::default()
                })
                .collect(),
        )?;
        made.push(note.id);
    }
    if let [place, theme] = made.as_slice() {
        actions::canon::relate(
            conn,
            crate::canon::link::NewCanonLink {
                from_id: theme.clone(),
                to_id: place.clone(),
                kind: Some("place".into()),
                label: None,
                back_label: None,
                layer: None,
            },
        )?;
    }
    Ok(made.len() + people(conn, config, words)?)
}

/// The people of the songs, in their groups, two of them tied to each other.
/// Answers with how many it made.
fn people(conn: &Connection, config: &ProfileConfig, words: &Words) -> Result<usize> {
    use crate::canon::fact::NewFact;
    if config.card_kind("character").is_none() {
        return Ok(0);
    }
    let mut made = Vec::new();
    for person in &words.people {
        let card = actions::canon::create_card(
            conn,
            NewNote {
                kind: Some("character".into()),
                title: Some(person.name.to_owned()),
                ..NewNote::default()
            },
        )?;
        actions::canon::set_character(
            conn,
            &card.id,
            NotePatch {
                role: Some(Some(person.role.to_owned())),
                part: Some(Some(person.part)),
                being: Some(Some(person.being)),
                starred: Some(person.starred),
                ..NotePatch::default()
            },
            Some(vec![person.group.to_owned()]),
        )?;
        actions::canon::add_fact(
            conn,
            NewFact {
                note_id: card.id.clone(),
                section: "looks".into(),
                body: person.looks.to_owned(),
                ..NewFact::default()
            },
        )?;
        made.push(card.id);
    }
    // The café is on the bridge the keeper lights, and the cat is its own.
    for (from, to) in [(0, 1), (1, 2)] {
        actions::canon::relate(
            conn,
            crate::canon::link::NewCanonLink {
                from_id: made[from].clone(),
                to_id: made[to].clone(),
                kind: None,
                label: Some(words.beside[from].to_owned()),
                back_label: None,
                layer: None,
            },
        )?;
    }
    Ok(made.len())
}

/// Styles of the library the cover ideas are drawn in: a picture's style, a
/// lettering, a light. Answers with their ids, in the order of `words`.
fn styles(conn: &Connection, config: &ProfileConfig, words: &Words) -> Result<Vec<Option<String>>> {
    let mut made = Vec::new();
    for style in &words.styles {
        if config.style_type(style.type_key).is_none() {
            made.push(None);
            continue;
        }
        let brick = actions::style::create(
            conn,
            crate::style_brick::NewStyleBrick {
                type_key: style.type_key.to_owned(),
                name: style.name.to_owned(),
                description: Some(style.description.to_owned()),
                family: (!style.family.is_empty()).then(|| style.family.to_owned()),
                ..crate::style_brick::NewStyleBrick::default()
            },
        )?;
        made.push(Some(brick.id));
    }
    Ok(made)
}

/// The cover board of what the song goes out as: the person's own idea,
/// starred and drawn in the library's styles, and two of the assistant's
/// beside it.
fn ideas(conn: &Connection, work_id: &str, words: &Words, styles: &[Option<String>]) -> Result<()> {
    use crate::cover::idea::{NewIdea, Source, Verdict};
    for idea in &words.ideas {
        let mut concept = crate::cover::Cover {
            idea: idea.idea.to_owned(),
            scene: idea.scene.to_owned(),
            ..crate::cover::Cover::default()
        };
        if idea.starred {
            concept.bricks.style = styles.first().cloned().flatten();
            concept.bricks.typography = styles.get(1).cloned().flatten();
        }
        actions::idea::create(
            conn,
            NewIdea {
                work_id: work_id.to_owned(),
                source: if idea.mine { Source::Own } else { Source::Ai },
                from_work_id: None,
                angle: idea.angle.to_owned(),
                headline: idea.headline.to_owned(),
                concept,
                verdict: idea.starred.then_some(Verdict::Star),
                proposal_message_id: None,
            },
        )?;
    }
    Ok(())
}

/// The clip's storyboard: four scenes over the first verse and chorus.
fn scenes(conn: &Connection, clip: &str, words: &Words) -> Result<()> {
    for scene in &words.scenes {
        actions::scene::create(
            conn,
            crate::scene::NewScene {
                work_id: clip.to_owned(),
                section: Some(scene.section.to_owned()),
                starts_at: Some(scene.from),
                ends_at: Some(scene.to),
                shot_type: Some(scene.shot.to_owned()),
                description: Some(scene.description.to_owned()),
                ..crate::scene::NewScene::default()
            },
        )?;
    }
    Ok(())
}

/// The first comments on the clip - on its teaser, as it is not out yet,
/// so they carry no day - one of them answered.
fn comments(conn: &Connection, clip: &str, words: &Words) -> Result<()> {
    for comment in &words.comments {
        actions::comment::create(
            conn,
            crate::comment::NewComment {
                channel: "YouTube".into(),
                body: comment.body.to_owned(),
                work_id: Some(clip.to_owned()),
                author: Some(comment.author.to_owned()),
                reply: comment.reply.map(str::to_owned),
                ..crate::comment::NewComment::default()
            },
        )?;
    }
    Ok(())
}

/// An experiment in the lab: one picture tried three ways, one kept, one
/// dropped, one still to judge. Answers with the works it made.
fn experiment(conn: &Connection, config: &ProfileConfig, words: &Words) -> Result<usize> {
    let Some(kind) = config.work_kinds.iter().find(|kind| kind.lab.is_some()) else {
        return Ok(0);
    };
    let work = actions::work::create(
        conn,
        crate::work::NewWork {
            kind: kind.key.clone(),
            title: words.experiment.to_owned(),
            ..crate::work::NewWork::default()
        },
    )?;
    for trial in &words.trials {
        actions::trial::create(
            conn,
            crate::lab::trial::NewTrial {
                work_id: work.id.clone(),
                angle: Some(trial.angle.to_owned()),
                body: Some(trial.body.to_owned()),
                outcome: Some(trial.outcome.to_owned()),
                verdict: trial.kept.map(|kept| {
                    if kept {
                        crate::lab::trial::Verdict::Keep
                    } else {
                        crate::lab::trial::Verdict::Drop
                    }
                }),
                ..crate::lab::trial::NewTrial::default()
            },
        )?;
    }
    Ok(1)
}
