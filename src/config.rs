//! Categories and matching rules, loaded from `data\config.json` (in the project folder).
//! On first run that file is created from `config.default.json` (baked into the exe).

use serde::Deserialize;
use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::util;

const DEFAULT: &str = include_str!("../config.default.json");

#[derive(Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub day_starts_at_hour: u32,
    /// Apps (exe names) or sites (domains) that are never tracked. Their past time is also
    /// hidden from all totals; the saved day files aren't changed, so removing an entry
    /// brings it back.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Optional "earn your fun" rule. Missing = off.
    #[serde(default)]
    pub limit: Option<Limit>,
    /// Chrome profiles' accounts, each with a colour. Sites tied to an account (see
    /// `SiteRule::account`) that land in Other get one row per account, with this colour as a
    /// small dot on the logo (e.g. YouTube in the work profile vs the main profile).
    #[serde(default)]
    pub accounts: Vec<Account>,
    pub categories: Vec<Category>,
    pub other: Category,
}

#[derive(Deserialize, Clone)]
pub struct Account {
    pub email: String,
    /// Just a label for you ("work", "fun"); the widget only uses the colour.
    #[serde(default)]
    #[allow(dead_code)]
    pub name: String,
    pub color: String,
}

/// "Entertainment may be at most `ratio` x today's Work." Over the limit, while you're actually
/// on Entertainment, a "Time's up" popup appears every `popup_every_secs`. Resets each day.
#[derive(Deserialize, Clone)]
pub struct Limit {
    /// Category that's limited, e.g. "Entertainment".
    pub category: String,
    /// Category whose time earns it, e.g. "Work".
    pub earned_by: String,
    /// 0.5 = 1 hour of Work earns 30 minutes of Entertainment.
    pub ratio: f64,
    #[serde(default = "default_popup_every")]
    pub popup_every_secs: u64,
}

fn default_popup_every() -> u64 {
    60
}

#[derive(Deserialize, Clone)]
pub struct Category {
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub icon: String,
    /// "more" (going up is good, like Work), "less" (like Entertainment), or "" (neutral).
    /// Only used to colour trend arrows green/red.
    #[serde(default)]
    pub goal: String,
    #[serde(default = "default_idle")]
    pub idle_secs: u64,
    #[serde(default)]
    pub count_while_video_plays: bool,
    #[serde(default)]
    pub apps: Vec<AppRule>,
    #[serde(default)]
    pub sites: Vec<SiteRule>,
}

#[derive(Deserialize, Clone)]
pub struct AppRule {
    pub name: String,
    pub exe: String,
    pub idle_secs: Option<u64>,
    pub count_while_video_plays: Option<bool>,
}

#[derive(Deserialize, Clone)]
pub struct SiteRule {
    pub name: String,
    pub domain: String,
    pub idle_secs: Option<u64>,
    pub count_while_video_plays: Option<bool>,
    /// Only counts in this category when opened in the Chrome profile signed in with this
    /// account (e.g. YouTube = Entertainment only in the "fun" profile). Elsewhere it's Other.
    #[serde(default)]
    pub account: Option<String>,
}

/// "site:youtube.com#me@gmail.com" -> ("site:youtube.com", Some("me@gmail.com")).
/// Only sites that have an `account` rule are saved with the account attached.
pub fn split_account(key: &str) -> (&str, Option<&str>) {
    match key.split_once('#') {
        Some((k, a)) => (k, Some(a)),
        None => (key, None),
    }
}

fn host_hit(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn default_idle() -> u64 {
    300
}

/// What the config says about one app or site.
pub struct Rule {
    /// Category index; `categories.len()` means "Other".
    pub cat: usize,
    /// Display name from the config, if the item is listed there.
    pub name: Option<String>,
    pub idle_secs: u64,
    /// Keep counting with no input while a video plays.
    pub video: bool,
    /// Set when this site went to Other because it was used in a different Chrome account
    /// than its rule's (e.g. YouTube in the work profile). The breakdown keeps one row per
    /// account and marks it with that account's colour.
    pub account: Option<String>,
}

/// "/console/u/1" is inside rule path "/console"; "/consoles" is not. Empty rule path = whole site.
fn path_matches(path: &str, rule_path: &str) -> bool {
    rule_path.is_empty() || path == rule_path || path.starts_with(&format!("{rule_path}/"))
}

pub fn path() -> PathBuf {
    util::app_dir().join("config.json")
}

pub fn modified() -> Option<SystemTime> {
    fs::metadata(path()).and_then(|m| m.modified()).ok()
}

impl Config {
    pub fn builtin() -> Config {
        serde_json::from_str(DEFAULT).expect("config.default.json is valid")
    }

    /// Read config.json (creating it on first run). Err holds a readable message.
    pub fn load() -> Result<Config, String> {
        let p = path();
        if !p.exists() {
            let _ = fs::write(&p, DEFAULT);
        }
        let text = fs::read_to_string(&p).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("config.json: {e}"))
    }

    /// Key to store time under for a web page: "site:host", or "site:host/path" when a
    /// config rule names a path (e.g. "play.google.com/console" vs the Play Store itself).
    /// If a rule for this site is tied to a Chrome account, the account is attached
    /// ("site:youtube.com#me@gmail.com"), so the time can be categorised by account.
    /// `account`: the Chrome profile's account; None = an old extension that doesn't send it.
    pub fn site_key(&self, url: &str, account: Option<&str>) -> Option<String> {
        let (host, path) = util::split_url(url)?;
        let mut best: Option<String> = None;
        let mut by_account = false;
        for s in self.categories.iter().flat_map(|c| &c.sites) {
            let Some((d, dp)) = util::split_url(&s.domain) else { continue };
            let hit = host_hit(&host, &d);
            by_account |= hit && s.account.is_some();
            if !dp.is_empty() && hit && path_matches(&path, &dp) && best.as_ref().map_or(true, |b| dp.len() > b.len()) {
                best = Some(dp);
            }
        }
        let key = format!("site:{host}{}", best.unwrap_or_default());
        Some(match account {
            Some(a) if by_account => format!("{key}#{}", a.trim().to_ascii_lowercase()),
            _ => key,
        })
    }

    /// Is this "app:x.exe" / "site:host[/path]" key on the ignore list?
    /// Can the fun limit stop this by pausing it? Only a website that counts while its video
    /// plays (YouTube). Games (sites that only count while you press keys, like diep.io) and
    /// desktop apps can't be paused, so the "Time's up" popup comes back much sooner for them.
    pub fn pausable(&self, key: &str) -> bool {
        key.starts_with("site:") && self.rule_for(key).video
    }

    pub fn is_ignored(&self, key: &str) -> bool {
        if self.ignore.is_empty() {
            return false;
        }
        if let Some(exe) = key.strip_prefix("app:") {
            return self.ignore.iter().any(|i| i.trim().eq_ignore_ascii_case(exe));
        }
        let Some(site) = split_account(key).0.strip_prefix("site:") else { return false };
        let host = site.split('/').next().unwrap_or(site);
        self.ignore.iter().filter_map(|i| util::host_of(i)).any(|d| host == d || host.ends_with(&format!(".{d}")))
    }

    /// The category insights are about: "Work" if it exists, else the first one.
    pub fn focus_cat(&self) -> usize {
        self.categories.iter().position(|c| c.name.eq_ignore_ascii_case("work")).unwrap_or(0)
    }

    /// Number of categories including "Other".
    pub fn n_cats(&self) -> usize {
        self.categories.len() + 1
    }

    pub fn cat(&self, i: usize) -> &Category {
        self.categories.get(i).unwrap_or(&self.other)
    }

    /// `key` is "app:code.exe" or "site:youtube.com".
    pub fn rule_for(&self, key: &str) -> Rule {
        if let Some(exe) = key.strip_prefix("app:") {
            for (i, c) in self.categories.iter().enumerate() {
                if let Some(a) = c.apps.iter().find(|a| a.exe.eq_ignore_ascii_case(exe)) {
                    return Rule {
                        cat: i,
                        name: Some(a.name.clone()),
                        idle_secs: a.idle_secs.unwrap_or(c.idle_secs),
                        video: a.count_while_video_plays.unwrap_or(c.count_while_video_plays),
                        account: None,
                    };
                }
            }
        } else if let Some(site) = split_account(key).0.strip_prefix("site:") {
            let account = split_account(key).1;
            // A site key is "host" or "host/path" (see `site_key`), maybe with "#account".
            let (host, path) = match site.find('/') {
                Some(i) => (&site[..i], &site[i..]),
                None => (site, ""),
            };
            // Most specific match wins, so "keep.google.com" beats "google.com".
            let mut best: Option<(usize, &SiteRule, usize)> = None;
            // A rule for another account: the time goes to Other, but keeps the nice name.
            let mut other_name = None;
            for (i, c) in self.categories.iter().enumerate() {
                for s in &c.sites {
                    let Some((d, dp)) = util::split_url(&s.domain) else { continue };
                    let hit = host_hit(host, &d) && path_matches(path, &dp);
                    if !hit {
                        continue;
                    }
                    // Time saved without an account (before this rule existed) still matches.
                    if let (Some(want), Some(got)) = (&s.account, account) {
                        if !want.trim().eq_ignore_ascii_case(got) {
                            other_name.get_or_insert_with(|| s.name.clone());
                            continue;
                        }
                    }
                    let score = d.len() + dp.len();
                    if best.map_or(true, |(_, _, len)| score > len) {
                        best = Some((i, s, score));
                    }
                }
            }
            if best.is_none() && other_name.is_some() {
                let account = account.filter(|a| !a.is_empty()).map(str::to_string);
                return Rule { name: other_name, account, ..self.other_rule() };
            }
            if let Some((i, s, _)) = best {
                let c = &self.categories[i];
                return Rule {
                    cat: i,
                    name: Some(s.name.clone()),
                    idle_secs: s.idle_secs.unwrap_or(c.idle_secs),
                    video: s.count_while_video_plays.unwrap_or(c.count_while_video_plays),
                    account: None,
                };
            }
        }
        self.other_rule()
    }

    fn other_rule(&self) -> Rule {
        Rule {
            cat: self.categories.len(),
            name: None,
            idle_secs: self.other.idle_secs,
            video: self.other.count_while_video_plays,
            account: None,
        }
    }

    /// Colour of a Chrome account's dot, from `accounts` (None = not listed).
    pub fn account_color(&self, email: &str) -> Option<&str> {
        self.accounts.iter().find(|a| a.email.trim().eq_ignore_ascii_case(email)).map(|a| a.color.as_str())
    }

    /// The limit from config.json, if it has one:
    /// (limited category, earning category, ratio, popup every N seconds).
    pub fn limit(&self) -> Option<(usize, usize, f64, u64)> {
        let l = self.limit.as_ref()?;
        let find = |name: &str| self.categories.iter().position(|c| c.name.trim().eq_ignore_ascii_case(name.trim()));
        Some((find(&l.category)?, find(&l.earned_by)?, l.ratio, l.popup_every_secs)).filter(|l| l.2 > 0.0)
    }

    /// The limit to use when it's switched on from the menu but config.json has none:
    /// the "less is better" category (Entertainment) earns half of Work.
    pub fn default_limit(&self) -> Option<(usize, usize, f64, u64)> {
        let fun = self.categories.iter().position(|c| c.goal.trim().eq_ignore_ascii_case("less"))?;
        let work = self.focus_cat();
        (fun != work && work < self.categories.len()).then_some((fun, work, 0.5, default_popup_every()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_list() {
        let mut c = Config::builtin();
        c.ignore = vec!["SomeOverlay.exe".into(), "example.com".into()];
        assert!(c.is_ignored("app:someoverlay.exe"));
        assert!(c.is_ignored("site:example.com"));
        assert!(c.is_ignored("site:www2.example.com/path"));
        assert!(!c.is_ignored("app:code.exe"));
        assert!(!c.is_ignored("site:notexample.com"));
        assert!(c.is_ignored("site:example.com#me@x.com"));
    }

    #[test]
    fn account_rules() {
        let c: Config = serde_json::from_str(
            r##"{"categories":[
                {"name":"Work","color":"#000","sites":[{"name":"Claude","domain":"claude.ai"}]},
                {"name":"Fun","color":"#000","sites":[{"name":"YouTube","domain":"youtube.com","account":"Fun@x.com"}]}
               ],"other":{"name":"Other","color":"#000"}}"##,
        )
        .unwrap();
        // Keys: the account is attached only where a rule cares about it.
        assert_eq!(c.site_key("https://youtube.com/watch?v=1", Some("fun@x.com")).unwrap(), "site:youtube.com#fun@x.com");
        assert_eq!(c.site_key("https://m.youtube.com/", Some("Main@x.com")).unwrap(), "site:m.youtube.com#main@x.com");
        assert_eq!(c.site_key("https://youtube.com/", None).unwrap(), "site:youtube.com");
        assert_eq!(c.site_key("https://claude.ai/new", Some("fun@x.com")).unwrap(), "site:claude.ai");
        // Categories.
        assert_eq!(c.rule_for("site:youtube.com#fun@x.com").cat, 1);
        let other = c.rule_for("site:youtube.com#main@x.com");
        assert_eq!((other.cat, other.name.as_deref(), other.account.as_deref()), (2, Some("YouTube"), Some("main@x.com")));
        assert_eq!(c.rule_for("site:youtube.com#fun@x.com").account, None); // its own account: no dot
        let not_signed_in = c.rule_for("site:youtube.com#");
        assert_eq!((not_signed_in.cat, not_signed_in.account), (2, None));
        assert_eq!(c.rule_for("site:youtube.com").cat, 1); // old data, before accounts
        assert_eq!(c.rule_for("site:claude.ai").cat, 0);
    }

    #[test]
    fn games_and_apps_cant_be_paused() {
        let c: Config = serde_json::from_str(
            r##"{"categories":[
                {"name":"Fun","color":"#000","count_while_video_plays":true,
                 "apps":[{"name":"Some game","exe":"Game.exe"}],
                 "sites":[{"name":"YouTube","domain":"youtube.com","account":"fun@x.com"},
                          {"name":"diep.io","domain":"diep.io","idle_secs":60,"count_while_video_plays":false}]}
               ],"other":{"name":"Other","color":"#000"}}"##,
        )
        .unwrap();
        assert!(c.pausable("site:youtube.com#fun@x.com")); // video: pause it, popup every 60s
        assert!(!c.pausable("site:diep.io")); // browser game: popup returns fast
        assert!(!c.pausable("app:game.exe")); // desktop app/game: popup returns fast
    }
}
