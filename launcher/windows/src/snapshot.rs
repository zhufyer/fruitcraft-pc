//! The profile's in-game account as the game itself last saw it:
//! `profile-snapshot.json` in the profile's save folder, written by the
//! bootstrap (`game/data/main.lua`) from the game's own parsed player after
//! every `player/load` answer and on scene changes. Read-only here.
use crate::json::{self, Value};
use std::path::Path;

pub const FILE: &str = "profile-snapshot.json";

/// One card kind or hero the profile owns.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub base_id: i64,
    pub name: Option<String>,
    /// Icon path relative to the game's data folder (a PNG of the game).
    pub icon: Option<String>,
    pub count: i64,
    pub power: Option<i64>,
    pub rarity: Option<i64>,
    pub active: bool,
    pub items: Option<i64>,
    /// Buildings: level / max level; "gold" | "bank" | "mainhall" | ... key;
    /// a tribe building.
    pub level: Option<i64>,
    pub max_level: Option<i64>,
    pub key: Option<String>,
    pub tribe: bool,
    /// Achievements: not unlocked yet.
    pub locked: bool,
    pub description: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub synced_at: Option<i64>,
    pub synced_text: Option<String>,
    pub name: Option<String>,
    pub name_temporary: bool,
    pub level: Option<i64>,
    pub xp: Option<i64>,
    pub gold: Option<i64>,
    pub nectar: Option<i64>,
    pub rank: Option<i64>,
    pub tribe: Option<String>,
    pub restore_key: Option<String>,
    pub achievements_unlocked: i64,
    pub achievements_total: i64,
    pub cards_total: i64,
    pub cards: Vec<Item>,
    pub heroes: Vec<Item>,
    /// The player's and the tribe's buildings.
    pub buildings: Vec<Item>,
    /// Every achievement of the game, `locked` = not unlocked yet.
    pub achievement_list: Vec<Item>,
    pub power: Option<i64>,
    pub league_rank: Option<i64>,
    pub league_id: Option<i64>,
    pub won: Option<i64>,
    pub lost: Option<i64>,
    pub tribe_rank: Option<i64>,
    /// The avatar the player picked in the game (`player/load` `avatar_id`,
    /// `mainPlayer.avatar` = `Data.Avatars.getAvatarByID(avatar_id)`).
    pub avatar_id: Option<i64>,
    /// Its picture, relative to the game's data folder
    /// (`Assets-SD/Avatars/Avatar<id>.png`, the game's own asset).
    pub avatar_image: Option<String>,
}

impl Snapshot {
    /// The player's name when the game has a real one (not the temporary
    /// "name not set" of a fresh account before the tutorial ends).
    pub fn player_name(&self) -> Option<&str> {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty() && !self.name_temporary && *n != "name not set")
    }

    /// The game's temporary name of a fresh account ("NEWBIE-..."), if any.
    pub fn temporary_name(&self) -> Option<&str> {
        self.name
            .as_deref()
            .map(str::trim)
            .filter(|n| !n.is_empty() && self.name_temporary && *n != "name not set")
    }

    /// Unlocked achievements as 0..=1000.
    pub fn achievement_permille(&self) -> i32 {
        if self.achievements_total <= 0 {
            return 0;
        }
        ((self.achievements_unlocked.clamp(0, self.achievements_total) * 1000)
            / self.achievements_total) as i32
    }
}

fn icon_path(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .str()
        .map(normalize_asset)
        .filter(|s| safe_relative(s))
}

fn building(v: &Value) -> Option<Item> {
    let key = v.get("key").text()?;
    Some(Item {
        base_id: 0,
        name: v.get("name").text(),
        icon: icon_path(v, "image"),
        count: 1,
        level: v.get("level").int(),
        max_level: v.get("max_level").int(),
        tribe: v.get("owner").str() == Some("tribe"),
        items: v.get("cards").int(),
        key: Some(key),
        ..Item::default()
    })
}

fn achievement(v: &Value) -> Option<Item> {
    Some(Item {
        base_id: v.get("id").int()?,
        name: v.get("name").text(),
        icon: icon_path(v, "image"),
        count: 1,
        locked: !v.get("unlocked").bool().unwrap_or(false),
        description: v.get("description").text(),
        ..Item::default()
    })
}

fn item(v: &Value) -> Option<Item> {
    Some(Item {
        base_id: v.get("base_id").int()?,
        name: v.get("name").text(),
        icon: v
            .get("icon")
            .str()
            .filter(|s| safe_relative(s))
            .map(String::from),
        count: v.get("count").int().unwrap_or(1).max(1),
        power: v.get("power").int(),
        rarity: v.get("rarity").int(),
        active: v.get("active").bool().unwrap_or(false),
        items: v.get("items").int(),
        ..Item::default()
    })
}

/// The game's own avatar picture for an avatar id, as the game builds it
/// (`Constants.Path_Assets .. "Avatars/Avatar" .. id .. ".png"`; id 0 = 1).
pub fn avatar_asset(id: i64) -> Option<String> {
    let id = if id == 0 { 1 } else { id };
    (1..=100_000)
        .contains(&id)
        .then(|| format!("Assets-SD/Avatars/Avatar{id}.png"))
}

/// The game builds "Assets/..." paths for HD art; this package ships the
/// "Assets-SD" set.
fn normalize_asset(p: &str) -> String {
    match p.strip_prefix("Assets/") {
        Some(rest) => format!("Assets-SD/{rest}"),
        None => p.to_string(),
    }
}

/// Icon paths must stay inside the data folder.
fn safe_relative(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with(['/', '\\'])
        && !p.contains(':')
        && !p.split(['/', '\\']).any(|part| part == "..")
}

pub fn parse(text: &str) -> Result<Snapshot, String> {
    let v = json::parse(text)?;
    let p = v.get("player");
    let av = v.get("avatar");
    let avatar_id = av.get("id").int().or_else(|| p.get("avatar_id").int());
    let avatar_image = av
        .get("image")
        .str()
        .map(normalize_asset)
        .filter(|s| safe_relative(s) && s.to_ascii_lowercase().ends_with(".png"))
        .or_else(|| avatar_id.and_then(avatar_asset));
    Ok(Snapshot {
        avatar_id,
        avatar_image,
        synced_at: v.get("synced_at").int(),
        synced_text: v.get("synced_at_text").text(),
        name: p.get("name").text(),
        name_temporary: p.get("name_is_temporary").bool().unwrap_or(false),
        level: p.get("level").int(),
        xp: p.get("xp").int(),
        gold: p.get("gold").int(),
        nectar: p.get("nectar").int(),
        rank: p.get("rank").int(),
        tribe: p.get("tribe").text(),
        restore_key: v.get("restore_key").text(),
        achievements_unlocked: v.get("achievements").get("unlocked").int().unwrap_or(0),
        achievements_total: v.get("achievements").get("total").int().unwrap_or(0),
        cards_total: v.get("cards_total").int().unwrap_or(0),
        cards: v.get("cards").arr().iter().filter_map(item).collect(),
        heroes: v.get("heroes").arr().iter().filter_map(item).collect(),
        buildings: v
            .get("buildings")
            .arr()
            .iter()
            .filter_map(building)
            .collect(),
        achievement_list: v
            .get("achievement_list")
            .arr()
            .iter()
            .filter_map(achievement)
            .collect(),
        power: p.get("power").int(),
        league_rank: p.get("league_rank").int(),
        league_id: p.get("league_id").int(),
        won: p.get("won_battles").int(),
        lost: p.get("lost_battles").int(),
        tribe_rank: p.get("tribe_rank").int(),
    })
}

/// Reads the snapshot of a save folder; None when the game never wrote one.
pub fn read(folder: &Path) -> Option<Snapshot> {
    let text = std::fs::read_to_string(folder.join(FILE)).ok()?;
    match parse(&text) {
        Ok(s) => Some(s),
        Err(e) => {
            crate::logf!("{}: {e}", folder.join(FILE).display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"format":1,"synced_at":1766500000,"synced_at_text":"2026-12-23 19:13:20",
      "player":{"name":"علی","level":7,"xp":120,"gold":50,"nectar":3,"tribe":"Fruity","name_is_temporary":false},
      "restore_key":"RK-1","achievements":{"unlocked":2,"total":4},"cards_total":3,
      "cards":[{"base_id":100,"name":"بادام ۱","icon":"Assets-SD/Cards/fruits/Almond.png","count":2,"power":30,"rarity":1}],
      "heroes":[{"base_id":700,"name":"هوشیدر","icon":"../../evil.png","power":950,"items":2,"active":true}]}"#;

    #[test]
    fn reads_the_bootstrap_format() {
        let s = parse(SAMPLE).unwrap();
        assert_eq!(s.player_name(), Some("علی"));
        assert_eq!(s.level, Some(7));
        assert_eq!(s.restore_key.as_deref(), Some("RK-1"));
        assert_eq!(s.achievement_permille(), 500);
        assert_eq!(s.cards.len(), 1);
        assert_eq!(s.cards[0].count, 2);
        assert_eq!(
            s.cards[0].icon.as_deref(),
            Some("Assets-SD/Cards/fruits/Almond.png")
        );
        assert_eq!(
            s.heroes[0].icon, None,
            "paths leaving the data folder are dropped"
        );
        assert!(s.heroes[0].active);
        assert_eq!(s.avatar_id, None);
        assert_eq!(s.avatar_image, None);
    }

    #[test]
    fn avatar_from_the_game() {
        let s = parse(
            r#"{"player":{"avatar_id":7},"avatar":{"id":7,"image":"Assets/Avatars/Avatar7.png"}}"#,
        )
        .unwrap();
        assert_eq!(s.avatar_id, Some(7));
        assert_eq!(
            s.avatar_image.as_deref(),
            Some("Assets-SD/Avatars/Avatar7.png")
        );
        // only the id (older bootstrap / no image): the game's own path rule
        let s = parse(r#"{"player":{"avatar_id":0}}"#).unwrap();
        assert_eq!(
            s.avatar_image.as_deref(),
            Some("Assets-SD/Avatars/Avatar1.png")
        );
        let s = parse(r#"{"avatar":{"id":3,"image":"../../x.png"}}"#).unwrap();
        assert_eq!(
            s.avatar_image.as_deref(),
            Some("Assets-SD/Avatars/Avatar3.png")
        );
        assert_eq!(avatar_asset(-4), None);
    }

    #[test]
    fn buildings_achievements_resources() {
        let s = parse(
            r#"{"player":{"power":420,"won_battles":3,"lost_battles":1,"league_id":2},
              "buildings":[{"key":"gold","owner":"player","level":3,"max_level":10,"cards":1,"image":"Assets-SD/Buildings/FC-mine.png"},
                           {"key":"mainhall","owner":"tribe","level":2,"image":"../x.png"},{"level":1}],
              "achievement_list":[{"id":1,"name":"سرباز","image":"Assets-SD/Achievements/Battle Achievement 1.png","unlocked":true},
                                  {"id":2,"name":"B","unlocked":false},{"name":"no id"}]}"#,
        )
        .unwrap();
        assert_eq!(s.buildings.len(), 2, "a building without a key is dropped");
        assert_eq!(s.buildings[0].level, Some(3));
        assert_eq!(s.buildings[0].items, Some(1));
        assert!(!s.buildings[0].tribe && s.buildings[1].tribe);
        assert_eq!(s.buildings[1].icon, None);
        assert_eq!(s.achievement_list.len(), 2);
        assert!(!s.achievement_list[0].locked && s.achievement_list[1].locked);
        assert_eq!(
            (s.power, s.won, s.lost, s.league_id),
            (Some(420), Some(3), Some(1), Some(2))
        );
    }

    #[test]
    fn temporary_names_and_empty_files() {
        let s = parse(r#"{"player":{"name":"name not set"}}"#).unwrap();
        assert_eq!(s.player_name(), None);
        assert_eq!(s.achievement_permille(), 0);
        let s = parse(r#"{"player":{"name":"x","name_is_temporary":true}}"#).unwrap();
        assert_eq!(s.player_name(), None);
        assert!(parse("{").is_err());
    }
}
