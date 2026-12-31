"""Membuat assets/icon.ico dan assets/icon.png: stik putih di kotak biru-teal keluarga Sandy Mind. Butuh Pillow."""
from PIL import Image, ImageDraw

N = 1024
latar = Image.new("RGB", (N, N))
latar.putdata([tuple(int(a + (b - a) * (x + y) / (2 * N)) for a, b in ((47, 22), (111, 179), (237, 165))) for y in range(N) for x in range(N)])
topeng = Image.new("L", (N, N), 0)
ImageDraw.Draw(topeng).rounded_rectangle((0, 0, N - 1, N - 1), 225, fill=255)

badan = Image.new("L", (N, N), 0)
d = ImageDraw.Draw(badan)
d.rounded_rectangle((190, 300, 834, 640), 165, fill=255)
d.polygon([(195, 440), (400, 600), (255, 790), (125, 740)], fill=255)
d.polygon([(829, 440), (624, 600), (769, 790), (899, 740)], fill=255)
d.ellipse((118, 640, 278, 800), fill=255)
d.ellipse((746, 640, 906, 800), fill=255)
# D-pad dan tombol dilubangi sehingga warna latar terlihat.
d.rounded_rectangle((268, 438, 448, 498), 18, fill=0)
d.rounded_rectangle((328, 378, 388, 558), 18, fill=0)
for x, y in ((666, 398), (736, 468), (666, 538), (596, 468)):
    d.ellipse((x - 36, y - 36, x + 36, y + 36), fill=0)

gambar = Image.composite(Image.new("RGB", (N, N), "white"), latar, badan).convert("RGBA")
gambar.putalpha(topeng)
gambar.resize((256, 256), Image.LANCZOS).save("assets/icon.png")
gambar.resize((256, 256), Image.LANCZOS).save("assets/icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
