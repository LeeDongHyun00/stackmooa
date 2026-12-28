//! Which size the small window has. No window in here: what happened goes in, the size comes out.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// The ring alone
    Point,
    /// The ring and the sentence
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Happened {
    PointedAt,
    LeftAlone,
    WindowOpened,
    /// Something new needs somebody.
    NeedsSomebody,
    /// Nothing does any more.
    IsOver,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sizes {
    is_pointed_at: bool,
    /// Nobody has looked at it yet. After that the ring alone goes on saying it.
    has_news: bool,
}

impl Sizes {
    #[must_use]
    pub fn after(self, happened: Happened) -> Self {
        match happened {
            Happened::PointedAt => Self { is_pointed_at: true, ..self },
            Happened::LeftAlone if self.is_pointed_at => Self::default(),
            // It was never pointed at, so nobody has read it.
            Happened::LeftAlone => self,
            // The mouse may still lie on it. It has to come again.
            Happened::WindowOpened => Self::default(),
            Happened::NeedsSomebody => Self { has_news: true, ..self },
            Happened::IsOver => Self { has_news: false, ..self },
        }
    }

    /// Something was told, and nobody has read it yet.
    pub fn has_news(self) -> bool {
        self.has_news
    }

    pub fn size(self) -> Size {
        if self.is_pointed_at || self.has_news { Size::Line } else { Size::Point }
    }
}

#[cfg(test)]
mod tests {
    use super::Happened::{IsOver, LeftAlone, NeedsSomebody, PointedAt, WindowOpened};
    use super::{Happened, Size, Sizes};

    fn after(happened: &[Happened]) -> Size {
        happened.iter().fold(Sizes::default(), |sizes, one| sizes.after(*one)).size()
    }

    #[test]
    fn pointing_at_it_opens_the_line_and_leaving_closes_it() {
        assert_eq!(after(&[]), Size::Point);
        assert_eq!(after(&[PointedAt]), Size::Line);
        assert_eq!(after(&[PointedAt, PointedAt, LeftAlone]), Size::Point);
        assert_eq!(after(&[PointedAt, WindowOpened]), Size::Point, "even with the mouse on it");
        assert_eq!(after(&[PointedAt, WindowOpened, LeftAlone, PointedAt]), Size::Line);
    }

    #[test]
    fn what_needs_somebody_opens_the_line_until_somebody_has_looked() {
        assert_eq!(after(&[NeedsSomebody]), Size::Line);
        assert_eq!(after(&[NeedsSomebody, LeftAlone]), Size::Line, "nobody was there");
        assert_eq!(after(&[NeedsSomebody, PointedAt, LeftAlone]), Size::Point);
        assert_eq!(after(&[NeedsSomebody, WindowOpened]), Size::Point);
        assert_eq!(after(&[NeedsSomebody, IsOver]), Size::Point);
        assert_eq!(after(&[NeedsSomebody, PointedAt, IsOver]), Size::Line, "somebody is reading");
    }
}
