// MIOpen's FFT convolution kernels (`conv_fft.cuh`) for 7x7 images, backward data, cgemm choice 0.
#define CFF_IMG_SZ_7_7 1
#define CFF_IMG_H 7
#define CFF_IMG_W 7
#define CFF_CGEMM_CHOICE_0 1
#define CFF_BACKWARD 1
#include "conv_fft_prelude.cuh"
#include "conv_fft.cuh"
