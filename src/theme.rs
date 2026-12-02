//! Color themes from the right-click menu (Theme ▸ Blue, Purple…).
//!
//! A theme is one color in four shades, so the whole widget feels like one family while the
//! categories still look different: the 1st category gets the vivid shade, the 2nd the light
//! one, any further ones the deep one, and "Other" the muted, greyish one.
//! "Original" (no theme) keeps the colors written in config.json.
//! Themes only change colors at draw time; config.json and your history are never touched.
//! Green and red are left out on purpose: they mean good/bad in the ▲/▼ arrows.

use crate::config::Config;

/// (name, [vivid, light, deep, muted]). Every shade keeps the white icons readable.
pub const THEMES: &[(&str, [&str; 4])] = &[
    ("Blue", ["#2563EB", "#60A5FA", "#1E40AF", "#475A7A"]),
    ("Sky", ["#0284C7", "#3AACE6", "#075985", "#4A6478"]),
    ("Indigo", ["#4F46E5", "#818CF8", "#3730A3", "#51567A"]),
    ("Purple", ["#7C3AED", "#A78BFA", "#5B21B6", "#6B5F8A"]),
    ("Pink", ["#DB2777", "#F472B6", "#9D174D", "#7A5068"]),
    ("Orange", ["#EA580C", "#F48A3C", "#9A3412", "#7A6555"]),
    ("Teal", ["#0D9488", "#20B2A2", "#115E59", "#4F6E6B"]),
];

/// Recolor the categories with the named theme. An unknown name (or None) changes nothing,
/// which is the "Original" look from config.json.
pub fn apply(config: &mut Config, theme: Option<&str>) {
    let Some((_, [vivid, light, deep, muted])) = theme.and_then(|t| THEMES.iter().find(|(n, _)| *n == t)) else {
        return;
    };
    for (i, c) in config.categories.iter_mut().enumerate() {
        c.color = match i {
            0 => vivid,
            1 => light,
            _ => deep,
        }
        .to_string();
    }
    config.other.color = muted.to_string();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_recolors_and_original_keeps_config() {
        let mut c = Config::builtin();
        let before: Vec<String> = c.categories.iter().map(|c| c.color.clone()).collect();
        apply(&mut c, None);
        apply(&mut c, Some("No such theme"));
        assert_eq!(before, c.categories.iter().map(|c| c.color.clone()).collect::<Vec<_>>());

        apply(&mut c, Some("Blue"));
        assert_eq!(c.categories[0].color, "#2563EB");
        assert_eq!(c.other.color, "#475A7A");
    }
}
