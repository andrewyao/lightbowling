//! Who is playing: the phones that have joined, in the order they did.

use game::Length;

/// As many as there are balls for.
pub const MOST: usize = 3;
/// The longest a name may be.
const LONGEST: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// The phone's, by which it is known if it comes back.
    pub id: String,
    pub name: String,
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

    pub fn place(&self, id: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.id == id)
    }

    /// Whether the phone `id` says how long the game is: the first to join.
    pub fn hosts(&self, id: &str) -> bool {
        self.place(id) == Some(0)
    }

    /// Seats the phone `id`, or finds it the seat it had. `started` is
    /// whether a game is on, when nobody new may join, nor change their name.
    pub fn join(&mut self, id: &str, name: &str, started: bool) -> Result<usize, Refused> {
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
            return Ok(place);
        }
        if self.seats.len() >= MOST {
            return Err(Refused::Full);
        }
        self.seats.push(Seat {
            id: id.to_owned(),
            name,
        });
        Ok(self.seats.len() - 1)
    }

    /// Gives up the seats of those `stays` is false of.
    pub fn keep(&mut self, stays: impl Fn(&str) -> bool) {
        self.seats.retain(|s| stays(&s.id));
    }

    pub fn names(&self) -> Vec<String> {
        self.seats.iter().map(|s| s.name.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_may_join_and_a_fourth_is_told_it_is_full() {
        let mut l = Lobby::default();
        assert_eq!(l.join("a", "Ana", false), Ok(0));
        assert_eq!(l.join("b", "Ben", false), Ok(1));
        assert_eq!(l.join("c", "Cy", false), Ok(2));
        assert_eq!(l.join("d", "Di", false), Err(Refused::Full));
        assert_eq!(l.names(), ["Ana", "Ben", "Cy"]);
    }

    #[test]
    fn a_phone_that_comes_back_has_its_seat_and_in_a_game_its_name() {
        let mut l = Lobby::default();
        l.join("a", "Ana", false).unwrap();
        l.join("b", "Ben", false).unwrap();
        assert_eq!(l.join("a", "Anna", false), Ok(0), "may think again");
        assert_eq!(l.join("a", "", true), Ok(0));
        assert_eq!(l.names(), ["Anna", "Ben"]);
        assert_eq!(l.join("z", "Zed", true), Err(Refused::Started));
    }

    #[test]
    fn a_name_is_wanted_and_kept_short_and_on_one_line() {
        let mut l = Lobby::default();
        assert_eq!(l.join("a", " \n\t ", false), Err(Refused::Nameless));
        l.join("a", "  Bartholomew\n the  Great ", false).unwrap();
        assert_eq!(l.names(), ["Bartholomew"]);
        l.join("b", "Zoë 🎳", false).unwrap();
        assert_eq!(l.seats()[1].name, "Zoë 🎳");
    }

    #[test]
    fn the_first_to_join_hosts_and_passes_it_on_by_leaving() {
        let mut l = Lobby::default();
        l.join("a", "Ana", false).unwrap();
        l.join("b", "Ben", false).unwrap();
        assert!(l.hosts("a") && !l.hosts("b") && !l.hosts("nobody"));
        l.keep(|id| id != "a");
        assert!(l.hosts("b"));
    }
}
