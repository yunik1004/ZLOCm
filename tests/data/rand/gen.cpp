// Reference-output generator for rocRAND host generators.
// Links the real librocrand of ROCm 7.2.4 and runs its host-blocking
// generators (rocrand_create_generator_host_blocking) on the CPU, with
// hipstub.c LD_PRELOADed in place of the HIP runtime (no GPU involved).
// Writes <type>.txt and tables.txt into the directory given as argv[1].
// Run via gen.sh. Line format: NAME STATUS V0 V1 ... (raw bits, lowercase hex);
// the big_* lines give one value, the 64-bit FNV-1a hash of the output's bytes.
#include <rocrand/rocrand.h>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

static FILE* out;

static void* buf(size_t bytes) {
  size_t n = (bytes + 255) / 256 * 256 + 256;
  void* p = aligned_alloc(256, n);
  memset(p, 0, n);
  return p;
}

template <class T>
static void emit(const char* name, rocrand_status st, const T* v, size_t n) {
  fprintf(out, "%s %d", name, (int)st);
  if (st == ROCRAND_STATUS_SUCCESS)
    for (size_t i = 0; i < n; i++) {
      uint64_t x = 0;
      memcpy(&x, v + i, sizeof(T));
      fprintf(out, " %0*llx", (int)(2 * sizeof(T)), (unsigned long long)x);
    }
  fprintf(out, "\n");
}

static uint64_t fnv1a(const void* p, size_t bytes) {
  uint64_t h = 0xcbf29ce484222325ULL;
  for (size_t i = 0; i < bytes; i++) h = (h ^ ((const unsigned char*)p)[i]) * 0x100000001b3ULL;
  return h;
}

static void emit_hash(const char* name, rocrand_status st, const void* p, size_t bytes) {
  uint64_t h = fnv1a(p, bytes);
  emit(name, st, &h, 1);
}

static half hbits(uint16_t b) { half h; memcpy(&h, &b, 2); return h; }

static rocrand_generator mk(rocrand_rng_type t) {
  rocrand_generator g = nullptr;
  rocrand_status st = rocrand_create_generator_host_blocking(&g, t);
  if (st != ROCRAND_STATUS_SUCCESS) { fprintf(stderr, "create %d failed: %d\n", (int)t, (int)st); exit(1); }
  return g;
}

// Shared sequence for pseudo (n1 = 301) and quasi (n1 = 300) generators.
static void common(rocrand_generator g, size_t n0, size_t n1, bool pseudo) {
  { auto* p = (unsigned int*)buf(4 * n0); emit("u32_a", rocrand_generate(g, p, n0), p, n0); free(p); }
  { auto* p = (unsigned int*)buf(4 * n0); emit("u32_b", rocrand_generate(g, p, n0), p, n0); free(p); }
  { auto* p = (unsigned char*)buf(n1); emit("u8", rocrand_generate_char(g, p, n1), p, n1); free(p); }
  { auto* p = (unsigned short*)buf(2 * n1); emit("u16", rocrand_generate_short(g, p, n1), p, n1); free(p); }
  { auto* p = (unsigned long long*)buf(8 * n0); emit("u64", rocrand_generate_long_long(g, p, n0), p, n0); free(p); }
  { auto* p = (float*)buf(4 * n1); emit("f32", rocrand_generate_uniform(g, p, n1), p, n1); free(p); }
  { auto* p = (double*)buf(8 * n1); emit("f64", rocrand_generate_uniform_double(g, p, n1), p, n1); free(p); }
  { auto* p = (uint16_t*)buf(2 * n1); emit("f16", rocrand_generate_uniform_half(g, (half*)p, n1), p, n1); free(p); }
  { auto* p = (float*)buf(4 * n1); emit("normal_f32", rocrand_generate_normal(g, p, n1, 0.5f, 2.0f), p, n1); free(p); }
  { auto* p = (double*)buf(8 * n1); emit("normal_f64", rocrand_generate_normal_double(g, p, n1, 0.5, 2.0), p, n1); free(p); }
  { auto* p = (uint16_t*)buf(2 * n1); emit("normal_f16", rocrand_generate_normal_half(g, (half*)p, n1, hbits(0x3800), hbits(0x4000)), p, n1); free(p); }
  { auto* p = (float*)buf(4 * n1); emit("lognormal_f32", rocrand_generate_log_normal(g, p, n1, 0.25f, 0.5f), p, n1); free(p); }
  { auto* p = (double*)buf(8 * n1); emit("lognormal_f64", rocrand_generate_log_normal_double(g, p, n1, 0.25, 0.5), p, n1); free(p); }
  { auto* p = (uint16_t*)buf(2 * n1); emit("lognormal_f16", rocrand_generate_log_normal_half(g, (half*)p, n1, hbits(0x3400), hbits(0x3800)), p, n1); free(p); }
  { auto* p = (unsigned int*)buf(4 * n1); emit("poisson_small", rocrand_generate_poisson(g, p, n1, 3.5), p, n1); free(p); }
  { auto* p = (unsigned int*)buf(4 * n1); emit("poisson_huge", rocrand_generate_poisson(g, p, n1, 5000.0), p, n1); free(p); }
  if (!pseudo) return;
  { auto* b = (unsigned char*)buf(n1 + 1); emit("u8_off1", rocrand_generate_char(g, b + 1, n1), b + 1, n1); free(b); }
  { auto* b = (float*)buf(4 * (n1 + 1)); emit("normal_f32_off1", rocrand_generate_normal(g, b + 1, n1, 0.0f, 1.0f), b + 1, n1); free(b); }
  { auto* b = (unsigned short*)buf(2 * (n1 + 1)); emit("u16_off1", rocrand_generate_short(g, b + 1, n1), b + 1, n1); free(b); }
}

static void pseudo(const std::string& dir, const char* name, rocrand_rng_type t) {
  out = fopen((dir + "/" + name + ".txt").c_str(), "w");
  const size_t n = 300;
  rocrand_generator g = mk(t);
  rocrand_set_seed(g, 0x0123456789abcdefULL);
  common(g, 300, 301, true);
  rocrand_destroy_generator(g);
  auto* p = (unsigned int*)buf(4 * n);
  g = mk(t);
  emit("default_u32", rocrand_generate(g, p, n), p, n);
  rocrand_destroy_generator(g);
  g = mk(t);
  rocrand_set_seed(g, 42);
  rocrand_set_offset(g, 12345);
  emit("offset_u32", rocrand_generate(g, p, n), p, n);
  rocrand_destroy_generator(g);
  g = mk(t);
  rocrand_set_seed(g, 42);
  rocrand_set_offset(g, 1000000007ULL);
  emit("offset_big_u32", rocrand_generate(g, p, n), p, n);
  rocrand_destroy_generator(g);
  // Outputs past every engine's first numbers (and MT19937's whole state), then small ones after them.
  g = mk(t);
  rocrand_set_seed(g, 7);
  {
    const size_t nb = 5300001;
    auto* q = (unsigned int*)buf(4 * nb);
    emit_hash("big_u32", rocrand_generate(g, q, nb), q, 4 * nb);
    emit("after_big_u32", rocrand_generate(g, p, n), p, n);
    auto* d = (double*)q;
    emit_hash("big_f64", rocrand_generate_uniform_double(g, d, nb / 2), d, 8 * (nb / 2));
    auto* c = (unsigned char*)p;
    emit("after_big_u8", rocrand_generate_char(g, c + 1, n), c + 1, n);
    free(q);
  }
  rocrand_destroy_generator(g);
  g = mk(t);
  uint4 s = {11, 22, 33, 44};
  rocrand_status st = rocrand_set_seed_uint4(g, s);
  if (t == ROCRAND_RNG_PSEUDO_LFSR113) {
    if (st == ROCRAND_STATUS_SUCCESS) st = rocrand_generate(g, p, n);
    emit("uint4_u32", st, p, n);
  } else {
    fprintf(out, "uint4_u32 %d\n", (int)st);
  }
  rocrand_destroy_generator(g);
  free(p);
  fclose(out);
}

static void quasi(const std::string& dir, const char* name, rocrand_rng_type t) {
  out = fopen((dir + "/" + name + ".txt").c_str(), "w");
  const size_t n = 300;
  rocrand_generator g = mk(t);
  rocrand_set_quasi_random_generator_dimensions(g, 3);
  common(g, n, n, false);
  rocrand_destroy_generator(g);
  auto* p = (unsigned int*)buf(4 * n);
  g = mk(t);
  rocrand_set_quasi_random_generator_dimensions(g, 3);
  rocrand_set_offset(g, 5);
  emit("offset_u32", rocrand_generate(g, p, n), p, n);
  rocrand_destroy_generator(g);
  free(p);
  // Several strides of the grid on 7 dimensions.
  g = mk(t);
  rocrand_set_quasi_random_generator_dimensions(g, 7);
  {
    const size_t nb = 7 * 600001;
    auto* q = (unsigned int*)buf(4 * nb);
    emit_hash("big_u32", rocrand_generate(g, q, nb), q, 4 * nb);
    auto* c = (unsigned char*)q;
    emit_hash("big_u8_off1", rocrand_generate_char(g, c + 1, nb), c + 1, nb);
    free(q);
  }
  rocrand_destroy_generator(g);
  fclose(out);
}

template <class T>
static void ht(const char* name, const T* v, size_t total) {
  std::string h = std::string(name) + "_head", tl = std::string(name) + "_tail";
  for (int k = 0; k < 2; k++) {
    const T* s = k ? v + total - 4 : v;
    fprintf(out, "%s", (k ? tl : h).c_str());
    for (int i = 0; i < 4; i++) fprintf(out, " %0*llx", (int)(2 * sizeof(T)), (unsigned long long)s[i]);
    fprintf(out, "\n");
  }
}

static void tables(const std::string& dir) {
  out = fopen((dir + "/tables.txt").c_str(), "w");
  const unsigned int* c32 = nullptr; const unsigned long long* c64 = nullptr;
  if (rocrand_get_scramble_constants32(&c32) || rocrand_get_scramble_constants64(&c64)) exit(2);
  ht("c32", c32, 20000);
  ht("c64", c64, 20000);
  const unsigned int* v32 = nullptr; const unsigned long long* v64 = nullptr;
  if (rocrand_get_direction_vectors32(&v32, ROCRAND_SCRAMBLED_DIRECTION_VECTORS_32_JOEKUO6)) exit(3);
  ht("sdv32", v32, 20000 * 32);
  if (rocrand_get_direction_vectors64(&v64, ROCRAND_SCRAMBLED_DIRECTION_VECTORS_64_JOEKUO6)) exit(3);
  ht("sdv64", v64, 20000 * 64);
  if (rocrand_get_direction_vectors32(&v32, ROCRAND_DIRECTION_VECTORS_32_JOEKUO6)) exit(3);
  ht("dv32", v32, 20000 * 32);
  if (rocrand_get_direction_vectors64(&v64, ROCRAND_DIRECTION_VECTORS_64_JOEKUO6)) exit(3);
  ht("dv64", v64, 20000 * 64);
  fclose(out);
}

int main(int argc, char** argv) {
  std::string dir = argc > 1 ? argv[1] : ".";
  pseudo(dir, "xorwow", ROCRAND_RNG_PSEUDO_XORWOW);
  pseudo(dir, "mrg32k3a", ROCRAND_RNG_PSEUDO_MRG32K3A);
  pseudo(dir, "philox4x32_10", ROCRAND_RNG_PSEUDO_PHILOX4_32_10);
  pseudo(dir, "mtgp32", ROCRAND_RNG_PSEUDO_MTGP32);
  pseudo(dir, "mt19937", ROCRAND_RNG_PSEUDO_MT19937);
  pseudo(dir, "mrg31k3p", ROCRAND_RNG_PSEUDO_MRG31K3P);
  pseudo(dir, "lfsr113", ROCRAND_RNG_PSEUDO_LFSR113);
  pseudo(dir, "threefry2x32_20", ROCRAND_RNG_PSEUDO_THREEFRY2_32_20);
  pseudo(dir, "threefry2x64_20", ROCRAND_RNG_PSEUDO_THREEFRY2_64_20);
  pseudo(dir, "threefry4x32_20", ROCRAND_RNG_PSEUDO_THREEFRY4_32_20);
  pseudo(dir, "threefry4x64_20", ROCRAND_RNG_PSEUDO_THREEFRY4_64_20);
  quasi(dir, "sobol32", ROCRAND_RNG_QUASI_SOBOL32);
  quasi(dir, "scrambled_sobol32", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL32);
  quasi(dir, "sobol64", ROCRAND_RNG_QUASI_SOBOL64);
  quasi(dir, "scrambled_sobol64", ROCRAND_RNG_QUASI_SCRAMBLED_SOBOL64);
  tables(dir);
  return 0;
}
