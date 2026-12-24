#!/usr/bin/env python3
"""Count the green energy-line pixels of a gadget tooltip frame.

The tooltip's energy line is drawn in Minecraft's green (upstream's
`ChatFormatting.GREEN`, 0x55FF55): the shift hint is gray and every other
tooltip line is white. `horizon-ctl` has no parsed tooltip readback, so the
frame is the observable. It is a full-resolution PNG, so the GUI rectangle is
scaled by `width / gui_width` before it is counted.

usage: tooltip_pixels.py PNG GUI_WIDTH X0 Y0 X1 Y1
prints the number of green pixels inside the GUI rectangle.
"""
import sys

from PIL import Image


def green_pixels(path, gui_width, box):
    image = Image.open(path).convert("RGB")
    width, height = image.size
    scale = width / gui_width if gui_width else 1.0
    x0, y0, x1, y1 = (int(value * scale) for value in box)
    pixels = image.load()
    count = 0
    for y in range(max(y0, 0), min(y1, height)):
        for x in range(max(x0, 0), min(x1, width)):
            red, green, blue = pixels[x, y]
            # The energy line is `ChatFormatting.GREEN`, 0x55FF55 = (85, 255, 85).
            # A loose "greenish" test also counted the inventory's recipe-book icon,
            # a darker green measured at (86, 173, 86) / (71, 142, 71): 405 pixels on
            # the stone control frame. Requiring the bright text green keeps the
            # energy line and drops the icon.
            if green >= 200 and green - red >= 100 and green - blue >= 100:
                count += 1
    return count


def main(argv):
    if len(argv) != 7:
        print(__doc__.strip(), file=sys.stderr)
        return 2
    gui_width = float(argv[2])
    box = tuple(int(value) for value in argv[3:7])
    print(green_pixels(argv[1], gui_width, box))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
