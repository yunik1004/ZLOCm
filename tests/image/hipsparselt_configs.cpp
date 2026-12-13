// hipSPARSELt's algorithm configurations for a set of problems: for each, one line with the problem and the status
// of hipsparseLtMatmulAlgSelectionInit, the CONFIG_MAX_ID it gives and the statuses of setting the first, the last
// and one past the last configuration id. Run on zlocm's libhipsparselt and on the image's (ZLOCM_KEEP), the lines
// must be the same (tests/integration/image.rs, hipsparselt_configs).
#include <hipsparselt/hipsparselt.h>
#include <cstdio>

struct Types {
    const char* name;
    hipDataType ab, cd;
    hipsparseLtComputetype_t compute;
};

int main() {
    hipsparseLtHandle_t handle;
    if (hipsparseLtInit(&handle) != HIPSPARSE_STATUS_SUCCESS) {
        printf("init failed\n");
        return 1;
    }
    const Types types[] = {
        {"f16", HIP_R_16F, HIP_R_16F, HIPSPARSELT_COMPUTE_32F},
        {"bf16", HIP_R_16BF, HIP_R_16BF, HIPSPARSELT_COMPUTE_32F},
        {"i8", HIP_R_8I, HIP_R_8I, HIPSPARSELT_COMPUTE_32I},
        {"i8-f16", HIP_R_8I, HIP_R_16F, HIPSPARSELT_COMPUTE_32I},
        {"i8-bf16", HIP_R_8I, HIP_R_16BF, HIPSPARSELT_COMPUTE_32I},
        {"e4m3", HIP_R_8F_E4M3, HIP_R_32F, HIPSPARSELT_COMPUTE_32F},
        {"e5m2", HIP_R_8F_E5M2, HIP_R_32F, HIPSPARSELT_COMPUTE_32F},
    };
    const int sizes[][3] = {{64, 64, 64}, {128, 256, 512}, {96, 32, 160}, {1024, 1024, 1024}, {4096, 4096, 4096},
                            {16, 8192, 2048}, {8192, 16, 4096}, {1536, 768, 3072}, {17664, 768, 3072}};
    const hipsparseOperation_t ops[] = {HIPSPARSE_OPERATION_NON_TRANSPOSE, HIPSPARSE_OPERATION_TRANSPOSE};
    for (const Types& t : types)
        for (int sparse_b = 0; sparse_b < 2; ++sparse_b)
            for (int order = 0; order < 2; ++order)
                for (hipsparseOperation_t op_a : ops)
                    for (hipsparseOperation_t op_b : ops)
                        for (const auto& s : sizes) {
                            const int m = s[0], n = s[1], k = s[2];
                            const hipsparseOrder_t ord = order ? HIPSPARSE_ORDER_ROW : HIPSPARSE_ORDER_COL;
                            const bool ta = op_a == HIPSPARSE_OPERATION_TRANSPOSE;
                            const bool tb = op_b == HIPSPARSE_OPERATION_TRANSPOSE;
                            // Stored shapes: A m x k (k x m transposed), B k x n (n x k), C and D m x n.
                            const int ar = ta ? k : m, ac = ta ? m : k, br = tb ? n : k, bc = tb ? k : n;
                            auto ld = [&](int r, int c) { return order ? c : r; };
                            hipsparseLtMatDescriptor_t a, b, c;
                            hipsparseStatus_t sa, sb, sc;
                            if (sparse_b) {
                                sa = hipsparseLtDenseDescriptorInit(&handle, &a, ar, ac, ld(ar, ac), 16, t.ab, ord);
                                sb = hipsparseLtStructuredDescriptorInit(&handle, &b, br, bc, ld(br, bc), 16, t.ab,
                                                                         ord, HIPSPARSELT_SPARSITY_50_PERCENT);
                            } else {
                                sa = hipsparseLtStructuredDescriptorInit(&handle, &a, ar, ac, ld(ar, ac), 16, t.ab,
                                                                         ord, HIPSPARSELT_SPARSITY_50_PERCENT);
                                sb = hipsparseLtDenseDescriptorInit(&handle, &b, br, bc, ld(br, bc), 16, t.ab, ord);
                            }
                            sc = hipsparseLtDenseDescriptorInit(&handle, &c, m, n, ld(m, n), 16, t.cd, ord);
                            printf("%s sparse-%c %s %c%c %dx%dx%d:", t.name, sparse_b ? 'B' : 'A',
                                   order ? "row" : "col", ta ? 'T' : 'N', tb ? 'T' : 'N', m, n, k);
                            if (sa || sb || sc) {
                                printf(" descriptors %d %d %d\n", sa, sb, sc);
                            } else {
                                hipsparseLtMatmulDescriptor_t mm;
                                hipsparseStatus_t sm = hipsparseLtMatmulDescriptorInit(&handle, &mm, op_a, op_b, &a,
                                                                                       &b, &c, &c, t.compute);
                                if (sm) {
                                    printf(" matmul %d\n", sm);
                                } else {
                                    hipsparseLtMatmulAlgSelection_t sel;
                                    hipsparseStatus_t ss = hipsparseLtMatmulAlgSelectionInit(
                                        &handle, &sel, &mm, HIPSPARSELT_MATMUL_ALG_DEFAULT);
                                    int max_id = -1;
                                    if (!ss)
                                        ss = hipsparseLtMatmulAlgGetAttribute(&handle, &sel,
                                                                              HIPSPARSELT_MATMUL_ALG_CONFIG_MAX_ID,
                                                                              &max_id, sizeof max_id);
                                    printf(" selection %d max_id %d", ss, max_id);
                                    if (!ss) {
                                        for (int id : {0, max_id - 1, max_id}) {
                                            hipsparseStatus_t st = hipsparseLtMatmulAlgSetAttribute(
                                                &handle, &sel, HIPSPARSELT_MATMUL_ALG_CONFIG_ID, &id, sizeof id);
                                            printf(" set %d:%d", id, st);
                                        }
                                    }
                                    printf("\n");
                                }
                            }
                            if (!sa) hipsparseLtMatDescriptorDestroy(&a);
                            if (!sb) hipsparseLtMatDescriptorDestroy(&b);
                            if (!sc) hipsparseLtMatDescriptorDestroy(&c);
                        }
    hipsparseLtDestroy(&handle);
    return 0;
}
