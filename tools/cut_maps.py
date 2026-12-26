"""Prepares callout pictures for the overlay.

Removes the patterned background and the title, and splits each picture into
two layers, so that the ground can fade while walls and numbers stay readable:

    <id>-floor.webp   the ground
    <id>-marks.webp   walls, buildings, numbers
    <id>-thumb.webp   both, small, for the picker

Usage: python tools/cut_maps.py <folder with <id>.webp files> ui/maps
Needs: pip install pillow numpy opencv-python-headless
"""

import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

WORK_WIDTH = 1200  # The originals are 2000 wide.
BOX = (800, 880)  # Largest size of a layer.
PAD = 14  # Room for the soft shadow around the map.
THUMB = 330

FLOOR = (141, 149, 236)
BUILDING = (10, 10, 18)
RIM = (20, 20, 36)
HALO = (38, 40, 72)
WHITE = (255, 255, 255)
LIGHT = (184, 190, 246)  # Lighter squares on a few maps.


def ramp(x, low, high):
    return np.clip((x - low) / (high - low), 0, 1)


def blur(mask, sigma):
    return cv2.GaussianBlur(mask.astype(np.float32), (0, 0), sigma)


def contours(mask):
    return cv2.findContours(mask.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)[0]


def filled(mask, min_area):
    out = np.zeros(mask.shape, np.uint8)
    for contour in contours(mask):
        if cv2.contourArea(contour) >= min_area:
            cv2.drawContours(out, [contour], -1, 1, -1)
    return out


def title_bottom(white):
    """The last row of the title, the first line of white text."""
    rows = np.flatnonzero(white.sum(1) > 0)
    last = rows[0]
    for row in rows[1:]:
        if row - last > 4:
            break
        last = row
    return last


def outline(rgb):
    """The map's shape, and white labels that stand outside it."""
    r, g, b = (rgb[..., i].astype(int) for i in range(3))
    ground = (b - r > 45) & (b > 195) & (r > 90)
    white = rgb.min(-1) > 225
    black = rgb.max(-1) < 6
    top = title_bottom(white) + 3
    if ground.mean() < 0.05:  # Midwich: darker ground inside a white frame.
        frame = white.copy()
        frame[:top] = False
        shape = filled(frame, 0.2 * frame.size)
        return shape, np.zeros_like(shape)
    white[:top] = black[:top] = ground[:top] = False
    solid = cv2.morphologyEx((ground | white | black).astype(np.uint8), cv2.MORPH_OPEN, np.ones((3, 3)))
    solid = cv2.morphologyEx(solid | ground, cv2.MORPH_CLOSE, np.ones((7, 7)))
    count, parts = cv2.connectedComponents(solid)
    keep = np.unique(parts[cv2.erode(ground.astype(np.uint8), np.ones((9, 9))) > 0])
    shape = filled(np.isin(parts, keep[keep > 0]), 1500)
    # Shadows around some maps are black too and leave ragged edges.
    shape = cv2.morphologyEx(shape, cv2.MORPH_OPEN, np.ones((9, 9)))
    labels = white & (cv2.dilate(shape, np.ones((5, 5))) == 0)
    return shape, labels.astype(np.uint8)


def layer(shape, items):
    """Stacks (color, mask) pairs, bottom first, into one RGBA picture."""
    color = np.zeros(shape + (3,), np.float32)
    alpha = np.zeros(shape, np.float32)
    for rgb, mask in items:
        mask = mask.astype(np.float32)
        total = mask + alpha * (1 - mask)
        rgb = np.asarray(rgb, np.float32)
        color = (rgb * mask[..., None] + color * (alpha * (1 - mask))[..., None]) / np.maximum(total, 1e-6)[..., None]
        alpha = total
    return Image.fromarray(np.dstack([color, alpha * 255]).round().clip(0, 255).astype(np.uint8))


def cut(path):
    picture = Image.open(path).convert("RGB")
    height = round(WORK_WIDTH * picture.height / picture.width)
    rgb = np.asarray(picture.resize((WORK_WIDTH, height), Image.LANCZOS))
    shape, labels = outline(rgb)
    near_labels = cv2.dilate(labels, np.ones((5, 5)))
    ys, xs = np.nonzero(shape | near_labels)
    window = np.s_[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
    h, w = shape[window].shape
    scale = min((BOX[0] - 2 * PAD) / w, (BOX[1] - 2 * PAD) / h)
    size = (round(w * scale), round(h * scale))

    def fit(mask):
        method = cv2.INTER_AREA if scale < 1 else cv2.INTER_CUBIC
        return np.pad(cv2.resize(mask[window].astype(np.float32), size, interpolation=method), PAD)

    light = (rgb[..., 0] > 160) & (rgb[..., 0] < 225) & (shape > 0)
    light = cv2.morphologyEx(light.astype(np.uint8), cv2.MORPH_OPEN, np.ones((13, 13)))
    near_light = cv2.dilate(light, np.ones((5, 5)))
    dark_ground = np.median(rgb[shape > 0][:, 2]) < 195
    red, blue = rgb[..., 0], rgb[..., 2]
    white = np.where(near_light, ramp(red.astype(np.float32), 215, 250), ramp(red.astype(np.float32), 165, 245))
    light = fit(cv2.morphologyEx(light, cv2.MORPH_CLOSE, np.ones((41, 41))))
    white = fit(white * np.maximum(shape, near_labels))
    limits = (30, 100) if dark_ground else (40, 205)
    wall = fit((1 - ramp(blue.astype(np.float32), *limits)) * shape) * (1 - white)
    shape = np.clip(fit(shape), 0, 1)
    solid = (shape > 0.5).astype(np.uint8)
    rim = blur(cv2.dilate(solid, np.ones((3, 3))) - cv2.erode(solid, np.ones((3, 3))), 0.6)
    halo = np.clip(blur(white, 5) * 1.9, 0, 0.85) * 0.75
    glow = np.clip(blur(shape, 10) * 0.55, 0, 1) * (1 - shape)

    floor = layer(shape.shape, [((0, 0, 0), glow * 0.8), (FLOOR, shape), (LIGHT, light)])
    marks = layer(shape.shape, [(HALO, halo), (RIM, rim), (BUILDING, wall * 0.94), (WHITE, white)])
    return floor, marks


def main(source, target):
    target.mkdir(parents=True, exist_ok=True)
    for path in sorted(source.glob("*.webp")):
        floor, marks = cut(path)
        thumb = Image.alpha_composite(floor, marks)
        thumb.thumbnail((THUMB, THUMB), Image.LANCZOS)
        for name, picture, quality in ("floor", floor, 80), ("marks", marks, 88), ("thumb", thumb, 88):
            picture.save(target / f"{path.stem}-{name}.webp", quality=quality, method=5)


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
