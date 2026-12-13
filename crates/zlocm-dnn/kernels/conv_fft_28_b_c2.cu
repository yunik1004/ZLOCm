// MIOpen's FFT convolution kernels (`conv_fft.cuh`) for 28x28 images, backward data, cgemm choice 2.
#define CFF_IMG_SZ_28_28 1
#define CFF_IMG_H 28
#define CFF_IMG_W 28
#define CFF_CGEMM_CHOICE_2 1
#define CFF_BACKWARD 1
#include "conv_fft_prelude.cuh"
#include "conv_fft.cuh"
