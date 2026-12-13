// MIOpen's FFT convolution kernels (`conv_fft.cuh`) for 14x14 images, backward data, cgemm choice 2.
#define CFF_IMG_SZ_14_14 1
#define CFF_IMG_H 14
#define CFF_IMG_W 14
#define CFF_CGEMM_CHOICE_2 1
#define CFF_BACKWARD 1
#include "conv_fft_prelude.cuh"
#include "conv_fft.cuh"
