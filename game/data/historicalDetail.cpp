// Offline authoring for the historical scan library. Supply ORIGINAL 750px
// enlargements from historicalHD.mjs and a separate output directory.
// clang++ -O3 -std=c++17 historicalDetail.cpp $(pkg-config --cflags --libs libwebp libpng) -o detail
// ./detail originals pack sheet.lst sheet.png
// ./detail originals detail sheet.lst restored-sheet.png output
// ./detail originals portrait 12061 restored-card.png output anarch
// Sheet rows are "code left top right bottom type" in 300 x 419 scan coordinates.
#include <png.h>
#include <webp/decode.h>
#include <webp/encode.h>
#include <vector>
#include <fstream>
#include <iostream>
#include <cmath>
#include <algorithm>
#include <cassert>
#include <string>

using namespace std;
typedef float RGB __attribute__((ext_vector_type(3)));
static float size2(RGB p) { return p.x * p.x + p.y * p.y + p.z * p.z; }
static float luma(RGB p) { return .25f * p.x + .55f * p.y + .20f * p.z; }
static float unit(float f) { return clamp(f, 0.f, 1.f); }

struct Map {
  int w, h;
  vector<RGB> pixels;
  Map(int w, int h) : w(w), h(h), pixels(w * h) {}
  RGB &at(int x, int y) { return pixels[clamp(y, 0, h - 1) * w + clamp(x, 0, w - 1)]; }
  RGB get(float x, float y) {
    int i = floor(x), j = floor(y);
    float a = x - i, b = y - j;
    return (at(i, j) * (1 - a) + at(i + 1, j) * a) * (1 - b) +
           (at(i, j + 1) * (1 - a) + at(i + 1, j + 1) * a) * b;
  }
  Map half() {
    Map out((w + 1) / 2, (h + 1) / 2);
    for (int j = 0; j < out.h; j++)
      for (int i = 0; i < out.w; i++)
        out.at(i, j) = get(2 * i + .5f, 2 * j + .5f);
    return out;
  }
  Map blur(int radius) {
    Map tmp(w, h), out(w, h);
    for (int j = 0; j < h; j++) {
      RGB t = {};
      for (int i = -radius; i <= radius; i++)
        t += at(i, j);
      for (int i = 0; i < w; i++) {
        tmp.at(i, j) = t / float(2 * radius + 1);
        t += at(i + radius + 1, j) - at(i - radius, j);
      }
    }
    for (int i = 0; i < w; i++) {
      RGB t = {};
      for (int j = -radius; j <= radius; j++)
        t += tmp.at(i, j);
      for (int j = 0; j < h; j++) {
        out.at(i, j) = t / float(2 * radius + 1);
        t += tmp.at(i, j + radius + 1) - tmp.at(i, j - radius);
      }
    }
    return out;
  }
};
Map unpack(unsigned char *data, int w, int h) {
  Map a(w, h);
  for (auto &p : a.pixels) {
    p = RGB{float(data[0]), float(data[1]), float(data[2])};
    data += 3;
  }
  return a;
}
string sourceDirectory;
Map source(string code) {
  ifstream f(sourceDirectory + "/" + code + ".webp", ios::binary);
  vector<unsigned char> bytes(istreambuf_iterator<char>(f), {});
  int w, h;
  auto b = WebPDecodeRGB(bytes.data(), bytes.size(), &w, &h);
  assert(b && w == 750 && h == 1050);
  Map a = unpack(b, w, h);
  WebPFree(b);
  return a;
}
Map generated(string path, int w, int h) {
  png_image img = {};
  img.version = PNG_IMAGE_VERSION;
  if (!png_image_begin_read_from_file(&img, path.c_str()) || img.width < 720 || img.height < 720)
    abort();
  img.format = PNG_FORMAT_RGB;
  vector<unsigned char> data(PNG_IMAGE_SIZE(img));
  if (!png_image_finish_read(&img, nullptr, data.data(), 0, nullptr))
    abort();
  Map raw = unpack(data.data(), img.width, img.height), out(w, h);
  png_image_free(&img);
  for (int j = 0; j < h; j++)
    for (int i = 0; i < w; i++)
      out.at(i, j) = raw.get((i + .5f) * raw.w / w - .5f, (j + .5f) * raw.h / h - .5f);
  return out;
}
// Register small translations at successive resolutions. Subtract the local
// color shift before comparing edges, with regularization for ambiguous patches.
Map registerDetail(Map a, Map b, int level = 0) {
  const int step = 6;
  Map field((a.w + step - 1) / step, (a.h + step - 1) / step);
  Map prior = level < 3 ? registerDetail(a.half(), b.half(), level + 1) : Map(1, 1);
  Map am = a.blur(4), bm = b.blur(4);
  for (int k = 0; k < a.w * a.h; k++) {
    a.pixels[k] -= .66f * am.pixels[k];
    b.pixels[k] -= .66f * bm.pixels[k];
  }
  for (int j = 0; j < field.h; j++)
    for (int i = 0; i < field.w; i++) {
      RGB seed = prior.get(i * .5f, j * .5f) * 2.f;
      float best = 1e10;
      int radius = level == 3 ? 7 : 3;
      for (int dy = -radius; dy <= radius; dy++)
        for (int dx = -radius; dx <= radius; dx++) {
          int u = round(seed.x) + dx, v = round(seed.y) + dy;
          float cost = 0;
          for (int y = j * step - 6; y <= j * step + 6; y += 2)
            for (int x = i * step - 6; x <= i * step + 6; x += 2) {
              RGB d = a.at(x, y) - b.at(x + u, y + v);
              cost += min(size2(d), 16000.f);
            }
          cost /= 49;
          float loss = cost + (level == 3 ? 14 : 75) * (pow(u - seed.x, 2) + pow(v - seed.y, 2));
          if (loss < best) {
            best = loss;
            field.at(i, j) = {float(u), float(v), sqrt(cost / 3.f)};
          }
        }
    }
  Map smooth = field.blur(1);
  for (int k = 0; k < field.w * field.h; k++)
    field.pixels[k] = .5f * (smooth.pixels[k] + field.pixels[k]);
  return field;
}
// Only early prints need a shift. Weight it by the emblem's chroma so
// skin, the silver halo and neutrals retain their original grading.
RGB ink(RGB p, string_view faction, float x, float y) {
  if (x < 42 || y > 265)
    return {};
  if (faction == "anarch") {
    float w = unit((p.x - p.y - 80.f) / 27.f) * unit((p.x - p.z - 116.f) / 33.f);
    return RGB{-17, -5, 4} * w;
  }
  if (faction == "criminal") {
    float w = unit((p.z - p.x - 52.f) / 42.f) * unit((p.z - p.y - 23.f) / 26.f);
    return RGB{0, -12, -21} * w;
  }
  if (faction == "shaper") {
    float w = unit((p.y - p.x - 18.f) / 39.f) * unit((p.y - p.z - 39.f) / 40.f);
    return RGB{-4, -8, 1} * w;
  }
  return {};
}
float inset(string_view type, float x, float y) {
  if (type == "ice" || type == "identity" || type == "portrait")
    return 1;
  if (type == "agenda") {
    float d = pow((x - 165) / 127.f, 2) + pow((y - 113) / 118.f, 2);
    return unit((1 - d) * 9);
  }
  if (type == "program" && x < 116 && y < 53)
    return 0;
  if (type == "resource" && y > 146 + .157f * x)
    return 0;
  // All cost pips, their bevel, the memory tile and agenda counters
  // come from the supplied scan.
  return unit((hypot(x - 36, y - 41) - 39.f) / 5.f);
}
void compose(string code, Map b, string dest, int l, int t, int r, int bot, string type, string faction) {
  bool portrait = type == "portrait";
  Map scan = source(code), a(b.w, b.h);
  int dx = portrait ? 0 : round(l * 2.5f), dy = portrait ? 0 : round(t * 2.5f);
  for (int j = 0; j < b.h; j++)
    for (int i = 0; i < b.w; i++)
      a.at(i, j) = scan.at(dx + i, dy + j);
  Map flow = registerDetail(a, b);
  Map soft = a.blur(2).blur(2), glow = b.blur(2).blur(2);
  double sum = 0, n = 0, err = 0;
  bool early = portrait && code < "06052";
  for (int j = 0; j < b.h; j++)
    for (int i = 0; i < b.w; i++) {
      float x = (dx + i) / 2.5f, y = (dy + j) / 2.5f;
      float fade = unit(min({x - l, y - t, r - x, bot - y}) / 5.f) * inset(type, x, y);
      if (fade <= 0)
        continue;
      RGB p = a.at(i, j), v = flow.get(i / 6.f, j / 6.f);
      RGB q = b.get(i + v.x, j + v.y), base = soft.at(i, j), mean = glow.get(i + v.x, j + v.y);
      // Reject mismatched colors and edges. The generated palette never
      // contributes to the output. Occluded features are kept as printed.
      float conf = unit((50.f - v.z) / 36.f) * unit((155.f - sqrt(size2(mean - base))) / 110.f);
      float high = luma(q - mean), old = luma(p - base);
      conf *= unit((65.f - abs(old - high)) / 43.f);
      float added = conf * clamp(.94f * high - .45f * old, -24.f, 24.f);
      sum += conf;
      n++;
      err += abs(added);
      if (early)
        p += fade * ink(base, faction, x, y);
      scan.at(dx + i, dy + j) = p + fade * added;
    }
  vector<unsigned char> out;
  out.reserve(3 * scan.w * scan.h);
  for (auto p : scan.pixels)
    for (int k = 0; k < 3; k++)
      out.push_back(round(clamp(p[k], 0.f, 255.f)));
  uint8_t *bytes = nullptr;
  size_t count = WebPEncodeRGB(out.data(), scan.w, scan.h, 3 * scan.w, 94, &bytes);
  if (!count)
    abort();
  ofstream f(dest + "/" + code + ".webp", ios::binary);
  f.write((char *)bytes, count);
  if (!f)
    abort();
  WebPFree(bytes);
  cout << code << " " << sum / n << " " << err / n << " " << count << endl;
}
void pack(char **argv) {
  string code, type;
  int l, t, r, b;
  Map atlas(600, 600);
  ifstream list(argv[1]);
  if (!list)
    abort();
  for (int n = 0; list >> code >> l >> t >> r >> b >> type; n++) {
    if (n >= 6 || l < 0 || l >= r || r > 300 || t < 0 || t >= b || b > 419)
      abort();
    Map a = source(code);
    for (int y = 0; y < 196; y++)
      for (int x = 0; x < 296; x++) {
        float u = (l + (x + .5f) * (r - l) / 296) * 2.5f - .5f,
              v = (t + (y + .5f) * (b - t) / 196) * 2.5f - .5f;
        atlas.at(n % 2 * 300 + 2 + x, n / 2 * 200 + 2 + y) =
            .25f * (a.get(u - .55f, v - .55f) + a.get(u + .55f, v - .55f) + a.get(u - .55f, v + .55f) +
                    a.get(u + .55f, v + .55f));
      }
  }
  png_image im = {};
  im.version = PNG_IMAGE_VERSION;
  im.width = 600;
  im.height = 600;
  im.format = PNG_FORMAT_RGB;
  vector<unsigned char> bytes;
  for (auto c : atlas.pixels)
    for (int k = 0; k < 3; k++)
      bytes.push_back(round(c[k]));
  if (!png_image_write_to_file(&im, argv[2], 0, bytes.data(), 0, nullptr))
    abort();
}

int main(int argc, char **argv) {
  if (argc < 4)
    return 1;
  sourceDirectory = argv[1];
  string mode = argv[2];
  argv += 2;
  argc -= 2;
  if (mode == "pack" && argc == 3) {
    pack(argv);
    return 0;
  }
  if (mode == "portrait" && argc == 5) {
    compose(argv[1], generated(argv[2], 750, 1050), argv[3], 0, 55, 271, 291, "portrait", argv[4]);
    return 0;
  }
  if (mode != "detail" || argc != 4)
    return 1;
  Map tex = generated(argv[2], 1500, 1500);
  string code, type;
  int l, t, r, b;
  ifstream list(argv[1]);
  if (!list)
    abort();
  for (int n = 0; list >> code >> l >> t >> r >> b >> type; n++) {
    if (n >= 6 || l < 0 || l >= r || r > 300 || t < 0 || t >= b || b > 419)
      abort();
    Map detail(int((r - l) * 2.5f), int((b - t) * 2.5f));
    for (int j = 0; j < detail.h; j++)
      for (int i = 0; i < detail.w; i++) {
        float x = (n % 2) * 750 + 5 + (i + .5f) * 740 / detail.w - .5f;
        float y = (n / 2) * 500 + 5 + (j + .5f) * 490 / detail.h - .5f;
        detail.at(i, j) = tex.get(x, y);
      }
    compose(code, detail, argv[3], l, t, r, b, type, "");
  }
}
