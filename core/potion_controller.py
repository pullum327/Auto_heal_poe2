"""補瓶觸發邏輯：門檻、冷卻。"""

from __future__ import annotations

import time
from typing import Callable


class PotionController:
    def __init__(
        self,
        threshold: float = 45.0,
        cooldown: float = 1.0,
        clock: Callable[[], float] = time.monotonic,
    ) -> None:
        self.threshold = threshold
        self.cooldown = cooldown
        self._clock = clock
        self._last_fire: float | None = None

    def update_settings(
        self,
        threshold: float | None = None,
        cooldown: float | None = None,
    ) -> None:
        if threshold is not None:
            self.threshold = threshold
        if cooldown is not None:
            self.cooldown = cooldown

    def should_fire(self, fill_percent: float) -> bool:
        if fill_percent <= 0:
            return False

        if fill_percent >= self.threshold:
            return False

        now = self._clock()
        if self._last_fire is not None and (now - self._last_fire) < self.cooldown:
            return False

        self._last_fire = now
        return True

    def reset(self) -> None:
        self._last_fire = None
