"""Photorealistic Cairo + PangoCairo hardware primitives for all authentic Quansheng chassis families."""

from __future__ import annotations

import math
from typing import Any

from ..paint import clamp1, round_rect

_PANGO_READY: bool | None = None
_PANGO_MOD: Any = None
_PANGOCAIRO_MOD: Any = None


def _ensure_pango() -> bool:
    global _PANGO_READY, _PANGO_MOD, _PANGOCAIRO_MOD
    if _PANGO_READY is not None:
        return _PANGO_READY
    try:
        import gi

        gi.require_version("Pango", "1.0")
        gi.require_version("PangoCairo", "1.0")
        from gi.repository import Pango, PangoCairo

        _PANGO_MOD = Pango
        _PANGOCAIRO_MOD = PangoCairo
        _PANGO_READY = True
    except Exception:
        _PANGO_READY = False
    return _PANGO_READY


def draw_pango_text(
    cr: Any,
    text: str,
    x: float,
    y: float,
    *,
    font_desc: str,
    rgba: tuple[float, float, float, float],
    halign: str = "left",
    valign: str = "center",
) -> tuple[float, float]:
    """Crisp PangoCairo text renderer with clean Cairo fallback for headless environments."""
    cr.set_source_rgba(*rgba)
    if _ensure_pango():
        layout = _PANGOCAIRO_MOD.create_layout(cr)
        layout.set_font_description(_PANGO_MOD.FontDescription.from_string(font_desc))
        layout.set_text(text, -1)
        pw, ph = layout.get_pixel_size()
        dx = x if halign == "left" else (x - pw * 0.5 if halign == "center" else x - pw)
        dy = y if valign == "top" else (y - ph * 0.5 if valign == "center" else y - ph)
        cr.move_to(dx, dy)
        _PANGOCAIRO_MOD.show_layout(cr, layout)
        return float(pw), float(ph)
    import cairo

    cr.select_font_face("Sans", cairo.FONT_SLANT_NORMAL, cairo.FONT_WEIGHT_BOLD if "Bold" in font_desc else cairo.FONT_WEIGHT_NORMAL)
    sz = 12.0
    for tok in font_desc.split():
        try:
            sz = float(tok)
        except ValueError:
            pass
    cr.set_font_size(sz * 1.25)
    ext = cr.text_extents(text)
    dx = x if halign == "left" else (x - ext.width * 0.5 - ext.x_bearing if halign == "center" else x - ext.width)
    dy = y + ext.height * 0.38 if valign == "center" else y
    cr.move_to(dx, dy)
    cr.show_text(text)
    return float(ext.width), float(ext.height)


def _trace_quansheng_rf_waves(cr: Any, ox: float = 0.0, oy: float = 0.0) -> None:
    """
    Trace the two authentic Quansheng tapered crescent RF signal waves as closed Bezier ribbons
    (narrowing toward bottom-left, crisp angled caps, hugging the upper-left shoulder of 'Q').
    Coordinate space: wordmark cap-height = 10.0 units, baseline at y = 10.0, Q starts at x = 0.0.
    """
    # Inner RF wave (tucked close to upper-left of Q)
    cr.new_sub_path()
    cr.move_to(ox - 5.2, oy + 5.6)
    cr.curve_to(ox - 4.4, oy + 2.3, ox - 1.7, oy - 0.1, ox + 1.8, oy - 1.1)
    cr.line_to(ox + 2.2, oy + 1.0)
    cr.curve_to(ox - 0.5, oy + 1.8, ox - 2.3, oy + 3.6, ox - 3.0, oy + 5.8)
    cr.close_path()

    # Outer RF wave (extends higher & further left, rising cleanly above cap-height)
    cr.new_sub_path()
    cr.move_to(ox - 9.8, oy + 4.9)
    cr.curve_to(ox - 8.6, oy + 0.2, ox - 4.4, oy - 3.3, ox + 0.9, oy - 4.8)
    cr.line_to(ox + 1.4, oy - 2.4)
    cr.curve_to(ox - 3.0, oy - 1.1, ox - 6.3, oy + 1.6, ox - 7.3, oy + 5.2)
    cr.close_path()


def _paint_quansheng_wordmark(
    cr: Any,
    rgba: tuple[float, float, float, float],
    *,
    include_waves: bool = True,
    k10_style: bool = False,
) -> None:
    """
    Authentic Quansheng corporate vector wordmark (custom-traced from hardware macro photos):
      • Wide extended geometric italic (~20° shear) with thick uniform strokes
      • Distinctive Quansheng 'Q' with angled lower-right slash tail dipping below baseline
      • Open-hook geometric 'G', low-bar 'A', crisp tapered dual RF wave crescents
    Draws in normalized units: total width ~106 (x in [-10 .. +96]), cap height 10 (y in [0 .. 10]).
    """
    import cairo

    cr.set_source_rgba(*rgba)
    if include_waves:
        _trace_quansheng_rf_waves(cr, 0.0, 0.0)
        cr.fill()

    # Apply authentic ~20° italic forward shear around the vertical midpoint of cap-height
    cr.save()
    shear = -0.34
    mat = cairo.Matrix(1.0, 0.0, shear, 1.0, -shear * 5.0, 0.0)
    cr.transform(mat)

    def _draw_Q(x: float, h_sc: float = 1.0) -> float:
        cr.save()
        cr.translate(x, 10.0 * (1.0 - h_sc) * 0.65)
        cr.scale(h_sc, h_sc)
        # Wide squared-oval outer bowl with even-odd inner counter
        cr.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
        cr.new_path()
        round_rect(cr, 0.0, 0.0, 12.2, 10.0, 4.4)
        round_rect(cr, 2.7, 2.3, 6.8, 5.4, 2.2)
        cr.fill()
        # Signature Quansheng underside diagonal tail kicking down-right below baseline
        cr.set_fill_rule(cairo.FILL_RULE_WINDING)
        cr.new_path()
        cr.move_to(4.6, 8.2)
        cr.line_to(7.5, 8.2)
        cr.line_to(10.6, 11.7)
        cr.line_to(7.7, 11.7)
        cr.close_path()
        cr.fill()
        cr.restore()
        return x + 12.2 * h_sc + (1.3 if not k10_style else 1.1)

    def _draw_U(x: float) -> float:
        cr.new_path()
        cr.move_to(x, 0.0)
        cr.line_to(x + 2.6, 0.0)
        cr.line_to(x + 2.6, 6.2)
        cr.curve_to(x + 2.6, 7.6, x + 3.4, 7.9, x + 5.1, 7.9)
        cr.curve_to(x + 6.8, 7.9, x + 7.6, 7.6, x + 7.6, 6.2)
        cr.line_to(x + 7.6, 0.0)
        cr.line_to(x + 10.2, 0.0)
        cr.line_to(x + 10.2, 6.4)
        cr.curve_to(x + 10.2, 9.2, x + 8.3, 10.1, x + 5.1, 10.1)
        cr.curve_to(x + 1.9, 10.1, x, 9.2, x, 6.4)
        cr.close_path()
        cr.fill()
        return x + 11.4

    def _draw_A(x: float) -> float:
        cr.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
        cr.new_path()
        cr.move_to(x + 4.3, 0.0)
        cr.line_to(x + 7.2, 0.0)
        cr.line_to(x + 11.3, 10.0)
        cr.line_to(x + 8.5, 10.0)
        cr.line_to(x + 7.6, 7.7)
        cr.line_to(x + 3.7, 7.7)
        cr.line_to(x + 2.8, 10.0)
        cr.line_to(x + 0.0, 10.0)
        cr.close_path()
        # Triangular counter
        cr.new_sub_path()
        cr.move_to(x + 5.7, 2.5)
        cr.line_to(x + 7.0, 5.7)
        cr.line_to(x + 4.4, 5.7)
        cr.close_path()
        cr.fill()
        cr.set_fill_rule(cairo.FILL_RULE_WINDING)
        return x + 12.1

    def _draw_N(x: float) -> float:
        cr.new_path()
        cr.move_to(x, 10.0)
        cr.line_to(x, 0.0)
        cr.line_to(x + 2.9, 0.0)
        cr.line_to(x + 7.8, 6.4)
        cr.line_to(x + 7.8, 0.0)
        cr.line_to(x + 10.3, 0.0)
        cr.line_to(x + 10.3, 10.0)
        cr.line_to(x + 7.5, 10.0)
        cr.line_to(x + 2.5, 3.5)
        cr.line_to(x + 2.5, 10.0)
        cr.close_path()
        cr.fill()
        return x + 11.6

    def _draw_S(x: float) -> float:
        # Sleek wide geometric S matching Quansheng hardware bezel macro
        cr.new_path()
        cr.move_to(x + 9.9, 2.2)
        cr.line_to(x + 3.8, 2.2)
        cr.curve_to(x + 2.9, 2.2, x + 2.7, 2.6, x + 2.7, 3.1)
        cr.curve_to(x + 2.7, 3.6, x + 3.0, 3.9, x + 4.1, 3.9)
        cr.line_to(x + 6.9, 3.9)
        cr.curve_to(x + 9.5, 3.9, x + 10.4, 5.0, x + 10.4, 6.9)
        cr.curve_to(x + 10.4, 9.0, x + 9.1, 10.0, x + 6.5, 10.0)
        cr.line_to(x + 0.2, 10.0)
        cr.line_to(x + 0.6, 7.8)
        cr.line_to(x + 6.5, 7.8)
        cr.curve_to(x + 7.5, 7.8, x + 7.8, 7.4, x + 7.8, 6.9)
        cr.curve_to(x + 7.8, 6.4, x + 7.4, 6.1, x + 6.4, 6.1)
        cr.line_to(x + 3.5, 6.1)
        cr.curve_to(x + 1.0, 6.1, x + 0.1, 5.0, x + 0.1, 3.1)
        cr.curve_to(x + 0.1, 1.1, x + 1.4, 0.0, x + 4.0, 0.0)
        cr.line_to(x + 10.2, 0.0)
        cr.close_path()
        cr.fill()
        return x + 11.4

    def _draw_H(x: float) -> float:
        cr.new_path()
        cr.rectangle(x, 0.0, 2.6, 10.0)
        cr.rectangle(x + 7.8, 0.0, 2.6, 10.0)
        cr.rectangle(x + 2.4, 3.8, 5.6, 2.3)
        cr.fill()
        return x + 11.7

    def _draw_E(x: float) -> float:
        cr.new_path()
        cr.rectangle(x, 0.0, 2.6, 10.0)
        cr.rectangle(x + 2.4, 0.0, 7.2, 2.2)
        cr.rectangle(x + 2.4, 3.9, 6.2, 2.1)
        cr.rectangle(x + 2.4, 7.8, 7.4, 2.2)
        cr.fill()
        return x + 10.9

    def _draw_G(x: float) -> float:
        # Authentic open-hook geometric 'G' (rounded left bowl, flat horizontal bar, no bottom spur)
        cr.new_path()
        cr.move_to(x + 10.5, 2.2)
        cr.line_to(x + 4.4, 2.2)
        cr.curve_to(x + 3.0, 2.2, x + 2.6, 3.1, x + 2.6, 5.0)
        cr.curve_to(x + 2.6, 6.9, x + 3.0, 7.8, x + 4.4, 7.8)
        cr.line_to(x + 8.1, 7.8)
        cr.line_to(x + 8.1, 6.1)
        cr.line_to(x + 5.1, 6.1)
        cr.line_to(x + 5.1, 4.1)
        cr.line_to(x + 10.6, 4.1)
        cr.line_to(x + 10.6, 10.0)
        cr.line_to(x + 4.2, 10.0)
        cr.curve_to(x + 1.1, 10.0, x + 0.0, 8.2, x + 0.0, 5.0)
        cr.curve_to(x + 0.0, 1.8, x + 1.1, 0.0, x + 4.2, 0.0)
        cr.line_to(x + 10.5, 0.0)
        cr.close_path()
        cr.fill()
        return x + 11.2

    cx = 0.0
    cx = _draw_Q(cx, h_sc=1.18 if k10_style else 1.04)
    cx = _draw_U(cx)
    cx = _draw_A(cx)
    cx = _draw_N(cx)
    if k10_style:
        cx += 1.6
    cx = _draw_S(cx)
    cx = _draw_H(cx)
    cx = _draw_E(cx)
    cx = _draw_N(cx)
    _draw_G(cx)
    cr.restore()


def draw_quansheng_logo(cr: Any, cx: float, cy: float, scale: float = 1.0, *, dark: bool = False) -> None:
    """Authentic Quansheng dual-RF-wave + geometric extended-italic vector wordmark."""
    cr.save()
    cr.translate(cx, cy)
    sc = scale * 1.18
    cr.scale(sc, sc)
    # Center the [-10 .. +104] x [0 .. 10] vector coordinate box on (0, 0)
    cr.translate(-48.0, -5.0)
    rgba = (0.08, 0.09, 0.11, 0.96) if dark else (0.94, 0.95, 0.97, 0.98)
    _paint_quansheng_wordmark(cr, rgba, include_waves=True, k10_style=False)
    cr.restore()


def draw_k10_logo_badge(cr: Any, cx: float, cy: float, scale: float = 1.0) -> tuple[float, float, float]:
    """
    Authentic UV-K10 Pro contoured glossy-black QUANSHENG brow emblem using the exact vector wordmark:
      • Custom raised left lobe hugging the tapered dual RF crescent waves (breaking upward into brow)
      • Glossy jet-black plaque with crisp metallic silver outline rim
      • Returns (arc_ox, arc_oy, vec_scale) so live RX/TX LED waves paint directly inside it.
    """
    import cairo

    sc = scale * 1.16
    ox_local = -49.5
    oy_local = -4.6

    cr.save()
    cr.translate(cx, cy)
    cr.scale(sc, sc)
    cr.translate(ox_local, oy_local)

    def _badge_outline(pad: float = 0.0) -> None:
        # Sleek contoured pill wrapping the wordmark + raised curved lobe hugging the dual RF waves
        round_rect(cr, -3.5 - pad, -2.5 - pad, 113.5 + pad * 2.0, 15.6 + pad * 2.0, 6.2 + pad * 0.4)
        cr.new_sub_path()
        cr.arc(-4.6, 0.6, 8.8 + pad, 0, 2 * math.pi)
        cr.new_sub_path()
        cr.arc(0.4, 3.8, 7.6 + pad, 0, 2 * math.pi)

    # Crisp bright metallic rim catchlight along lower/outer edge
    cr.save()
    cr.translate(0.0, 0.85)
    _badge_outline(pad=0.85)
    cr.set_source_rgba(1.0, 0.99, 0.95, 0.36)
    cr.fill()
    cr.restore()

    # Recessed seam shadow
    _badge_outline(pad=0.9)
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.68)
    cr.fill()

    # Glossy jet-black plaque fill
    _badge_outline(pad=0.0)
    pat_bg = cairo.LinearGradient(0, -10.0, 0, 14.0)
    pat_bg.add_color_stop_rgb(0.0, 0.16, 0.17, 0.19)
    pat_bg.add_color_stop_rgb(0.45, 0.055, 0.06, 0.07)
    pat_bg.add_color_stop_rgb(1.0, 0.025, 0.028, 0.035)
    cr.set_source(pat_bg)
    cr.fill()

    # Authentic metallic silver-white Quansheng vector wordmark (waves painted dynamically by draw_k10_logo_led)
    _paint_quansheng_wordmark(cr, (0.91, 0.93, 0.96, 0.98), include_waves=False, k10_style=True)
    cr.restore()
    return cx + ox_local * sc, cy + oy_local * sc, sc


def draw_k10_logo_led(cr: Any, arc_ox: float, arc_oy: float, scale: float, state: str) -> None:
    """
    Dynamic illuminated dual RF crescent waves integrated directly into the UV-K10 Pro QUANSHENG badge:
      • Idle/off: subtle dark-frosted silver/pewter crescent waves (faithful to unlit photos)
      • RX (green): glowing emerald-green waves + soft bloom
      • TX (red): glowing red-orange waves + soft bloom
      • DFU (orange): glowing amber waves + soft bloom
    """
    import cairo

    if state in ("rx", "green"):
        col = (0.18, 0.96, 0.38)
        core = (0.86, 1.0, 0.88)
        lit = True
    elif state in ("tx", "red"):
        col = (0.98, 0.24, 0.14)
        core = (1.0, 0.86, 0.80)
        lit = True
    elif state in ("dfu", "orange"):
        col = (0.98, 0.64, 0.10)
        core = (1.0, 0.95, 0.78)
        lit = True
    else:
        col = (0.56, 0.59, 0.64)
        core = (0.76, 0.79, 0.84)
        lit = False

    cr.save()
    cr.translate(arc_ox, arc_oy)
    cr.scale(scale, scale)

    if lit:
        bloom = cairo.RadialGradient(-4.5, 0.5, 1.0, -4.5, 0.5, 15.0)
        bloom.add_color_stop_rgba(0.0, col[0], col[1], col[2], 0.58)
        bloom.add_color_stop_rgba(0.45, col[0], col[1], col[2], 0.20)
        bloom.add_color_stop_rgba(1.0, col[0], col[1], col[2], 0.0)
        cr.set_source(bloom)
        cr.new_path()
        cr.arc(-4.5, 0.5, 15.0, 0, 2 * math.pi)
        cr.fill()

    _trace_quansheng_rf_waves(cr, 0.0, 0.0)
    cr.set_source_rgba(col[0], col[1], col[2], 0.98 if lit else 0.82)
    cr.fill_preserve()
    if lit:
        cr.set_source_rgba(core[0], core[1], core[2], 0.55)
        cr.set_line_width(0.65)
        cr.stroke()
    else:
        cr.new_path()

    cr.restore()


def draw_phillips_screw(cr: Any, cx: float, cy: float, r: float = 7.0) -> None:
    """Machined silver Phillips pan-head PCB mounting screw with crisp cross-slot."""
    import cairo

    cr.new_path()
    cr.arc(cx, cy + 0.8, r + 1.2, 0, 2 * math.pi)
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.46)
    cr.fill()

    pat = cairo.RadialGradient(cx - r * 0.32, cy - r * 0.32, 0.6, cx, cy, r)
    pat.add_color_stop_rgb(0.0, 0.98, 0.98, 0.99)
    pat.add_color_stop_rgb(0.42, 0.78, 0.80, 0.82)
    pat.add_color_stop_rgb(0.80, 0.50, 0.52, 0.54)
    pat.add_color_stop_rgb(1.0, 0.30, 0.32, 0.34)
    cr.new_path()
    cr.arc(cx, cy, r, 0, 2 * math.pi)
    cr.set_source(pat)
    cr.fill_preserve()
    cr.set_source_rgba(0.10, 0.12, 0.14, 0.60)
    cr.set_line_width(0.75)
    cr.stroke()

    arm = r * 0.58
    cr.set_source_rgb(0.16, 0.17, 0.19)
    cr.set_line_width(max(1.5, r * 0.25))
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    cr.new_path()
    cr.move_to(cx - arm, cy)
    cr.line_to(cx + arm, cy)
    cr.move_to(cx, cy - arm)
    cr.line_to(cx, cy + arm)
    cr.stroke()


def draw_hex_torx_bolt(cr: Any, cx: float, cy: float, r: float = 5.8) -> None:
    """3D countersunk machined stainless hex-socket bolt with concentric chamfer collar."""
    import cairo

    cr.set_source_rgba(0.03, 0.035, 0.045, 0.96)
    cr.arc(cx, cy, r + 2.2, 0, 2 * math.pi)
    cr.fill()

    cr.set_source_rgba(1.0, 0.99, 0.96, 0.26)
    cr.set_line_width(0.85)
    cr.arc(cx, cy, r + 2.3, math.pi * 0.12, math.pi * 0.88)
    cr.stroke()

    pat = cairo.RadialGradient(cx - r * 0.34, cy - r * 0.34, 0.5, cx, cy, r)
    pat.add_color_stop_rgb(0.0, 0.97, 0.96, 0.94)
    pat.add_color_stop_rgb(0.45, 0.78, 0.77, 0.74)
    pat.add_color_stop_rgb(0.82, 0.44, 0.43, 0.41)
    pat.add_color_stop_rgb(1.0, 0.24, 0.23, 0.22)
    cr.set_source(pat)
    cr.arc(cx, cy, r, 0, 2 * math.pi)
    cr.fill()

    hr = r * 0.48
    cr.new_sub_path()
    for i in range(6):
        ang = i * (math.pi / 3.0) + math.pi / 6.0
        px, py = cx + hr * math.cos(ang), cy + hr * math.sin(ang)
        cr.move_to(px, py) if i == 0 else cr.line_to(px, py)
    cr.close_path()
    cr.set_source_rgb(0.13, 0.13, 0.14)
    cr.fill()


def draw_frosted_led(cr: Any, x: float, y: float, w: float, h: float, state: str, *, rectangular: bool = True) -> None:
    """Translucent frosted polycarbonate light-pipe LED driven by BK4829 GPIO REG_0x33."""
    import cairo

    round_rect(cr, x - 1.5, y - 1.0, w + 3.0, h + 2.2, 3.0 if rectangular else 3.6)
    cr.set_source_rgb(0.06, 0.07, 0.08)
    cr.fill()

    round_rect(cr, x, y + 0.3, w, h - 0.6, 2.2)
    cx, cy = x + w * 0.5, y + h * 0.52
    if state in ("rx", "green"):
        core, mid, outer = (0.84, 1.0, 0.88), (0.12, 0.94, 0.42), (0.04, 0.52, 0.20)
    elif state in ("tx", "red"):
        core, mid, outer = (1.0, 0.84, 0.82), (0.98, 0.20, 0.20), (0.62, 0.06, 0.06)
    elif state in ("dfu", "orange"):
        core, mid, outer = (1.0, 0.95, 0.74), (0.98, 0.62, 0.08), (0.68, 0.34, 0.02)
    else:
        core, mid, outer = (0.90, 0.92, 0.94), (0.74, 0.76, 0.79), (0.50, 0.53, 0.56)

    pat = cairo.RadialGradient(cx, cy - 0.8, 0.8, cx, cy, w * 0.68)
    pat.add_color_stop_rgb(0.0, *core)
    pat.add_color_stop_rgb(0.55, *mid)
    pat.add_color_stop_rgb(1.0, *outer)
    cr.set_source(pat)
    cr.fill_preserve()
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.40)
    cr.set_line_width(0.8)
    cr.stroke()

    cr.new_path()
    cr.move_to(x + 2.5, y + 1.8)
    cr.line_to(x + w - 2.5, y + 1.8)
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.64 if state != "off" else 0.34)
    cr.set_line_width(1.0)
    cr.stroke()

    if state in ("rx", "green", "tx", "red", "dfu", "orange"):
        bloom = cairo.RadialGradient(cx, cy, 1.5, cx, cy, 24.0)
        bloom.add_color_stop_rgba(0.0, mid[0], mid[1], mid[2], 0.62)
        bloom.add_color_stop_rgba(0.42, mid[0], mid[1], mid[2], 0.22)
        bloom.add_color_stop_rgba(1.0, mid[0], mid[1], mid[2], 0.0)
        cr.set_source(bloom)
        cr.new_path()
        cr.arc(cx, cy, 24.0, 0, 2 * math.pi)
        cr.fill()


def draw_top_flashlight(
    cr: Any, tx: float, by: float, torch_on: bool, *, compact: bool = False, bare_led: bool = False
) -> None:
    """3D top flashlight turret housing (or bare 5mm glass LED beam on PCB view) with realistic directional beam."""
    import cairo

    hw = 13.5 if compact else 16.0
    hh = 12.5 if compact else 15.0
    ty = by - (10.0 if compact else 12.0)

    if torch_on:
        cr.save()
        cr.new_path()
        cr.move_to(tx - hw * 0.60, ty + 2)
        cr.line_to(tx - hw * 2.5, 0)
        cr.line_to(tx + hw * 2.5, 0)
        cr.line_to(tx + hw * 0.60, ty + 2)
        cr.close_path()
        beam = cairo.LinearGradient(tx, ty + 2, tx, 0)
        beam.add_color_stop_rgba(0.0, 1.0, 0.99, 0.90, 0.88)
        beam.add_color_stop_rgba(0.45, 1.0, 0.97, 0.82, 0.42)
        beam.add_color_stop_rgba(1.0, 1.0, 0.95, 0.78, 0.0)
        cr.set_source(beam)
        cr.fill()
        tg = cairo.RadialGradient(tx, ty + 2, 1.5, tx, ty + 2, 34.0)
        tg.add_color_stop_rgba(0.0, 1.0, 1.0, 0.96, 1.0)
        tg.add_color_stop_rgba(0.32, 1.0, 0.98, 0.84, 0.60)
        tg.add_color_stop_rgba(1.0, 1.0, 0.95, 0.75, 0.0)
        cr.set_source(tg)
        cr.new_path()
        cr.arc(tx, ty + 2, 34.0, 0, 2 * math.pi)
        cr.fill()
        cr.restore()

    if bare_led:
        return

    pat_fl = cairo.LinearGradient(tx - hw, ty, tx + hw, ty + hh)
    pat_fl.add_color_stop_rgb(0.0, 0.25, 0.26, 0.29)
    pat_fl.add_color_stop_rgb(1.0, 0.08, 0.09, 0.11)
    cr.set_source(pat_fl)
    round_rect(cr, tx - hw, ty, hw * 2.0, hh, 5.0)
    cr.fill()

    round_rect(cr, tx - hw * 0.56, ty + 1.5, hw * 1.12, 4.5, 2.2)
    if torch_on:
        cr.set_source_rgba(1.0, 1.0, 0.96, 0.98)
    else:
        cr.set_source_rgba(0.66, 0.70, 0.76, 0.40)
    cr.fill()


def _draw_key_glyph(cr: Any, cx: float, cy: float, w: float = 10.6, h: float = 5.4) -> None:
    """Compact horizontal padlock-key glyph matching factory UV-K1(8) silkscreen (ring right, teeth left)."""
    import cairo

    cr.save()
    cr.set_source_rgba(0.93, 0.95, 0.98, 0.96)
    cr.set_line_width(1.15)
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    cr.set_line_join(cairo.LINE_JOIN_ROUND)
    x0 = cx - w * 0.5
    r = h * 0.36
    ring_cx = x0 + w - r - 0.5
    cr.new_path()
    cr.arc(ring_cx, cy, r, 0, 2 * math.pi)
    cr.stroke()
    cr.new_path()
    cr.move_to(ring_cx - r, cy)
    cr.line_to(x0 + 0.5, cy)
    cr.move_to(x0 + 1.5, cy)
    cr.line_to(x0 + 1.5, cy + h * 0.44)
    cr.move_to(x0 + 3.6, cy)
    cr.line_to(x0 + 3.6, cy + h * 0.34)
    cr.stroke()
    cr.restore()


def _draw_boxed_badge(cr: Any, letter: str, cx: float, cy: float, size: float = 9.0) -> None:
    round_rect(cr, cx - size * 0.5, cy - size * 0.5, size, size, 2.0)
    cr.set_source_rgba(0.94, 0.95, 0.97, 0.95)
    cr.fill()
    draw_pango_text(
        cr, letter, cx, cy, font_desc="Adwaita Sans Bold 6.0", rgba=(0.08, 0.08, 0.09, 0.98), halign="center", valign="center"
    )


def draw_k1_keycap(
    cr: Any,
    x: float,
    y: float,
    w: float,
    h: float,
    primary: str,
    sub1: str,
    sub2: str,
    *,
    press_t: float,
    hover_t: float,
    is_nav: bool = False,
    homing_pip: bool = False,
    accent: tuple[float, float, float] = (0.18, 0.56, 1.0),
) -> None:
    """
    Authentic Quansheng UV-K1 flush-milled satin-rubber keycap (`K1_VIEW_E_FRONT_BACK.png`):
      • Tight machined armor aperture (crisp 3.8px radius, NO bloated cushion frames!)
      • Flat-satin dark charcoal silicone top with subtle upper-edge specular catchlight
      • Crisp high-contrast silkscreen matching factory K1 proportions (wide < > chevrons,
        large left-aligned geometric digits, neat 2-line right legends, subtle homing pip on 5)
    """
    import cairo

    p = clamp1(press_t)
    hv = clamp1(hover_t)
    rad = 4.0

    # Deep dark aperture pocket milled cleanly through the metallic armor plate
    round_rect(cr, x - 0.8, y - 0.8, w + 1.6, h + 1.6, rad + 0.8)
    cr.set_source_rgb(0.03, 0.032, 0.038)
    cr.fill()

    # Subtle bottom-edge metallic chamfer reflection beneath aperture
    cr.set_source_rgba(1.0, 0.98, 0.94, 0.18)
    cr.set_line_width(0.75)
    cr.move_to(x + rad, y + h + 1.1)
    cr.line_to(x + w - rad, y + h + 1.1)
    cr.stroke()

    if p > 0.02:
        round_rect(cr, x - 1.3, y - 1.3, w + 2.6, h + 2.6, rad + 1.3)
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.36 * p)
        cr.fill()

    # Tight silicone dome keytop sitting almost flush inside the metallic window
    inset = 1.3
    dy = 1.5 * p
    ix = x + inset + 0.25 * p
    iy = y + inset + dy - 0.35 * (1.0 - p)
    iw = w - inset * 2.0 - 0.5 * p
    ih = h - inset * 2.0 - 0.3 * p
    ir = max(2.6, rad - 0.8)

    if p < 0.95:
        round_rect(cr, ix, iy + 1.6 * (1.0 - p), iw, ih, ir)
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.68 * (1.0 - p))
        cr.fill()

    round_rect(cr, ix, iy, iw, ih, ir)
    top_v = 0.175 + 0.055 * hv - 0.06 * p
    mid_v = 0.135 + 0.040 * hv - 0.04 * p
    bot_v = 0.105 + 0.025 * hv - 0.02 * p
    pat = cairo.LinearGradient(ix, iy, ix, iy + ih)
    pat.add_color_stop_rgb(0.0, top_v, top_v, top_v + 0.008)
    pat.add_color_stop_rgb(0.45, mid_v, mid_v, mid_v + 0.008)
    pat.add_color_stop_rgb(1.0, bot_v, bot_v, bot_v + 0.008)
    cr.set_source(pat)
    cr.fill_preserve()

    if p > 0.02:
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.92 * p)
        cr.set_line_width(1.3)
    else:
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.13 + 0.10 * hv)
        cr.set_line_width(0.8)
    cr.stroke()

    # Authentic tiny molded tactile homing pip at bottom-center edge of key 5 (zero overlap!)
    if homing_pip:
        cr.arc(ix + iw * 0.5, iy + ih - 2.4, 1.15, 0, 2 * math.pi)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.32)
        cr.fill()

    ink = (0.96, 0.97, 0.99, 0.98)
    sub1_ink = (0.91, 0.93, 0.96, 0.94)
    sub2_ink = (0.78, 0.81, 0.86, 0.86)

    if primary in ("_K1_LT_", "_K1_GT_"):
        cr.save()
        cr.set_source_rgba(*ink)
        cr.set_line_width(2.0)
        cr.set_line_cap(cairo.LINE_CAP_ROUND)
        cr.set_line_join(cairo.LINE_JOIN_ROUND)
        cx, cy = ix + iw * 0.5, iy + ih * 0.5
        if primary == "_K1_LT_":
            cr.move_to(cx + 4.8, cy - 6.8)
            cr.line_to(cx - 4.4, cy)
            cr.line_to(cx + 4.8, cy + 6.8)
        else:
            cr.move_to(cx - 4.8, cy - 6.8)
            cr.line_to(cx + 4.4, cy)
            cr.line_to(cx - 4.8, cy + 6.8)
        cr.stroke()
        cr.restore()
    elif is_nav or (not sub1 and not sub2):
        draw_pango_text(
            cr, primary, ix + iw * 0.5, iy + ih * 0.5,
            font_desc="Adwaita Sans Bold 8.8", rgba=ink, halign="center", valign="center",
        )
    else:
        # Exact K1(8) silkscreen proportions (`K1_VIEW_D_FRONT.png`):
        # Crisp left-aligned primary digit/symbol + cleanly aligned right legend column
        p_size = "15.2" if primary == "*" else "13.6"
        p_x = ix + 4.8
        p_y = iy + ih * (0.55 if primary == "*" else 0.50)
        draw_pango_text(
            cr, primary, p_x, p_y, font_desc=f"Adwaita Sans Medium {p_size}", rgba=ink, halign="left", valign="center"
        )
        sx = ix + iw * 0.44
        rx_mid = ix + iw * 0.70

        if sub1 and sub2:
            if sub1 == "_KEY_":
                # Factory K1 '#' key: compact key glyph centered directly above 'F'
                _draw_key_glyph(cr, rx_mid, iy + ih * 0.31, 10.6, 5.4)
                draw_pango_text(
                    cr, sub2, rx_mid, iy + ih * 0.69,
                    font_desc="Adwaita Sans Medium 6.8", rgba=sub1_ink, halign="center", valign="center",
                )
            elif sub2 == "_RET_":
                # Factory K1 '*' key: 'Scan' above compact return/reverse arrow
                draw_pango_text(cr, sub1, rx_mid, iy + ih * 0.31, font_desc="Adwaita Sans Medium 6.4", rgba=sub1_ink, halign="center", valign="center")
                cr.save()
                cr.set_source_rgba(*sub1_ink)
                cr.set_line_width(1.15)
                cr.set_line_cap(cairo.LINE_CAP_ROUND)
                cr.set_line_join(cairo.LINE_JOIN_ROUND)
                ry = iy + ih * 0.70
                ax0, ax1 = rx_mid - 5.2, rx_mid + 5.2
                cr.new_path()
                cr.move_to(ax1, ry - 2.6)
                cr.line_to(ax1, ry)
                cr.line_to(ax0, ry)
                cr.move_to(ax0 + 2.6, ry - 1.9)
                cr.line_to(ax0, ry)
                cr.line_to(ax0 + 2.6, ry + 1.9)
                cr.stroke()
                cr.restore()
            else:
                draw_pango_text(cr, sub1, sx, iy + ih * 0.33, font_desc="Adwaita Sans Medium 6.5", rgba=sub1_ink, halign="left", valign="center")
                draw_pango_text(cr, sub2, sx, iy + ih * 0.68, font_desc="Adwaita Sans 6.0", rgba=sub2_ink, halign="left", valign="center")
        elif sub1:
            draw_pango_text(cr, sub1, sx, iy + ih * 0.50, font_desc="Adwaita Sans Medium 7.2", rgba=sub1_ink, halign="left", valign="center")


def _draw_fm_radio_glyph(cr: Any, cx: float, cy: float, rgba: tuple[float, float, float, float]) -> None:
    """Compact miniature FM broadcast radio icon matching the factory UV-K10 Pro '0' key."""
    import cairo

    cr.save()
    cr.set_source_rgba(*rgba)
    cr.set_line_width(1.1)
    cr.set_line_cap(cairo.LINE_CAP_ROUND)
    cr.set_line_join(cairo.LINE_JOIN_ROUND)
    w, h = 11.5, 7.6
    x0, y0 = cx - w * 0.5, cy - h * 0.5 + 1.2
    # Diagonal whip antenna sprouting from top-left
    cr.new_path()
    cr.move_to(x0 + 2.2, y0)
    cr.line_to(x0 + 8.6, y0 - 3.0)
    cr.stroke()
    # Rounded radio casing
    round_rect(cr, x0, y0, w, h, 1.8)
    cr.stroke()
    # Tiny speaker grille circle (left) & dial lines (right)
    cr.new_path()
    cr.arc(x0 + 3.4, y0 + h * 0.52, 1.8, 0, 2 * math.pi)
    cr.stroke()
    cr.new_path()
    cr.move_to(x0 + 6.8, y0 + 2.6)
    cr.line_to(x0 + 9.6, y0 + 2.6)
    cr.move_to(x0 + 6.8, y0 + 5.0)
    cr.line_to(x0 + 9.6, y0 + 5.0)
    cr.stroke()
    cr.restore()


def _chamfered_key_path(cr: Any, x: float, y: float, w: float, h: float, r: float, corner: str) -> None:
    """Rounded rectangle with an optional sculpted outer corner cut matching the UV-K10 Pro keypad contour."""
    c = 12.0
    tl = c if corner == "tl" else r
    tr = c if corner == "tr" else r
    br = c if corner == "br" else r
    bl = c if corner == "bl" else r

    cr.new_sub_path()
    cr.move_to(x + tl, y)
    cr.line_to(x + w - tr, y)
    if corner == "tr":
        cr.curve_to(x + w - tr * 0.30, y, x + w, y + tr * 0.30, x + w, y + tr)
    else:
        cr.arc(x + w - tr, y + tr, tr, -math.pi * 0.5, 0.0)
    cr.line_to(x + w, y + h - br)
    if corner == "br":
        cr.curve_to(x + w, y + h - br * 0.30, x + w - br * 0.30, y + h, x + w - br, y + h)
    else:
        cr.arc(x + w - br, y + h - br, br, 0.0, math.pi * 0.5)
    cr.line_to(x + bl, y + h)
    if corner == "bl":
        cr.curve_to(x + bl * 0.30, y + h, x, y + h - bl * 0.30, x, y + h - bl)
    else:
        cr.arc(x + bl, y + h - bl, bl, math.pi * 0.5, math.pi)
    cr.line_to(x, y + tl)
    if corner == "tl":
        cr.curve_to(x, y + tl * 0.30, x + tl * 0.30, y, x + tl, y)
    else:
        cr.arc(x + tl, y + tl, tl, math.pi, math.pi * 1.5)
    cr.close_path()


def draw_k10_keycap(
    cr: Any,
    x: float,
    y: float,
    w: float,
    h: float,
    primary: str,
    sub1: str,
    sub2: str,
    *,
    press_t: float,
    hover_t: float,
    is_nav: bool = False,
    homing_pip: bool = False,
    corner: str = "",
    accent: tuple[float, float, float] = (0.17, 0.64, 0.96),
) -> None:
    """
    Authentic Quansheng UV-K10 Pro sculpted matte-black rubber keycap:
      • Contoured 45° outer-corner chamfers on MENU / EXIT / 7 / #
      • Satin-black convex dome with crisp upper highlight edge
      • Bold white primary digits + cohesive sky-blue secondary legends & FM radio icon on '0'
    """
    import cairo

    p = clamp1(press_t)
    hv = clamp1(hover_t)
    rad = 2.6

    # Tight dark recessed pocket
    _chamfered_key_path(cr, x - 0.5, y - 0.5, w + 1.0, h + 1.0, rad + 0.5, corner)
    cr.set_source_rgb(0.018, 0.020, 0.024)
    cr.fill()

    if p > 0.02:
        _chamfered_key_path(cr, x - 1.0, y - 1.0, w + 2.0, h + 2.0, rad + 1.0, corner)
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.42 * p)
        cr.fill()

    inset = 0.85
    dy = 1.2 * p
    ix = x + inset + 0.15 * p
    iy = y + inset + dy - 0.25 * (1.0 - p)
    iw = w - inset * 2.0 - 0.3 * p
    ih = h - inset * 2.0 - 0.2 * p
    ir = max(2.0, rad - 0.4)

    if p < 0.95:
        _chamfered_key_path(cr, ix, iy + 1.4 * (1.0 - p), iw, ih, ir, corner)
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.78 * (1.0 - p))
        cr.fill()

    # Convex satin-black keycap dome (deeper black matching real UV-K10 Pro rubber keys)
    _chamfered_key_path(cr, ix, iy, iw, ih, ir, corner)
    top_v = 0.215 + 0.055 * hv - 0.065 * p
    mid_v = 0.130 + 0.038 * hv - 0.042 * p
    bot_v = 0.082 + 0.022 * hv - 0.022 * p
    pat = cairo.LinearGradient(ix, iy, ix, iy + ih)
    pat.add_color_stop_rgb(0.0, top_v, top_v + 0.004, top_v + 0.010)
    pat.add_color_stop_rgb(0.24, mid_v, mid_v + 0.003, mid_v + 0.008)
    pat.add_color_stop_rgb(0.84, bot_v, bot_v + 0.002, bot_v + 0.006)
    pat.add_color_stop_rgb(1.0, bot_v * 0.78, bot_v * 0.80, bot_v * 0.86)
    cr.set_source(pat)
    cr.fill_preserve()

    # Subtle top-edge catchlight
    cr.save()
    cr.clip_preserve()
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.10 + 0.05 * hv - 0.04 * p)
    cr.rectangle(ix, iy, iw, 1.8)
    cr.fill()
    cr.restore()

    if p > 0.02:
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.95 * p)
        cr.set_line_width(1.25)
    else:
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.14 + 0.10 * hv)
        cr.set_line_width(0.70)
    cr.stroke()

    # Molded tactile homing ridge on '5'
    if homing_pip:
        round_rect(cr, ix + iw * 0.5 - 3.2, iy + ih - 2.0, 6.4, 1.1, 0.55)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.28)
        cr.fill()

    ink = (0.97, 0.98, 1.00, 0.99)
    sky_ink = (0.42, 0.72, 0.99, 0.98)
    sub_ink = (0.48, 0.76, 0.99, 0.96)

    if primary in ("_K1_LT_", "_K1_GT_"):
        cr.save()
        cr.set_source_rgba(*sky_ink)
        cr.set_line_width(1.95)
        cr.set_line_cap(cairo.LINE_CAP_ROUND)
        cr.set_line_join(cairo.LINE_JOIN_ROUND)
        cx, cy = ix + iw * 0.5, iy + ih * 0.5
        if primary == "_K1_LT_":
            cr.move_to(cx + 3.8, cy - 5.2)
            cr.line_to(cx - 3.6, cy)
            cr.line_to(cx + 3.8, cy + 5.2)
        else:
            cr.move_to(cx - 3.8, cy - 5.2)
            cr.line_to(cx + 3.6, cy)
            cr.line_to(cx - 3.8, cy + 5.2)
        cr.stroke()
        cr.restore()
    elif is_nav or (not sub1 and not sub2):
        draw_pango_text(
            cr, primary, ix + iw * 0.5, iy + ih * 0.5,
            font_desc="Adwaita Sans Bold 7.2", rgba=ink, halign="center", valign="center",
        )
    else:
        p_size = "14.5" if primary == "*" else "12.4"
        p_x = ix + 4.8
        p_y = iy + ih * (0.58 if primary == "*" else 0.50)
        draw_pango_text(
            cr, primary, p_x, p_y, font_desc=f"Adwaita Sans Bold {p_size}", rgba=ink, halign="left", valign="center"
        )
        sx = ix + iw * 0.43

        if sub1 == "_RADIO_":
            _draw_fm_radio_glyph(cr, ix + iw * 0.67, iy + ih * 0.50, sky_ink)
        elif sub1 and sub2:
            draw_pango_text(cr, sub1, sx, iy + ih * 0.33, font_desc="Adwaita Sans Bold 5.9", rgba=sub_ink, halign="left", valign="center")
            draw_pango_text(cr, sub2, sx, iy + ih * 0.67, font_desc="Adwaita Sans Medium 5.7", rgba=sub_ink, halign="left", valign="center")
        elif sub1:
            draw_pango_text(cr, sub1, sx, iy + ih * 0.50, font_desc="Adwaita Sans Bold 6.4", rgba=sub_ink, halign="left", valign="center")


def draw_3d_keycap(
    cr: Any,
    x: float,
    y: float,
    w: float,
    h: float,
    primary: str,
    sub1: str,
    sub2: str,
    *,
    press_t: float,
    hover_t: float,
    radius: float = 10.0,
    is_nav: bool = False,
    homing_nub: bool = False,
    accent: tuple[float, float, float] = (0.98, 0.46, 0.06),
) -> None:
    """Pillowed oval/lozenge rubber keycap for UV-K5 / UV-K5v3 / UV-K6 / UV-5R Plus."""
    import cairo

    p = clamp1(press_t)
    hv = clamp1(hover_t)

    round_rect(cr, x - 0.9, y + 0.9, w + 1.8, h + 1.1, radius + 1.2)
    cr.set_source_rgba(1.0, 0.99, 0.96, 0.18)
    cr.fill()

    round_rect(cr, x - 1.0, y - 1.0, w + 2.0, h + 2.0, radius + 1.0)
    cr.set_source_rgb(0.035, 0.04, 0.048)
    cr.fill()

    if p > 0.02:
        round_rect(cr, x - 1.5, y - 1.5, w + 3.0, h + 3.0, radius + 1.5)
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.34 * p)
        cr.fill()

    gasket = 2.1
    dy = 1.6 * p
    ix = x + gasket + 0.3 * p
    iy = y + gasket + dy - 0.4 * (1.0 - p)
    iw = w - gasket * 2.0 - 0.6 * p
    ih = h - gasket * 2.0 - 0.35 * p
    ir = max(3.0, radius - 1.4)

    if p < 0.95:
        round_rect(cr, ix, iy + 1.8 * (1.0 - p), iw, ih, ir)
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.72 * (1.0 - p))
        cr.fill()

    round_rect(cr, ix, iy, iw, ih, ir)
    t_l = 0.23 + 0.06 * hv - 0.09 * p
    m_l = 0.17 + 0.04 * hv - 0.05 * p
    b_l = 0.12 + 0.025 * hv - 0.02 * p
    pat = cairo.LinearGradient(ix, iy, ix, iy + ih)
    pat.add_color_stop_rgb(0.0, t_l, t_l, t_l + 0.01)
    pat.add_color_stop_rgb(0.45, m_l, m_l, m_l + 0.01)
    pat.add_color_stop_rgb(1.0, b_l, b_l, b_l + 0.01)
    cr.set_source(pat)
    cr.fill_preserve()

    if p > 0.02:
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.92 * p)
        cr.set_line_width(1.35)
    else:
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.15 + 0.10 * hv)
        cr.set_line_width(0.9)
    cr.stroke()

    if homing_nub:
        cr.arc(ix + iw * 0.5, iy + ih - 2.3, 1.1, 0, 2 * math.pi)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.28)
        cr.fill()

    ink = (0.95, 0.96, 0.98, 0.98)
    sub_ink = (0.90, 0.92, 0.95, 0.92)
    sub2_ink = (0.78, 0.81, 0.86, 0.85)

    if primary in ("_CHEV_UP_", "_CHEV_DN_"):
        cr.save()
        cr.set_source_rgba(*ink)
        cr.set_line_width(2.2)
        cr.set_line_cap(cairo.LINE_CAP_ROUND)
        cr.set_line_join(cairo.LINE_JOIN_ROUND)
        cx = ix + iw * 0.5
        if primary == "_CHEV_UP_":
            cy2 = iy + ih * (0.40 if sub1 else 0.50)
            cr.move_to(cx - 8.0, cy2 + 3.5)
            cr.line_to(cx, cy2 - 4.3)
            cr.line_to(cx + 8.0, cy2 + 3.5)
        else:
            cy2 = iy + ih * (0.60 if sub1 else 0.50)
            cr.move_to(cx - 8.0, cy2 - 3.5)
            cr.line_to(cx, cy2 + 4.3)
            cr.line_to(cx + 8.0, cy2 - 3.5)
        cr.stroke()
        cr.restore()
        if sub1 and sub1.startswith("[") and sub1.endswith("]") and len(sub1) == 3:
            _draw_boxed_badge(cr, sub1[1], ix + iw * 0.5, iy + ih * (0.75 if primary == "_CHEV_UP_" else 0.25), 8.6)
    elif is_nav or (not sub1 and not sub2):
        if sub1.startswith("[") and sub1.endswith("]") and len(sub1) == 3:
            is_exit = primary == "EXIT"
            draw_pango_text(
                cr, primary, ix + iw * (0.34 if is_exit else 0.36), iy + ih * 0.50,
                font_desc="Adwaita Sans Bold Italic 8.1" if is_exit else "Adwaita Sans Bold Italic 13.0",
                rgba=ink, halign="center", valign="center",
            )
            _draw_boxed_badge(cr, sub1[1], ix + iw * (0.80 if is_exit else 0.76), iy + ih * 0.50, 8.3 if is_exit else 9.0)
        else:
            draw_pango_text(cr, primary, ix + iw * 0.5, iy + ih * 0.5, font_desc="Adwaita Sans Bold 9.2", rgba=ink, halign="center", valign="center")
    else:
        is_compact = iw < 55.0
        p_size = ("12.4" if is_compact else "13.8") if primary != "*" else ("14.0" if is_compact else "15.2")
        p_x = ix + (4.8 if is_compact else 5.8)
        p_y = iy + ih * (0.55 if primary == "*" else 0.49)
        pw, _ = draw_pango_text(cr, primary, p_x, p_y, font_desc=f"Adwaita Sans Medium {p_size}", rgba=ink, halign="left", valign="center")
        sx = p_x + max(pw, 9.0) + 2.6

        if sub1 and sub2:
            if sub1 == "_KEY_":
                _draw_key_glyph(cr, sx, iy + ih * 0.14, 13.2, 8.0)
            else:
                draw_pango_text(cr, sub1, sx, iy + ih * 0.29, font_desc="Adwaita Sans Medium 6.0", rgba=sub_ink, halign="left", valign="center")
            if sub2 == "_KEY_":
                _draw_key_glyph(cr, sx, iy + ih * 0.56, 13.0, 7.8)
            else:
                draw_pango_text(cr, sub2, sx, iy + ih * 0.70, font_desc="Adwaita Sans 5.8", rgba=sub2_ink, halign="left", valign="center")
        elif sub1:
            if sub1 == "_KEY_":
                _draw_key_glyph(cr, sx + 8.5, iy + ih * 0.50, 13.0, 7.6)
            else:
                draw_pango_text(cr, sub1, sx, iy + ih * 0.50, font_desc="Adwaita Sans Medium 6.4", rgba=sub_ink, halign="left", valign="center")


def draw_k1_side_shroud(cr: Any, bx: float, by: float, bh: float, side_specs: list[tuple[str, float, float, float, float, bool, int]]) -> None:
    """Compact left polymer flank & sculpted side-button wells for UV-K1."""
    import cairo

    sh_x = bx - 14.5
    top_y = by + 10.0
    bot_y = by + bh - 10.0

    cr.new_path()
    cr.move_to(bx + 4, top_y - 3)
    cr.curve_to(bx - 10, top_y - 1, sh_x - 2, top_y + 10, sh_x - 2, top_y + 24)
    cr.line_to(sh_x - 2, bot_y - 22)
    cr.curve_to(sh_x - 2, bot_y - 8, bx - 10, bot_y + 4, bx + 4, bot_y + 6)
    cr.close_path()
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.40)
    cr.fill()

    cr.new_path()
    cr.move_to(bx + 6, top_y - 4)
    cr.curve_to(bx - 8, top_y - 3, sh_x, top_y + 8, sh_x, top_y + 22)
    cr.line_to(sh_x, bot_y - 22)
    cr.curve_to(sh_x, bot_y - 8, bx - 8, bot_y + 3, bx + 6, bot_y + 4)
    cr.close_path()
    pat_cheek = cairo.LinearGradient(sh_x, 0, bx + 4, 0)
    pat_cheek.add_color_stop_rgb(0.0, 0.055, 0.06, 0.07)
    pat_cheek.add_color_stop_rgb(0.32, 0.145, 0.155, 0.175)
    pat_cheek.add_color_stop_rgb(0.72, 0.085, 0.09, 0.105)
    pat_cheek.add_color_stop_rgb(1.0, 0.035, 0.04, 0.045)
    cr.set_source(pat_cheek)
    cr.fill_preserve()
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.09)
    cr.set_line_width(0.9)
    cr.stroke()

    for _kn, sx, sy, sw, sh, is_ptt, _dots in side_specs:
        round_rect(cr, sx + 4.0, sy - 2.4, sw - 2.0, sh + 4.8, 8.0 if is_ptt else 6.0)
        cr.set_source_rgba(0.015, 0.015, 0.02, 0.90)
        cr.fill()


def draw_k5_side_shroud(cr: Any, bx: float, by: float, bh: float, side_specs: list[tuple[str, float, float, float, float, bool, int]]) -> None:
    """Sculpted UV-K5 / UV-K5v3 / UV-K6 matte polymer left side-guard & rear battery flank (`UVK6.3.png`)."""
    import cairo

    rear_x = bx - 7.5
    guard_x = bx - 14.5
    top_y = by + 16.0
    guard_top = by + 38.0
    waist_y = by + 298.0
    bot_y = by + bh - 12.0

    cr.new_path()
    cr.move_to(bx + 4, top_y)
    cr.curve_to(bx - 5, top_y + 2, rear_x - 2, guard_top - 4, rear_x - 2, guard_top + 6)
    cr.curve_to(guard_x - 2, guard_top + 12, guard_x - 2, guard_top + 20, guard_x - 2, guard_top + 28)
    cr.line_to(guard_x - 2, waist_y - 14)
    cr.curve_to(guard_x - 2, waist_y + 2, rear_x - 2, waist_y + 8, rear_x - 2, waist_y + 18)
    cr.line_to(rear_x - 2, bot_y - 18)
    cr.curve_to(rear_x - 2, bot_y - 4, bx - 5, bot_y + 4, bx + 4, bot_y + 6)
    cr.close_path()
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.40)
    cr.fill()

    cr.new_path()
    cr.move_to(bx + 6, top_y - 2)
    cr.curve_to(bx - 4, top_y, rear_x, top_y + 14, rear_x, top_y + 28)
    cr.line_to(rear_x, bot_y - 20)
    cr.curve_to(rear_x, bot_y - 6, bx - 4, bot_y + 2, bx + 6, bot_y + 4)
    cr.close_path()
    pat_rear = cairo.LinearGradient(rear_x, 0, bx + 4, 0)
    pat_rear.add_color_stop_rgb(0.0, 0.07, 0.075, 0.085)
    pat_rear.add_color_stop_rgb(0.45, 0.145, 0.155, 0.17)
    pat_rear.add_color_stop_rgb(1.0, 0.04, 0.045, 0.055)
    cr.set_source(pat_rear)
    cr.fill_preserve()
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.08)
    cr.set_line_width(0.85)
    cr.stroke()

    cr.new_path()
    cr.move_to(bx + 4, guard_top - 4)
    cr.curve_to(bx - 6, guard_top - 2, guard_x, guard_top + 8, guard_x, guard_top + 20)
    cr.line_to(guard_x, waist_y - 14)
    cr.curve_to(guard_x, waist_y - 2, bx - 6, waist_y + 8, bx + 4, waist_y + 10)
    cr.close_path()
    pat_g = cairo.LinearGradient(guard_x, 0, bx + 3, 0)
    pat_g.add_color_stop_rgb(0.0, 0.06, 0.065, 0.075)
    pat_g.add_color_stop_rgb(0.26, 0.18, 0.19, 0.21)
    pat_g.add_color_stop_rgb(0.68, 0.11, 0.115, 0.13)
    pat_g.add_color_stop_rgb(1.0, 0.04, 0.045, 0.05)
    cr.set_source(pat_g)
    cr.fill_preserve()
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.12)
    cr.set_line_width(0.9)
    cr.stroke()

    for _kn, sx, sy, sw, sh, is_ptt, _dots in side_specs:
        round_rect(cr, sx + 1.5, sy - 4.0, sw + 1.0, sh + 8.0, 8.5 if is_ptt else 6.5)
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.08)
        cr.fill()
        round_rect(cr, sx + 3.0, sy - 2.6, sw - 0.5, sh + 5.2, 7.5 if is_ptt else 5.5)
        cr.set_source_rgba(0.015, 0.015, 0.02, 0.92)
        cr.fill()


def draw_snap_dome(
    cr: Any,
    cx: float,
    cy: float,
    radius: float,
    label: str = "",
    *,
    press_t: float = 0.0,
    hover_t: float = 0.0,
    accent: tuple[float, float, float] = (0.18, 0.56, 1.0),
    white_ring: bool = True,
) -> None:
    """Photorealistic brushed stainless-steel PCB snap-dome contact (for Open Shell & Bare PCB views)."""
    import cairo

    p = clamp1(press_t)
    hv = clamp1(hover_t)

    # White PCB silkscreen / Kapton ring around contact pad
    if white_ring:
        cr.new_path()
        cr.arc(cx, cy, radius + 3.0, 0, 2 * math.pi)
        cr.set_source_rgba(0.94, 0.96, 0.94, 0.88)
        cr.set_line_width(1.6)
        cr.stroke()

    # Outer copper/ENIG pad collar
    cr.new_path()
    cr.arc(cx, cy, radius + 1.1, 0, 2 * math.pi)
    cr.set_source_rgb(0.42, 0.36, 0.20)
    cr.fill()

    if p > 0.02 or hv > 0.02:
        cr.new_path()
        cr.arc(cx, cy, radius + 2.6, 0, 2 * math.pi)
        cr.set_source_rgba(accent[0], accent[1], accent[2], 0.42 * p + 0.16 * hv)
        cr.fill()

    # Metallic snap-dome disc with spun conical highlight
    r = radius * (1.0 - 0.06 * p)
    ox = -r * (0.28 - 0.18 * p)
    oy = -r * (0.30 - 0.22 * p)
    pat = cairo.RadialGradient(cx + ox, cy + oy, r * 0.08, cx, cy, r)
    if p > 0.3:
        pat.add_color_stop_rgb(0.0, 0.72, 0.74, 0.76)
        pat.add_color_stop_rgb(0.55, 0.48, 0.49, 0.50)
        pat.add_color_stop_rgb(1.0, 0.26, 0.26, 0.28)
    else:
        pat.add_color_stop_rgb(0.0, 0.96 + 0.04 * hv, 0.95 + 0.04 * hv, 0.92 + 0.04 * hv)
        pat.add_color_stop_rgb(0.45, 0.76, 0.75, 0.72)
        pat.add_color_stop_rgb(0.82, 0.50, 0.49, 0.47)
        pat.add_color_stop_rgb(1.0, 0.32, 0.31, 0.30)
    cr.new_path()
    cr.arc(cx, cy, r, 0, 2 * math.pi)
    cr.set_source(pat)
    cr.fill_preserve()
    cr.set_source_rgba(0.08, 0.09, 0.10, 0.65)
    cr.set_line_width(0.85)
    cr.stroke()

    # Inner dimple ring on dome crown
    cr.new_path()
    cr.arc(cx, cy, r * 0.46, 0, 2 * math.pi)
    cr.set_source_rgba(1.0, 1.0, 1.0, 0.26 * (1.0 - 0.6 * p))
    cr.set_line_width(0.7)
    cr.stroke()

    if label:
        draw_pango_text(
            cr,
            label,
            cx,
            cy,
            font_desc="Adwaita Sans Bold 6.5",
            rgba=(0.06, 0.08, 0.10, 0.52 + 0.38 * hv),
            halign="center",
            valign="center",
        )
