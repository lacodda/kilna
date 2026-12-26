//! How strong each of a number of things is, from which won when two of them
//! were held side by side.
//!
//! The model is Bradley and Terry's: one of strength `a` is preferred to one
//! of strength `b` with the probability `a / (a + b)`, and the strengths are
//! the ones that make the answers given the likeliest. Unlike a running
//! rating (Elo) it does not depend on the order the answers came in, so an
//! answer taken back leaves no trace.

/// How much of a win, and of a loss, everything has against an average one
/// before the first answer. Without it a work that won its only pair would be
/// infinitely strong, and two groups never held against each other could not
/// be put in one order.
const PRIOR: f64 = 0.5;

/// Rounds enough for thousands of answers; most settle in a few dozen.
const ROUNDS: usize = 1_000;

/// When no strength moves by more than this between rounds, they are found.
const SETTLED: f64 = 1e-9;

/// One answer: the places of the two in the list, and how much of the win is
/// the first one's - all, none, or half when neither was stronger.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    pub one: usize,
    pub other: usize,
    pub won: f64,
}

/// The strength of each of `count`, as a logarithm: 0 is an average one.
pub fn strengths(count: usize, held: &[Held]) -> Vec<f64> {
    let mut wins = vec![PRIOR; count];
    let mut against: Vec<Vec<usize>> = vec![Vec::new(); count];
    for answer in held {
        wins[answer.one] += answer.won;
        wins[answer.other] += 1.0 - answer.won;
        against[answer.one].push(answer.other);
        against[answer.other].push(answer.one);
    }
    let mut strong = vec![1.0_f64; count];
    for _ in 0..ROUNDS {
        // Every strength from those of the round before, so that the order of
        // the list has no say in the result.
        let next: Vec<f64> = (0..count)
            .map(|at| {
                let met: f64 = against[at]
                    .iter()
                    .map(|&other| 1.0 / (strong[at] + strong[other]))
                    .sum();
                wins[at] / (met + 2.0 * PRIOR / (strong[at] + 1.0))
            })
            .collect();
        let moved = strong
            .iter()
            .zip(&next)
            .map(|(was, is)| (was.ln() - is.ln()).abs())
            .fold(0.0, f64::max);
        strong = next;
        if moved < SETTLED {
            break;
        }
    }
    strong.into_iter().map(f64::ln).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(one: usize, other: usize) -> Held {
        Held {
            one,
            other,
            won: 1.0,
        }
    }

    #[test]
    fn who_beats_the_strong_is_stronger() {
        // 0 beat 1, 1 beat 2, and 3 beat only the last.
        let found = strengths(4, &[beat(0, 1), beat(1, 2), beat(3, 2)]);
        assert!(found[0] > found[1] && found[1] > found[2], "{found:?}");
        assert!(found[0] > found[3], "{found:?}");
        assert!(found.iter().all(|one| one.is_finite()), "{found:?}");
    }

    #[test]
    fn nothing_said_is_average_and_neither_moves_nothing() {
        assert_eq!(strengths(2, &[]), vec![0.0, 0.0]);
        let even = Held {
            one: 0,
            other: 1,
            won: 0.5,
        };
        for one in strengths(2, &[even]) {
            assert!(one.abs() < 1e-6);
        }
    }

    #[test]
    fn the_order_of_the_answers_has_no_say() {
        let mut answers = vec![beat(0, 1), beat(1, 2), beat(2, 0), beat(0, 2), beat(3, 1)];
        let told = strengths(4, &answers);
        answers.reverse();
        for (one, other) in told.iter().zip(strengths(4, &answers)) {
            assert!((one - other).abs() < 1e-6);
        }
    }

    #[test]
    fn it_settles_on_a_whole_catalogue() {
        // 200 works, each held against the ten that follow it, the earlier
        // always the stronger.
        let held: Vec<Held> = (0..200)
            .flat_map(|one| (one + 1..(one + 11).min(200)).map(move |other| beat(one, other)))
            .collect();
        let found = strengths(200, &held);
        assert!(found.windows(2).all(|pair| pair[0] > pair[1]));
    }
}
