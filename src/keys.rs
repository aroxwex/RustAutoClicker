pub const MAX_COMBO: usize = 3;

pub fn normalize(vk: u32) -> u32 {
    match vk {
        0xA0 | 0xA1 => 0x10,
        0xA2 | 0xA3 => 0x11,
        0xA4 | 0xA5 => 0x12,
        v => v,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub swallow: bool,
    pub live: Option<Vec<u32>>,
    pub done: Option<Vec<u32>>,
}

#[derive(Default)]
pub struct Capture {
    held: Vec<u32>,
    peak: Vec<u32>,
    swallowed: Vec<u32>,
}

impl Capture {
    pub fn reset(&mut self) {
        self.held.clear();
        self.peak.clear();
        self.swallowed.clear();
    }

    pub fn event(&mut self, vk: u32, down: bool) -> Outcome {
        if down {
            if !self.held.contains(&vk) && self.held.len() < MAX_COMBO {
                self.held.push(vk);
            }
            if self.held.len() > self.peak.len() {
                self.peak = self.held.clone();
            }
            if !self.swallowed.contains(&vk) {
                self.swallowed.push(vk);
            }
            return Outcome {
                swallow: true,
                live: Some(self.held.clone()),
                done: None,
            };
        }

        let was_swallowed = self.swallowed.contains(&vk);
        self.swallowed.retain(|&k| k != vk);
        if !self.held.contains(&vk) {
            return Outcome {
                swallow: was_swallowed,
                live: None,
                done: None,
            };
        }
        self.held.retain(|&k| k != vk);
        let peak = std::mem::take(&mut self.peak);
        let done = if peak.is_empty() {
            None
        } else {
            self.held.clear();
            Some(peak)
        };
        Outcome {
            swallow: true,
            live: Some(self.held.clone()),
            done,
        }
    }

    pub fn release_pending(&mut self, vk: u32) -> bool {
        let had = self.swallowed.contains(&vk);
        self.swallowed.retain(|&k| k != vk);
        had
    }
}

pub fn combo_active(
    combo: &[u32],
    vk: u32,
    down: bool,
    is_down: impl Fn(u32) -> bool,
) -> Option<bool> {
    if combo.is_empty() || !combo.contains(&vk) {
        return None;
    }
    Some(
        combo
            .iter()
            .all(|&k| if k == vk { down } else { is_down(k) }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(c: &mut Capture, keys: &[u32]) {
        for &k in keys {
            assert!(c.event(k, true).swallow);
        }
    }

    #[test]
    fn single_key_is_assigned_on_release() {
        let mut c = Capture::default();
        press(&mut c, &[0x58]);
        let o = c.event(0x58, false);
        assert_eq!(o.done, Some(vec![0x58]));
        assert!(o.swallow);
    }

    #[test]
    fn combination_of_three_keys() {
        let mut c = Capture::default();
        press(&mut c, &[0x11, 0x10, 0x75]);
        assert!(c.event(0x75, false).done.is_some());
    }

    #[test]
    fn combination_is_reported_as_pressed_order() {
        let mut c = Capture::default();
        press(&mut c, &[0x5B, 0x10]);
        let o = c.event(0x10, false);
        assert_eq!(o.done, Some(vec![0x5B, 0x10]));
    }

    #[test]
    fn fourth_key_is_ignored_but_swallowed() {
        let mut c = Capture::default();
        press(&mut c, &[0x11, 0x10, 0x12, 0x41]);
        let o = c.event(0x41, false);
        assert!(o.swallow);
        assert_eq!(o.done, None);
        let o = c.event(0x12, false);
        assert_eq!(o.done, Some(vec![0x11, 0x10, 0x12]));
    }

    #[test]
    fn peak_combination_wins_over_release_order() {
        let mut c = Capture::default();
        press(&mut c, &[0x11, 0x41]);
        assert_eq!(c.event(0x11, false).done, Some(vec![0x11, 0x41]));
        assert_eq!(c.event(0x41, false).done, None);
    }

    #[test]
    fn key_held_before_the_dialog_is_ignored() {
        let mut c = Capture::default();
        let o = c.event(0x10, false);
        assert!(!o.swallow);
        assert_eq!(o.done, None);
        press(&mut c, &[0x58]);
        assert_eq!(c.event(0x58, false).done, Some(vec![0x58]));
    }

    #[test]
    fn key_repeat_does_not_duplicate() {
        let mut c = Capture::default();
        press(&mut c, &[0x58, 0x58, 0x58]);
        assert_eq!(c.event(0x58, false).done, Some(vec![0x58]));
    }

    #[test]
    fn remaining_releases_are_still_swallowed_after_commit() {
        let mut c = Capture::default();
        press(&mut c, &[0x11, 0x41]);
        assert!(c.event(0x11, false).done.is_some());
        assert!(c.release_pending(0x41));
        assert!(!c.release_pending(0x41));
    }

    #[test]
    fn reset_clears_everything() {
        let mut c = Capture::default();
        press(&mut c, &[0x41]);
        c.reset();
        assert_eq!(c.event(0x41, false).done, None);
    }

    #[test]
    fn mouse_buttons_work_like_keys() {
        let mut c = Capture::default();
        press(&mut c, &[0x04]);
        assert_eq!(c.event(0x04, false).done, Some(vec![0x04]));
    }

    #[test]
    fn activation_requires_every_key() {
        let down = |k: u32| k == 0x11;
        assert_eq!(combo_active(&[0x11, 0x75], 0x75, true, down), Some(true));
        assert_eq!(
            combo_active(&[0x11, 0x75], 0x75, true, |_| false),
            Some(false)
        );
        assert_eq!(combo_active(&[0x11, 0x75], 0x75, false, down), Some(false));
        assert_eq!(combo_active(&[0x11, 0x75], 0x41, true, down), None);
        assert_eq!(combo_active(&[], 0x41, true, down), None);
    }

    #[test]
    fn single_key_activation() {
        assert_eq!(combo_active(&[0x58], 0x58, true, |_| false), Some(true));
        assert_eq!(combo_active(&[0x58], 0x58, false, |_| false), Some(false));
    }

    #[test]
    fn modifiers_are_normalized() {
        assert_eq!(normalize(0xA0), 0x10);
        assert_eq!(normalize(0xA3), 0x11);
        assert_eq!(normalize(0xA5), 0x12);
        assert_eq!(normalize(0x75), 0x75);
    }
}
