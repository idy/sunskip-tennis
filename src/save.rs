//! Career save format: preserves 100% compatibility with v1.1 `career.v1` / `sunskip.v1`
//! while persisting v2.0 unlocks, star ranks, minigame records, top km/h speed, and preferences.

use crate::roster::default_unlocked_mask;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    // v1 legacy fields (still encoded verbatim into career.v1 / sunskip.v1!)
    pub best: u32,
    pub crowns: u32,
    pub quiet: bool,
    pub mute: bool,
    pub calm: bool,
    pub cn: bool,
    // v2 extended career fields (stored in career.v2 / sunskip.v2)
    pub unlocked_chars: u8, // bitmask for 8 characters (bits 0..3 always unlocked)
    pub star_chars: u8,     // bitmask of characters with ★ Star Rank
    pub cups_won: u8,       // bitmask of 4 cups completed (Coral/Sunset/Emerald/Starlight)
    pub top_kmh: u16,       // fastest serve/smash recorded
    pub total_aces: u32,    // lifetime aces
    pub total_counters: u32, // lifetime counter shots / flash blocks
    pub mini_best: [u32; 4], // best score for Ring/Target/Endless/Boss
    pub drills_done: u8,    // bitmask of 5 academy drills completed
    pub simple_controls: bool, // optional v1-style simplified A/B/X controls
    pub voices_off: bool,   // mute umpire & character voices separately if desired
    pub nickname: String,   // LAN display name (up to 12 ASCII/UTF-8 bytes)
    pub recent_host: String, // last manually entered LAN host IP:port
}

impl Default for Record {
    fn default() -> Self {
        Self {
            best: 0,
            crowns: 0,
            quiet: false,
            mute: false,
            calm: false,
            cn: false,
            unlocked_chars: default_unlocked_mask(),
            star_chars: 0,
            cups_won: 0,
            top_kmh: 0,
            total_aces: 0,
            total_counters: 0,
            mini_best: [0; 4],
            drills_done: 0,
            simple_controls: false,
            voices_off: false,
            nickname: "PLAYER".into(),
            recent_host: String::new(),
        }
    }
}

impl Record {
    pub fn decode_v1(raw: Option<u32>, cn: bool) -> Self {
        let Some(value) = raw else {
            return Self {
                cn,
                ..Self::default()
            };
        };
        Self {
            best: value & 4095,
            crowns: (value >> 12) & 4095,
            quiet: value & (1 << 24) != 0,
            mute: value & (1 << 25) != 0,
            calm: value & (1 << 26) != 0,
            cn: value & (1 << 27) != 0,
            ..Self::default()
        }
    }

    pub fn encode_v1(&self) -> u32 {
        self.best.min(4095)
            | (self.crowns.min(4095) << 12)
            | ((self.quiet as u32) << 24)
            | ((self.mute as u32) << 25)
            | ((self.calm as u32) << 26)
            | ((self.cn as u32) << 27)
    }

    pub fn encode_v2(&self) -> String {
        let nick = self.nickname.replace(['|', '\n', '\r'], "");
        let host = self.recent_host.replace(['|', '\n', '\r'], "");
        format!(
            "v2|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.unlocked_chars | default_unlocked_mask(),
            self.star_chars,
            self.cups_won,
            self.top_kmh,
            self.total_aces,
            self.total_counters,
            self.mini_best[0],
            self.mini_best[1],
            self.mini_best[2],
            self.mini_best[3],
            self.drills_done,
            self.simple_controls as u8,
            self.voices_off as u8,
            nick,
            host
        )
    }

    pub fn apply_v2(&mut self, raw: &str) {
        let parts: Vec<&str> = raw.trim().split('|').collect();
        if parts.first() != Some(&"v2") || parts.len() < 15 {
            return;
        }
        if let Ok(v) = parts[1].parse::<u8>() {
            self.unlocked_chars = v | default_unlocked_mask();
        }
        if let Ok(v) = parts[2].parse::<u8>() {
            self.star_chars = v;
        }
        if let Ok(v) = parts[3].parse::<u8>() {
            self.cups_won = v;
        }
        if let Ok(v) = parts[4].parse::<u16>() {
            self.top_kmh = v;
        }
        if let Ok(v) = parts[5].parse::<u32>() {
            self.total_aces = v;
        }
        if let Ok(v) = parts[6].parse::<u32>() {
            self.total_counters = v;
        }
        for i in 0..4 {
            if let Ok(v) = parts[7 + i].parse::<u32>() {
                self.mini_best[i] = v;
            }
        }
        if let Ok(v) = parts[11].parse::<u8>() {
            self.drills_done = v;
        }
        self.simple_controls = parts[12] == "1";
        self.voices_off = parts[13] == "1";
        if !parts[14].is_empty() {
            self.nickname = parts[14].chars().take(12).collect();
        }
        if parts.len() > 15 {
            self.recent_host = parts[15].chars().take(32).collect();
        }
    }

    pub fn unlock_cup_reward(&mut self, cup_index: usize, hero: usize) {
        if cup_index < 4 {
            self.cups_won |= 1u8 << cup_index;
            // Cup 0 unlocks Arashi (4), Cup 1 -> Gan (5), Cup 2 -> Shio (6), Cup 3 -> Sol (7)
            self.unlocked_chars |= 1u8 << (4 + cup_index);
        }
        if hero < 8 {
            self.star_chars |= 1u8 << hero;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_and_v2_roundtrip_preserve_backward_compat() {
        let mut r = Record::decode_v1(None, true);
        r.best = 42;
        r.crowns = 3;
        r.unlock_cup_reward(0, 0);
        r.top_kmh = 212;
        r.mini_best = [1500, 2400, 38, 3200];
        r.simple_controls = true;
        r.nickname = "RIN_PRO".into();
        r.recent_host = "10.199.1.4:41278".into();

        let mut restored = Record::decode_v1(Some(r.encode_v1()), false);
        restored.apply_v2(&r.encode_v2());
        assert_eq!(restored, r);
    }
}
