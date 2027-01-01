//! 補瓶觸發邏輯：門檻、獨立冷卻與「0% 先試喝驗證、未回升才鎖定死亡/空瓶」保護。

use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq)]
enum ZeroState {
    /// 正常狀態：偵測到 0% 時允許先試喝一次，避免誤判 0% 或魔力歸零時停止喝水。
    Normal,
    /// 已於 0% 觸發試喝，正在等待觀察血/魔是否回升。
    Probing { fired_at: f64 },
    /// 試喝後超過確認視窗仍維持 0%（確認死亡或藥水空瓶），暫停觸發直到數值回升 > 0%。
    ConfirmedEmpty,
}

pub struct PotionController {
    pub threshold: f64,
    pub cooldown_secs: f64,
    last_fire_secs: Option<f64>,
    zero_state: ZeroState,
    epoch: Instant,
}

impl PotionController {
    /// 0% 試喝後最少等待多久仍無回升才確認死亡／空瓶（避免低冷卻設定下因延遲誤鎖）。
    pub const MIN_ZERO_CONFIRM_SECS: f64 = 0.6;

    pub fn new(threshold: f64, cooldown_secs: f64) -> Self {
        Self {
            threshold,
            cooldown_secs,
            last_fire_secs: None,
            zero_state: ZeroState::Normal,
            epoch: Instant::now(),
        }
    }

    pub fn update_settings(&mut self, threshold: f64, cooldown_secs: f64) {
        self.threshold = threshold;
        self.cooldown_secs = cooldown_secs;
    }

    /// 觀察目前讀值：只要血/魔大於 0%，立即解除 0% 試喝或死亡鎖定狀態。
    pub fn observe_fill(&mut self, fill_percent: f64) {
        if fill_percent.is_finite() && fill_percent > 0.0 {
            self.zero_state = ZeroState::Normal;
        }
    }

    /// 切換區域、載入中或離開遊戲視窗時重置 0% 鎖定狀態，避免舊地圖狀態殘留。
    pub fn reset_zero_lock(&mut self) {
        self.zero_state = ZeroState::Normal;
    }

    /// 是否已因「0% 試喝後無回升」進入死亡／空瓶鎖定狀態。
    #[allow(dead_code)]
    pub fn is_zero_locked(&self) -> bool {
        matches!(self.zero_state, ZeroState::ConfirmedEmpty)
    }

    pub fn should_fire(&mut self, fill_percent: f64) -> bool {
        let now = self.epoch.elapsed().as_secs_f64();
        self.should_fire_at(fill_percent, now)
    }

    pub fn should_fire_at(&mut self, fill_percent: f64, now_secs: f64) -> bool {
        if !fill_percent.is_finite() {
            return false;
        }

        if fill_percent > 0.0 {
            self.zero_state = ZeroState::Normal;
            if fill_percent >= self.threshold {
                return false;
            }
            if let Some(last) = self.last_fire_secs {
                if (now_secs - last) < self.cooldown_secs {
                    return false;
                }
            }
            self.last_fire_secs = Some(now_secs);
            return true;
        }

        // fill_percent <= 0.0：先試喝一次，確認喝完後不會回升才判定死亡／空瓶並停止觸發
        match self.zero_state {
            ZeroState::ConfirmedEmpty => false,
            ZeroState::Probing { fired_at } => {
                let confirm_window = self.cooldown_secs.max(Self::MIN_ZERO_CONFIRM_SECS);
                if (now_secs - fired_at) >= confirm_window {
                    self.zero_state = ZeroState::ConfirmedEmpty;
                }
                false
            }
            ZeroState::Normal => {
                if let Some(last) = self.last_fire_secs {
                    if (now_secs - last) < self.cooldown_secs {
                        return false;
                    }
                }
                self.last_fire_secs = Some(now_secs);
                self.zero_state = ZeroState::Probing { fired_at: now_secs };
                true
            }
        }
    }

    #[allow(dead_code)]
    pub fn reset(&mut self) {
        self.last_fire_secs = None;
        self.zero_state = ZeroState::Normal;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_no_fire_above_or_at_threshold() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        assert!(!ctrl.should_fire_at(50.0, 10.0));
        assert!(!ctrl.should_fire_at(45.0, 10.0));
        assert!(!ctrl.should_fire_at(f64::NAN, 10.0));
    }

    #[test]
    fn test_cooldown_blocks_repeat_until_elapsed() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        assert!(ctrl.should_fire_at(30.0, 100.0));
        assert!(!ctrl.should_fire_at(30.0, 100.2));
        assert!(ctrl.should_fire_at(30.0, 100.55));
    }

    #[test]
    fn test_zero_probes_once_then_locks_if_no_recovery() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        // 首次 0%：先試喝一次驗證，不直接停喝
        assert!(ctrl.should_fire_at(0.0, 10.0));
        assert!(!ctrl.is_zero_locked());

        // 確認視窗內（max(0.5, 0.6) = 0.6s）仍為 0%：不連按也不提前鎖定
        assert!(!ctrl.should_fire_at(0.0, 10.3));
        assert!(!ctrl.is_zero_locked());

        // 超過確認視窗仍維持 0%：確認死亡／空瓶並鎖定，不再重複按水
        assert!(!ctrl.should_fire_at(0.0, 10.65));
        assert!(ctrl.is_zero_locked());
        assert!(!ctrl.should_fire_at(0.0, 20.0));
        assert!(ctrl.is_zero_locked());

        // 復活或恢復（> 0%）後立即自動解除鎖定
        assert!(!ctrl.should_fire_at(100.0, 25.0));
        assert!(!ctrl.is_zero_locked());

        // 之後若再次歸零，仍會重新執行一次試喝驗證
        assert!(ctrl.should_fire_at(0.0, 30.0));
    }

    #[test]
    fn test_zero_false_positive_or_mana_empty_recovers_and_keeps_drinking() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        // 0% 觸發試喝
        assert!(ctrl.should_fire_at(0.0, 10.0));
        // 喝完後 0.25s 回升到 20% -> 證實角色活著且有補到，立刻解除試喝狀態
        assert!(!ctrl.should_fire_at(20.0, 10.25)); // 冷卻尚未結束
        assert!(!ctrl.is_zero_locked());
        // 冷卻結束後仍低於門檻 -> 正常繼續補瓶
        assert!(ctrl.should_fire_at(25.0, 10.55));
        assert!(!ctrl.is_zero_locked());
    }

    #[test]
    fn test_reset_zero_lock_clears_death_lock_on_zone_change() {
        let mut ctrl = PotionController::new(45.0, 0.5);
        assert!(ctrl.should_fire_at(0.0, 10.0));
        assert!(!ctrl.should_fire_at(0.0, 11.0));
        assert!(ctrl.is_zero_locked());

        ctrl.reset_zero_lock();
        assert!(!ctrl.is_zero_locked());
        assert!(ctrl.should_fire_at(0.0, 12.0));
    }
}
