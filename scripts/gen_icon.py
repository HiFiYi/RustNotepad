#!/usr/bin/env python3
"""Generate the RustNotepad app icon (PNG) using only the Python standard library."""
import math, struct, zlib, sys

SIZE = 1024
SS = 2  # supersampling factor

def lerp(a, b, t): return a + (b - a) * t
def clamp(x, a=0.0, b=1.0): return max(a, min(b, x))

def sd_round_box(px, py, cx, cy, hw, hh, r):
    dx = abs(px - cx) - hw + r
    dy = abs(py - cy) - hh + r
    ox = max(dx, 0.0); oy = max(dy, 0.0)
    return math.hypot(ox, oy) + min(max(dx, dy), 0.0) - r

def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay))
    return math.hypot(pax - bax * h, pay - bay * h)

def coverage(d, w):  # signed distance to alpha, with width w (AA)
    return clamp(0.5 - d / w)

def render(size):
    out = bytearray(size * size * 4)
    for y in range(size):
        for x in range(size):
            # supersample
            acc = [0.0, 0.0, 0.0, 0.0]
            for sy in range(SS):
                for sx in range(SS):
                    fx = (x + (sx + 0.5) / SS) / size
                    fy = (y + (sy + 0.5) / SS) / size
                    aa = 1.6 / size
                    # tile: inset 0.08, rounded
                    d_tile = sd_round_box(fx, fy, 0.5, 0.5, 0.42, 0.42, 0.185)
                    a = coverage(d_tile, aa)
                    if a <= 0: continue
                    # gradient
                    t = clamp((fx * 0.45 + fy * 0.75 - 0.18) / 0.82)
                    r = lerp(1.0, 0.894, t); g = lerp(0.478, 0.302, t); b = lerp(0.271, 0.122, t)
                    # subtle top-left sheen
                    sheen = clamp(1.0 - math.hypot(fx - 0.25, fy - 0.18) / 0.55) * 0.10
                    r = lerp(r, 1.0, sheen); g = lerp(g, 1.0, sheen); b = lerp(b, 1.0, sheen)
                    # prompt glyph:
                    w = 0.078  # half stroke width
                    # '>' three segments
                    def glyph_a(gx, gy):
                        draw = 0.0
                        for (ax, ay, bx, by) in [(0.292, 0.352, 0.492, 0.512), (0.492, 0.512, 0.292, 0.672), (0.592, 0.672, 0.778, 0.672)]:
                            d = sd_segment(gx, gy, ax, ay, bx, by) - w
                            draw = max(draw, coverage(d, aa))
                        return draw
                    ga = glyph_a(fx, fy)
                    r = lerp(r, 1.0, ga); g = lerp(g, 0.984, ga); b = lerp(b, 0.965, ga)
                    # yellow dot
                    dd = math.hypot(fx - 0.765, fy - 0.288) - 0.046
                    da = coverage(dd, aa)
                    r = lerp(r, 1.0, da); g = lerp(g, 0.871, da); b = lerp(b, 0.62, da)
                    acc[0] += r * a; acc[1] += g * a; acc[2] += b * a; acc[3] += a
            n = SS * SS
            a = acc[3] / n
            i = (y * size + x) * 4
            if a > 0:
                out[i] = int(round(clamp(acc[0] / acc[3]) * 255))
                out[i+1] = int(round(clamp(acc[1] / acc[3]) * 255))
                out[i+2] = int(round(clamp(acc[2] / acc[3]) * 255))
                out[i+3] = int(round(clamp(a) * 255))
    return out

def write_png(path, size, rgba):
    def chunk(tag, data):
        c = struct.pack('>I', len(data)) + tag + data
        return c + struct.pack('>I', zlib.crc32(tag + data) & 0xffffffff)
    raw = bytearray()
    for y in range(size):
        raw.append(0)
        raw += rgba[y*size*4:(y+1)*size*4]
    png = b'\x89PNG\r\n\x1a\n'
    png += chunk(b'IHDR', struct.pack('>IIBBBBB', size, size, 8, 6, 0, 0, 0))
    png += chunk(b'IDAT', zlib.compress(bytes(raw), 9))
    png += chunk(b'IEND', b'')
    with open(path, 'wb') as f: f.write(png)

if __name__ == '__main__':
    out = sys.argv[1] if len(sys.argv) > 1 else 'assets/icon.png'
    size = int(sys.argv[2]) if len(sys.argv) > 2 else 512
    write_png(out, size, render(size))
    print('wrote', out)
