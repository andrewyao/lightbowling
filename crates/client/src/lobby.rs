//! Who is playing, in the order they joined, and by which phone: one may be
//! passed between several.

use game::Length;

/// As many as there are balls for.
pub const MOST: usize = 3;
/// The longest a name may be.
const LONGEST: usize = 12;

/// Which arm someone bowls with.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    Left,
    #[default]
    Right,
}

impl Hand {
    /// What the pages call it.
    pub fn id(self) -> &'static str {
        match self {
            Hand::Left => "left",
            Hand::Right => "right",
        }
    }

    /// The one the pages call `id`. One that says nothing, as a page loaded
    /// before it was asked does, is taken to be the right.
    pub fn named(id: Option<&str>) -> Hand {
        match id {
            Some("left") => Hand::Left,
            _ => Hand::Right,
        }
    }

    pub fn other(self) -> Hand {
        match self {
            Hand::Left => Hand::Right,
            Hand::Right => Hand::Left,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Their phone's, by which it is known if it comes back.
    pub id: String,
    pub name: String,
    pub hand: Hand,
    /// Whether they want the bumpers up when they bowl.
    pub bumpers: bool,
    /// Whether they were the last to say they have the phone.
    has_phone: bool,
}

/// Why a phone may not play.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Nameless,
    Full,
    Started,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lobby {
    seats: Vec<Seat>,
    pub length: Length,
}

/// `name` as it is shown: one short line, or nothing.
fn tidy(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let name = words.join(" ");
    let shown = name.chars().filter(|c| !c.is_control());
    let short: String = shown.take(LONGEST).collect();
    short.trim_end().to_owned()
}

impl Lobby {
    pub fn seats(&self) -> &[Seat] {
        &self.seats
    }

    /// The place of the first to play by the phone `id`: whoever joined
    /// with it.
    pub fn place(&self, id: &str) -> Option<usize> {
        self.places(id).next()
    }

    /// The places of all who play by the phone `id`.
    pub fn places(&self, id: &str) -> impl Iterator<Item = usize> {
        let seats = self.seats.iter().enumerate();
        seats.filter(move |(_, s)| s.id == id).map(|(i, _)| i)
    }

    /// Whether the player at `place` plays by the phone `id`.
    pub fn owns(&self, id: &str, place: usize) -> bool {
        self.seats.get(place).is_some_and(|s| s.id == id)
    }

    /// Whether the player at `place` shares a phone, and has yet to say they
    /// have it.
    pub fn awaits_phone(&self, place: usize) -> bool {
        self.seats
            .get(place)
            .is_some_and(|s| !s.has_phone && self.places(&s.id).count() > 1)
    }

    /// The player at `place` has the phone, and whoever shares it has not.
    pub fn take_phone(&mut self, place: usize) {
        let Some(id) = self.seats.get(place).map(|s| s.id.clone()) else {
            return;
        };
        for (i, s) in self.seats.iter_mut().enumerate() {
            if s.id == id {
                s.has_phone = i == place;
            }
        }
    }

    /// Nobody is known to have a phone they share, as a game starts.
    pub fn forget_phones(&mut self) {
        for s in &mut self.seats {
            s.has_phone = false;
        }
    }

    /// Whether the phone `id` says how long the game is: the first to join.
    pub fn hosts(&self, id: &str) -> bool {
        self.place(id) == Some(0)
    }

    /// Seats the phone `id`, or finds it the seat it had. `started` is
    /// whether a game is on, when nobody new may join, nor change their name or hand.
    pub fn join(
        &mut self,
        id: &str,
        name: &str,
        hand: Hand,
        started: bool,
    ) -> Result<usize, Refused> {
        let place = self.place(id);
        if let Some(place) = place.filter(|_| started) {
            return Ok(place);
        }
        if started {
            return Err(Refused::Started);
        }
        let name = tidy(name);
        if name.is_empty() {
            return Err(Refused::Nameless);
        }
        if let Some(place) = place {
            self.seats[place].name = name;
            self.seats[place].hand = hand;
            return Ok(place);
        }
        if self.seats.len() >= MOST {
            return Err(Refused::Full);
        }
        self.sit(id, name, hand);
        Ok(self.seats.len() - 1)
    }

    fn sit(&mut self, id: &str, name: String, hand: Hand) {
        self.seats.push(Seat {
            id: id.to_owned(),
            name,
            hand,
            bumpers: false,
            has_phone: false,
        });
    }

    /// Seats another player who shares the phone `id`, if there is room.
    /// Says whether it did.
    pub fn add(&mut self, id: &str, name: &str, hand: Hand) -> bool {
        let name = tidy(name);
        let may = self.place(id).is_some() && self.seats.len() < MOST && !name.is_empty();
        if may {
            self.sit(id, name, hand);
        }
        may
    }

    /// Gives up the seat at `place`.
    pub fn remove(&mut self, place: usize) {
        if place < self.seats.len() {
            self.seats.remove(place);
        }
    }

    /// Gives up the seats of those `stays` is false of.
    pub fn keep(&mut self, stays: impl Fn(&str) -> bool) {
        self.seats.retain(|s| stays(&s.id));
    }

    /// Puts the bumpers up for the player at `place`, or down if they are up.
    /// Says which.
    pub fn switch_bumpers(&mut self, place: usize) -> bool {
        self.seats.get_mut(place).is_some_and(|s| {
            s.bumpers = !s.bumpers;
            s.bumpers
        })
    }

    pub fn hands(&self) -> Vec<Hand> {
        self.seats.iter().map(|s| s.hand).collect()
    }

    pub fn names(&self) -> Vec<String> {
        self.seats.iter().map(|s| s.name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Hand = Hand::Right;

    #[test]
    fn three_may_join_and_a_fourth_is_told_it_is_full() {
        let mut l = Lobby::default();
        assert_eq!(l.join("a", "Ana", R, false), Ok(0));
        assert_eq!(l.join("b", "Ben", R, false), Ok(1));
        assert_eq!(l.join("c", "Cy", R, false), Ok(2));
        assert_eq!(l.join("d", "Di", R, false), Err(Refused::Full));
        assert_eq!(l.names(), ["Ana", "Ben", "Cy"]);
    }

    #[test]
    fn a_phone_that_comes_back_has_its_seat_and_in_a_game_its_name() {
        let mut l = Lobby::default();
        l.join("a", "Ana", R, false).unwrap();
        l.join("b", "Ben", R, false).unwrap();
        l.switch_bumpers(0);
        assert_eq!(l.join("a", "Anna", R, false), Ok(0), "may think again");
        assert!(l.seats()[0].bumpers && !l.seats()[1].bumpers);
        assert_eq!(l.join("a", "", R, true), Ok(0));
        assert_eq!(l.names(), ["Anna", "Ben"]);
        assert_eq!(l.join("z", "Zed", R, true), Err(Refused::Started));
    }

    #[test]
    fn a_phone_may_be_shared_while_there_is_room() {
        let mut l = Lobby::default();
        assert!(!l.add("a", "Kim", R), "nobody has joined by it");
        l.join("a", "Ana", R, false).unwrap();
        l.join("b", "Ben", R, false).unwrap();
        assert!(!l.add("a", "  ", R));
        assert!(l.add("a", " Kim ", R));
        assert!(!l.add("a", "Lou", R) && !l.add("b", "Lou", R));
        assert_eq!(l.names(), ["Ana", "Ben", "Kim"]);
        assert_eq!(l.places("a").collect::<Vec<_>>(), [0, 2]);
        assert!(l.owns("a", 2) && !l.owns("b", 2));
        // As the game does on every frame, and a page does when it reloads.
        assert_eq!(l.join("a", "Anna", R, false), Ok(0));
        assert_eq!(l.names(), ["Anna", "Ben", "Kim"]);
        l.keep(|id| id != "a");
        assert_eq!(l.names(), ["Ben"], "they leave with their phone");
    }

    #[test]
    fn those_who_share_a_phone_each_have_their_own_hand() {
        let mut l = Lobby::default();
        l.join("a", "Ana", Hand::Left, false).unwrap();
        l.add("a", "Kim", R);
        assert_eq!(l.hands(), [Hand::Left, R]);
        // Whoever joined with it may think again, but not in a game.
        l.join("a", "Ana", R, false).unwrap();
        assert_eq!(l.hands(), [R, R]);
        l.join("a", "Ana", Hand::Left, true).unwrap();
        assert_eq!(l.hands(), [R, R]);
    }

    #[test]
    fn a_page_that_says_nothing_of_a_hand_has_the_right() {
        for hand in [Hand::Left, Hand::Right] {
            assert_eq!(Hand::named(Some(hand.id())), hand);
        }
        assert_eq!(Hand::named(None), Hand::Right);
    }

    #[test]
    fn a_shared_phone_is_awaited_whenever_it_changes_hands() {
        let mut l = Lobby::default();
        l.join("a", "Ana", R, false).unwrap();
        l.join("b", "Ben", R, false).unwrap();
        assert!(!l.awaits_phone(0), "it is theirs alone");
        l.add("a", "Kim", R);
        assert!(l.awaits_phone(0) && !l.awaits_phone(1) && l.awaits_phone(2));
        l.take_phone(0);
        l.take_phone(1);
        assert!(!l.awaits_phone(0) && l.awaits_phone(2));
        l.take_phone(2);
        assert!(l.awaits_phone(0) && !l.awaits_phone(2));
        l.forget_phones();
        assert!(l.awaits_phone(2));
        l.remove(2);
        assert!(!l.awaits_phone(0));
    }

    #[test]
    fn a_name_is_wanted_and_kept_short_and_on_one_line() {
        let mut l = Lobby::default();
        assert_eq!(l.join("a", " \n\t ", R, false), Err(Refused::Nameless));
        l.join("a", "  Bartholomew\n the  Great ", R, false)
            .unwrap();
        assert_eq!(l.names(), ["Bartholomew"]);
        l.join("b", "Zoë 🎳", R, false).unwrap();
        assert_eq!(l.seats()[1].name, "Zoë 🎳");
    }

    #[test]
    fn the_first_to_join_hosts_and_passes_it_on_by_leaving() {
        let mut l = Lobby::default();
        l.join("a", "Ana", R, false).unwrap();
        l.join("b", "Ben", R, false).unwrap();
        assert!(l.hosts("a") && !l.hosts("b") && !l.hosts("nobody"));
        l.keep(|id| id != "a");
        assert!(l.hosts("b"));
    }
}
