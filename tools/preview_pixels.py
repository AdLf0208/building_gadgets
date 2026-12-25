#!/usr/bin/env python3
"""Count the green-tinted ghost cells of a held-cell preview frame.

The preview draws `white_concrete` cubes tinted `0xFF00FF00`, so their visible faces
are bright saturated green. Ordinary HUD green (the XP bar, the recipe-book icon) is
darker and smaller. This prints `<green_pixels> <ghost_regions>`, where a region is a
4-connected group of at least `MIN_REGION` bright-green pixels; separated ghost cubes
are separate regions.

usage: preview_pixels.py PNG [MIN_REGION]
"""
import sys
from PIL import Image

MIN_PIXEL = 200
MIN_CHROMA = 110
DEFAULT_MIN_REGION = 60


def green_points(path):
    image = Image.open(path).convert("RGB")
    width, height = image.size
    pixels = image.load()
    points = set()
    for y in range(height):
        for x in range(width):
            red, green, blue = pixels[x, y]
            if green >= MIN_PIXEL and green - red >= MIN_CHROMA and green - blue >= MIN_CHROMA:
                points.add((x, y))
    return points


def regions(points, min_area):
    seen = set()
    sizes = []
    for point in points:
        if point in seen:
            continue
        seen.add(point)
        stack = [point]
        area = 0
        while stack:
            x, y = stack.pop()
            area += 1
            for neighbor in ((x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)):
                if neighbor in points and neighbor not in seen:
                    seen.add(neighbor)
                    stack.append(neighbor)
        if area >= min_area:
            sizes.append(area)
    return sizes


def main(argv):
    if len(argv) not in (2, 3):
        print(__doc__.strip(), file=sys.stderr)
        return 2
    points = green_points(argv[1])
    min_area = int(argv[2]) if len(argv) == 3 else DEFAULT_MIN_REGION
    sizes = regions(points, min_area)
    print(f"{len(points)} {len(sizes)}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
