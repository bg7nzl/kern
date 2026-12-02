"""Physical rotary knob models for Kern Dock:
  • `PowerPotentiometer`: Quansheng top power-switch + analog volume potentiometer
    with mechanical breakaway resistance, tactile ON/OFF detent click, and log audio taper.
  • `RotaryEncoderKnob`: Stepped quadrature rotary encoder model ready for K10 Pro dual knobs
    and future Kern OS global gain / encoder volume dialog integration.
"""

from __future__ import annotations

import dataclasses


@dataclasses.dataclass(frozen=True)
class KnobEvent:
    """Result of a drag or scroll step on a rotary knob."""

    clicked_on: bool = False
    clicked_off: bool = False
    volume_changed: bool = False
    strained: bool = False
    encoder_delta: int = 0


class PowerPotentiometer:
    """
    Exact mechanical model of a Quansheng power/volume potentiometer:
      • `OFF` state sits at `-135°`. Turning clockwise (dragging up/right) encounters
        spring-loaded initial breakaway resistance (`BREAKAWAY_ON_PX`), straining visually
        from `-135° -> -122°` until the torque threshold is crossed and it **snaps ON**
        to `-102°` (`volume = 0.08`) with a crisp detent click.
      • Once `ON`, continuous rotation sweeps `-102° .. +135°` across `volume = 0.0 .. 1.0`,
        producing a realistic logarithmic audio taper (`audio_gain = volume ** 1.65`).
      • Turning counter-clockwise below `0.0` hits the OFF stop resistance (`BREAKAWAY_OFF_PX`),
        straining before snapping **OFF** at `-135°`.
    """

    ANGLE_OFF_DEG = -135.0
    ANGLE_STRAIN_ON_DEG = -122.0
    ANGLE_ON_MIN_DEG = -102.0
    ANGLE_ON_MAX_DEG = 135.0

    BREAKAWAY_ON_PX = 26.0
    BREAKAWAY_OFF_PX = 24.0
    SWEEP_PX = 155.0

    def __init__(self, *, powered: bool = True, volume: float = 0.35) -> None:
        self.powered: bool = bool(powered)
        self.volume: float = max(0.0, min(1.0, float(volume))) if self.powered else 0.0
        self.detent_strain: float = 0.0  # 0.0 .. 1.0 while pushing against ON/OFF breakaway
        self.dragging: bool = False
        self._accum_px: float = 0.0

    @property
    def volume_pct(self) -> int:
        return int(round(self.volume * 100.0)) if self.powered else 0

    @property
    def audio_gain(self) -> float:
        """Logarithmic analog potentiometer taper (A-taper) for natural speaker/headphone volume."""
        if not self.powered or self.volume <= 0.001:
            return 0.0
        return max(0.0, min(1.0, self.volume**1.65))

    @property
    def angle_deg(self) -> float:
        if not self.powered:
            return self.ANGLE_OFF_DEG + self.detent_strain * (self.ANGLE_STRAIN_ON_DEG - self.ANGLE_OFF_DEG)
        base = self.ANGLE_ON_MIN_DEG + self.volume * (self.ANGLE_ON_MAX_DEG - self.ANGLE_ON_MIN_DEG)
        if self.volume <= 0.001 and self.detent_strain > 0.0:
            # Visual pre-click dip toward the OFF detent
            return base - self.detent_strain * 12.0
        return base

    def sync_external(self, *, powered: bool, volume_pct: int | None = None) -> None:
        """Synchronize model from live emulator/device state when not actively dragging."""
        if self.dragging:
            return
        self.powered = bool(powered)
        self.detent_strain = 0.0
        if not self.powered:
            self.volume = 0.0
        elif volume_pct is not None:
            self.volume = max(0.0, min(1.0, float(volume_pct) / 100.0))

    def begin_drag(self) -> None:
        self.dragging = True
        self._accum_px = 0.0
        self.detent_strain = 0.0

    def end_drag(self) -> bool:
        """Release drag: any un-snapped spring strain rebounds cleanly to its rest detent."""
        had_strain = self.detent_strain > 0.0
        self.dragging = False
        self._accum_px = 0.0
        self.detent_strain = 0.0
        return had_strain

    def drag_delta(self, delta_cw_px: float) -> KnobEvent:
        """
        Apply a clockwise drag increment in logical pixels (positive = turn clockwise / louder / ON,
        negative = turn counter-clockwise / quieter / OFF).
        """
        if abs(delta_cw_px) < 1e-4:
            return KnobEvent()

        if not self.powered:
            if delta_cw_px > 0.0:
                self._accum_px = max(0.0, self._accum_px + delta_cw_px)
                if self._accum_px >= self.BREAKAWAY_ON_PX:
                    overshoot = self._accum_px - self.BREAKAWAY_ON_PX
                    self.powered = True
                    self.detent_strain = 0.0
                    self._accum_px = 0.0
                    self.volume = max(0.08, min(1.0, 0.08 + overshoot / self.SWEEP_PX))
                    return KnobEvent(clicked_on=True, volume_changed=True)
                self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_ON_PX)
                return KnobEvent(strained=True)
            else:
                if self._accum_px > 0.0:
                    self._accum_px = max(0.0, self._accum_px + delta_cw_px)
                    self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_ON_PX)
                    return KnobEvent(strained=True)
                return KnobEvent()

        # Powered ON: smooth continuous potentiometer sweep with mechanical OFF stop
        prev_vol = self.volume
        if self.volume <= 0.0001 and delta_cw_px < 0.0:
            self._accum_px += -delta_cw_px
            if self._accum_px >= self.BREAKAWAY_OFF_PX:
                self.powered = False
                self.volume = 0.0
                self.detent_strain = 0.0
                self._accum_px = 0.0
                return KnobEvent(clicked_off=True, volume_changed=True)
            self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_OFF_PX)
            return KnobEvent(strained=True)

        if self._accum_px > 0.0 and delta_cw_px > 0.0:
            # Pulling back off the OFF stop before resuming volume sweep
            self._accum_px = max(0.0, self._accum_px - delta_cw_px)
            self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_OFF_PX)
            return KnobEvent(strained=True)

        raw_vol = self.volume + (delta_cw_px / self.SWEEP_PX)
        if raw_vol < 0.0:
            self.volume = 0.0
            self._accum_px = min(self.BREAKAWAY_OFF_PX, -raw_vol * self.SWEEP_PX * 0.5)
            self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_OFF_PX)
            return KnobEvent(volume_changed=(prev_vol != 0.0), strained=True)

        self.volume = min(1.0, raw_vol)
        self._accum_px = 0.0
        self.detent_strain = 0.0
        return KnobEvent(volume_changed=(abs(self.volume - prev_vol) >= 0.002))

    def scroll_step(self, steps_cw: float) -> KnobEvent:
        """Discrete wheel rotation (+1 = clockwise/up, -1 = counter-clockwise/down)."""
        if not self.powered:
            if steps_cw > 0:
                self._accum_px += steps_cw * (self.BREAKAWAY_ON_PX * 0.55)
                if self._accum_px >= self.BREAKAWAY_ON_PX:
                    self.powered = True
                    self.volume = 0.12
                    self.detent_strain = 0.0
                    self._accum_px = 0.0
                    return KnobEvent(clicked_on=True, volume_changed=True)
                self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_ON_PX)
                return KnobEvent(strained=True)
            self._accum_px = 0.0
            self.detent_strain = 0.0
            return KnobEvent()

        if steps_cw < 0 and self.volume <= 0.001:
            self._accum_px += (-steps_cw) * (self.BREAKAWAY_OFF_PX * 0.55)
            if self._accum_px >= self.BREAKAWAY_OFF_PX:
                self.powered = False
                self.volume = 0.0
                self.detent_strain = 0.0
                self._accum_px = 0.0
                return KnobEvent(clicked_off=True, volume_changed=True)
            self.detent_strain = min(1.0, self._accum_px / self.BREAKAWAY_OFF_PX)
            return KnobEvent(strained=True)

        self._accum_px = 0.0
        self.detent_strain = 0.0
        prev_vol = self.volume
        self.volume = max(0.0, min(1.0, self.volume + steps_cw * 0.06))
        return KnobEvent(volume_changed=(abs(self.volume - prev_vol) >= 0.002))


class RotaryEncoderKnob:
    """
    Stepped mechanical rotary encoder model (detent clicks -> signed integer delta).
    Structured for future Kern OS global-gain / volume-dialog encoder & K10 Pro secondary knob.
    """

    STEP_PX = 14.0

    def __init__(self, *, mode: str = "tune") -> None:
        self.mode: str = mode  # "tune" | "volume_dialog"
        self.angle_deg: float = 0.0
        self._accum_px: float = 0.0

    def drag_delta(self, delta_cw_px: float) -> KnobEvent:
        self._accum_px += delta_cw_px
        steps = int(self._accum_px / self.STEP_PX)
        if steps == 0:
            return KnobEvent()
        self._accum_px -= steps * self.STEP_PX
        self.angle_deg = (self.angle_deg + steps * 18.0) % 360.0
        return KnobEvent(encoder_delta=steps)
