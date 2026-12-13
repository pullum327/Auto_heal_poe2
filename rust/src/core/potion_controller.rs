//! 補瓶觸發邏輯：門檻、獨立冷卻與 0% 死亡/黑畫面保護。

use std::time::Instant;

pub struct PotionController {
    pub threshold: f64,
    pub cooldown_secs: f64,
    last_fire_secs: Option<f64>,
    epoch: Instant,
}

impl PotionController {
    pub fn new(threshold: f64, cooldown_secs: f64) -> Self {
        Self {
            threshold,
            cooldown_secs,
            last_fire_secs: None,
            epoch: Instant::now(),
        }
    }

    pub fn update_settings(&mut self, threshold: f64, cooldown_secs: f64) {
        self.threshold = threshold;
        self.cooldown_secs = cooldown_secs;
    }

    pub fn should_fire(&mut self, fill_percent: f64) -> bool {
        let now = self.epoch.elapsed().as_secs_f64();
        self.should_fire_at(fill_percent, now)
    }

    pub fn should_fire_at(&mut self, fill_percent: f64, now_secs: f64) -> bool {
        if fill_percent <= 0.0 || fill_percent >= self.threshold {
            return false;
        }
        if let Some(last) = self.last_fire_secs {
            if (now_secs - last) < self.cooldown_secs {
                return false;
            }
        }
        self.last_fire_secs = Some(now_secs);
        true
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.last_fire_secs = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_fire_above_or_at_zero() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        assert!(!ctrl.should_fire_at(50.0, 10.0));
        assert!(!ctrl.should_fire_at(45.0, 10.0));
        assert!(!ctrl.should_fire_at(0.0, 10.0));
    }

    #[test]
    fn test_cooldown_blocks_repeat_until_elapsed() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        assert!(ctrl.should_fire_at(30.0, 100.0));
        assert!(!ctrl.should_fire_at(30.0, 100.2));
        assert!(ctrl.should_fire_at(30.0, 100.55));
    }
}
