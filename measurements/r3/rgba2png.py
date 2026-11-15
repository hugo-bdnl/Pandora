import sys, zlib, struct
src, dst = sys.argv[1], sys.argv[2]
w, h = 1920, 1080
raw = open(src, 'rb').read()
assert len(raw) == w*h*4
rows = b''.join(b'\x00' + raw[y*w*4:(y+1)*w*4] for y in range(h))
def chunk(t, d):
    c = struct.pack('>I', len(d)) + t + d
    return c + struct.pack('>I', zlib.crc32(t + d) & 0xffffffff)
png = b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)) + chunk(b'IDAT', zlib.compress(rows, 6)) + chunk(b'IEND', b'')
open(dst, 'wb').write(png)
