// MIOpen's FFT convolution kernels (`conv_fft.cuh`) for 27x27 images, backward data, cgemm choice 0.
#define CFF_IMG_SZ_27_27 1
#define CFF_IMG_H 27
#define CFF_IMG_W 27
#define CFF_CGEMM_CHOICE_0 1
#define CFF_BACKWARD 1
#include "conv_fft_prelude.cuh"
#include "conv_fft.cuh"
