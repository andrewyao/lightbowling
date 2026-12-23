//! A player's score card.

/// How many frames a game has.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Length {
    Five,
    #[default]
    Ten,
}

impl Length {
    pub fn frames(self) -> usize {
        match self {
            Length::Five => 5,
            Length::Ten => 10,
        }
    }

    pub fn of(frames: usize) -> Option<Length> {
        [Length::Five, Length::Ten]
            .into_iter()
            .find(|l| l.frames() == frames)
    }
}

/// The pins each ball of each frame knocked down. The last frame has a
/// third ball after a strike or a spare.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    length: Length,
    frames: Vec<Vec<u8>>,
}

/// Pins left standing for the next ball after `balls`, a full rack
/// standing again whenever the last was cleared.
fn standing(balls: &[u8]) -> u8 {
    balls.iter().fold(10, |up, &fell| match up - fell.min(up) {
        0 => 10,
        left => left,
    })
}

impl Card {
    pub fn new(length: Length) -> Card {
        Card {
            length,
            frames: Vec::new(),
        }
    }

    pub fn length(&self) -> Length {
        self.length
    }

    pub fn frames(&self) -> &[Vec<u8>] {
        &self.frames
    }

    fn complete(&self, frame: usize) -> bool {
        let Some(balls) = self.frames.get(frame) else {
            return false;
        };
        let two: u8 = balls.iter().take(2).sum();
        if frame + 1 == self.length.frames() {
            balls.len() == 3 || (balls.len() == 2 && two < 10)
        } else {
            balls.len() == 2 || two == 10
        }
    }

    /// The frame the next ball is for: as many as there are once done.
    pub fn frame(&self) -> usize {
        match self.frames.len() {
            0 => 0,
            n if self.complete(n - 1) => n,
            n => n - 1,
        }
    }

    pub fn done(&self) -> bool {
        self.frame() == self.length.frames()
    }

    /// The balls thrown so far in the frame the next ball is for.
    fn balls(&self) -> &[u8] {
        self.frames.get(self.frame()).map_or(&[], Vec::as_slice)
    }

    /// Pins standing for the next ball.
    pub fn standing(&self) -> u8 {
        standing(self.balls())
    }

    /// Marks down a ball that felled `pins`.
    pub fn roll(&mut self, pins: u8) {
        if self.done() {
            return;
        }
        let pins = pins.min(self.standing());
        let frame = self.frame();
        if frame == self.frames.len() {
            self.frames.push(Vec::new());
        }
        self.frames[frame].push(pins);
    }

    /// Marks the rest of this frame's balls down as misses.
    pub fn skip(&mut self) {
        let frame = self.frame();
        while self.frame() == frame && !self.done() {
            self.roll(0);
        }
    }

    /// The running total after each frame, `None` while it waits on balls
    /// still to come.
    pub fn totals(&self) -> Vec<Option<u32>> {
        let balls: Vec<u8> = self.frames.iter().flatten().copied().collect();
        let mut first = 0;
        let mut total = Some(0);
        self.frames
            .iter()
            .map(|frame| {
                let cleared = frame.iter().take(2).sum::<u8>() >= 10;
                let counted = if cleared { 3 } else { 2 };
                let worth = balls
                    .get(first..first + counted)
                    .map(|b| b.iter().map(|&p| u32::from(p)).sum::<u32>());
                first += frame.len();
                total = total.zip(worth).map(|(t, w)| t + w);
                total
            })
            .collect()
    }

    /// The score as it stands: every pin so far, and the bonuses known.
    pub fn total(&self) -> u32 {
        let known = self.totals().into_iter().flatten().last().unwrap_or(0);
        let counted = self.totals().iter().flatten().count();
        let since: u32 = self.frames[counted..]
            .iter()
            .flatten()
            .map(|&p| u32::from(p))
            .sum();
        known + since
    }

    /// Each ball of `frame` as a score sheet writes it.
    pub fn marks(&self, frame: usize) -> Vec<String> {
        let Some(balls) = self.frames.get(frame) else {
            return Vec::new();
        };
        balls
            .iter()
            .enumerate()
            .map(|(i, &pins)| match (standing(&balls[..i]), pins) {
                (_, 0) => "–".to_owned(),
                (10, 10) if i == 0 || standing(&balls[..i - 1]) == balls[i - 1] => "X".to_owned(),
                (up, _) if up == pins => "/".to_owned(),
                _ => pins.to_string(),
            })
            .collect()
    }

    /// Strikes in a row up to the last ball thrown.
    pub fn streak(&self) -> usize {
        let mut run = 0;
        for frame in 0..self.frames.len() {
            for mark in self.marks(frame) {
                run = if mark == "X" { run + 1 } else { 0 };
            }
        }
        run
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(length: Length, balls: &[u8]) -> Card {
        let mut c = Card::new(length);
        for &b in balls {
            assert!(!c.done(), "more balls than the game has: {balls:?}");
            c.roll(b);
        }
        c
    }

    #[test]
    fn whole_games_score_as_the_rules_say() {
        let spares = [5; 21];
        let open = [9, 0].repeat(10);
        // A game whose card is known: 133.
        let mixed = [1, 4, 4, 5, 6, 4, 5, 5, 10, 0, 1, 7, 3, 6, 4, 10, 2, 8, 6];
        for (length, balls, score) in [
            (Length::Ten, &[10; 12][..], 300),
            (Length::Five, &[10; 7], 150),
            (Length::Ten, &spares, 150),
            (Length::Five, &spares[..11], 75),
            (Length::Ten, &open, 90),
            (Length::Five, &open[..10], 45),
            (Length::Ten, &[0; 20], 0),
            (Length::Ten, &mixed, 133),
        ] {
            let c = card(length, balls);
            assert!(c.done(), "{balls:?}");
            assert_eq!(c.total(), score, "{balls:?}");
            assert_eq!(c.totals().last(), Some(&Some(score)));
        }
    }

    #[test]
    fn a_strike_and_a_spare_wait_for_their_bonus() {
        assert_eq!(card(Length::Ten, &[10]).totals(), [None]);
        assert_eq!(card(Length::Ten, &[10, 3]).totals(), [None, None]);
        assert_eq!(
            card(Length::Ten, &[10, 3, 4]).totals(),
            [Some(17), Some(24)]
        );
        assert_eq!(card(Length::Ten, &[6, 4]).totals(), [None]);
        assert_eq!(card(Length::Ten, &[6, 4, 5]).totals(), [Some(15), None]);
        assert_eq!(card(Length::Ten, &[10, 3]).total(), 13);
    }

    #[test]
    fn the_last_frame_racks_again_only_when_cleared() {
        for (balls, up, done) in [
            (&[10][..], 10, false),
            (&[10, 10], 10, false),
            (&[10, 4], 6, false),
            (&[4, 6], 10, false),
            (&[4], 6, false),
            (&[4, 5], 10, true),
            (&[10, 10, 10], 10, true),
        ] {
            let mut c = card(Length::Five, &[0; 8]);
            for &b in balls {
                c.roll(b);
            }
            assert_eq!((c.standing(), c.done()), (up, done), "{balls:?}");
        }
    }

    #[test]
    fn a_skipped_frame_scores_only_what_it_had() {
        let mut c = card(Length::Ten, &[10, 3]);
        c.skip();
        assert_eq!(c.frames(), [vec![10], vec![3, 0]]);
        assert_eq!((c.frame(), c.total()), (2, 16));
        let mut c = card(Length::Five, &[0; 8]);
        c.roll(10);
        c.skip();
        assert!(c.done());
        assert_eq!(c.total(), 10);
    }

    #[test]
    fn marks_are_written_as_on_a_sheet() {
        let mut c = card(Length::Five, &[10, 0, 10, 7, 3, 0, 9]);
        for b in [10, 4, 6] {
            c.roll(b);
        }
        let marks: Vec<String> = (0..5).map(|f| c.marks(f).join("")).collect();
        assert_eq!(marks, ["X", "–/", "7/", "–9", "X4/"]);
        assert_eq!(card(Length::Five, &[10, 10, 3]).streak(), 0);
        assert_eq!(card(Length::Five, &[10; 7]).streak(), 7);
        assert_eq!(card(Length::Five, &[3, 7, 10]).streak(), 1);
    }
}
