//! How the interface looks.

/// Look of the floating button and of every window of OKey. It only changes how things are
/// drawn: where they are and what they do stays the same (BR-ui-style-*).
///
/// AI-DLC: unit=desktop-shell story=US-desktop-shell-ui-style
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UiStyle {
    /// The look OKey always had. Nobody gets another one without choosing it.
    #[default]
    Standard,
    /// Drawn with a pencil on light brown paper.
    Pencil,
}

impl UiStyle {
    /// Every style, in the order shown in the settings window.
    pub const ALL: [Self; 2] = [Self::Standard, Self::Pencil];

    /// The style one click further; after the last one comes the first (BR-ui-style-one-click).
    pub fn next(self) -> Self {
        match self {
            Self::Standard => Self::Pencil,
            Self::Pencil => Self::Standard,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicking_on_visits_every_style_and_comes_back() {
        let mut style = UiStyle::default();
        for expected in UiStyle::ALL {
            assert_eq!(style, expected);
            style = style.next();
        }
        assert_eq!(style, UiStyle::default());
    }
}
