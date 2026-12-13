//! Drop-in `libhipsparselt.so.0` over NVIDIA's cuSPARSELt. Every C function the real library exports is defined here
//! with its exact signature (from the hipSPARSELt header, `sparse_entry_points!`), calling `hipsparselt`.
//!
//! hipSPARSELt's opaque structures (11024 bytes) hold cuSPARSELt's (512 bytes) at their start, as hipSPARSELt's own
//! NVIDIA backend keeps them, so most functions convert their enums and call cuSPARSELt. hipSPARSELt's matrix
//! descriptors also record their layout after that, and its matmul descriptors and plans the activation: cuSPARSELt
//! has ReLU and GELU, and zlocm applies the others hipSPARSELt has (abs, leaky ReLU, sigmoid, tanh) to D after
//! cuSPARSELt computed it (`kernels/sparselt.cu`).
//!
//! A compressed structured matrix is rocSPARSELt's (its values, then a metadata byte per 8 elements of a row), of
//! rocSPARSELt's size, made by `compress_*` of `kernels/sparselt.cu`. A matmul makes it dense again in its
//! workspace, compresses that with cuSPARSELt there, and multiplies cuSPARSELt's; the workspace a plan reports holds
//! both, and the product's own buffers. The matrix types and computations are rocSPARSELt's: f32 and int32
//! computation, the type combinations of its `valid_matmul_datatypes`.

mod entry;
pub mod hipsparselt;

use zlocm_sparse_sys::*;

zlocm_hip_macros::sparse_entry_points!(
    hipsparselt,
    "zlocm-sparse-sys/src/sparse.rs",
    "zlocm-sparselt/exports-hipsparselt.txt",
    [
        hipsparseLtDenseDescriptorInit,
        hipsparseLtDestroy,
        hipsparseLtGetArchName,
        hipsparseLtGetGitRevision,
        hipsparseLtGetProperty,
        hipsparseLtGetVersion,
        hipsparseLtInit,
        hipsparseLtInitialize,
        hipsparseLtMatDescGetAttribute,
        hipsparseLtMatDescSetAttribute,
        hipsparseLtMatDescriptorDestroy,
        hipsparseLtMatmul,
        hipsparseLtMatmulAlgGetAttribute,
        hipsparseLtMatmulAlgSelectionInit,
        hipsparseLtMatmulAlgSetAttribute,
        hipsparseLtMatmulDescGetAttribute,
        hipsparseLtMatmulDescSetAttribute,
        hipsparseLtMatmulDescriptorInit,
        hipsparseLtMatmulGetWorkspace,
        hipsparseLtMatmulPlanDestroy,
        hipsparseLtMatmulPlanInit,
        hipsparseLtMatmulSearch,
        hipsparseLtSpMMACompress,
        hipsparseLtSpMMACompress2,
        hipsparseLtSpMMACompressedSize,
        hipsparseLtSpMMACompressedSize2,
        hipsparseLtSpMMAPrune,
        hipsparseLtSpMMAPrune2,
        hipsparseLtSpMMAPruneCheck,
        hipsparseLtSpMMAPruneCheck2,
        hipsparseLtStructuredDescriptorInit,
    ],
    [
        "hipsparselt_abort",
        "_Z33string_to_hipsparselt_computetypeRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
        "_Z37hipsparselt_activation_type_to_string27hipsparselt_activation_type",
        "_Z37string_to_hipsparselt_activation_typeRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
        "_ZGVZN28hipsparselt_internal_ostream10worker_mapEvE21file_id_to_worker_map",
        "_ZGVZN28hipsparselt_internal_ostream4cerrEvE6t_cerr",
        "_ZGVZN28hipsparselt_internal_ostream4coutEvE6t_cout",
        "_ZN28hipsparselt_internal_ostream10get_workerEi",
        "_ZN28hipsparselt_internal_ostream13clear_workersEv",
        "_ZN28hipsparselt_internal_ostream5flushEv",
        "_ZN28hipsparselt_internal_ostream6worker15thread_functionEv",
        "_ZN28hipsparselt_internal_ostream6worker4sendENSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE",
        "_ZN28hipsparselt_internal_ostream6workerC1Ei",
        "_ZN28hipsparselt_internal_ostream6workerC2Ei",
        "_ZN28hipsparselt_internal_ostream6workerD1Ev",
        "_ZN28hipsparselt_internal_ostream6workerD2Ev",
        "_ZN28hipsparselt_internal_ostream7yaml_onERSo",
        "_ZN28hipsparselt_internal_ostream8yaml_offERSo",
        "_ZN28hipsparselt_internal_ostreamC1EPKc",
        "_ZN28hipsparselt_internal_ostreamC1Ei",
        "_ZN28hipsparselt_internal_ostreamC2EPKc",
        "_ZN28hipsparselt_internal_ostreamC2Ei",
        "_ZN28hipsparselt_internal_ostreamD0Ev",
        "_ZN28hipsparselt_internal_ostreamD1Ev",
        "_ZN28hipsparselt_internal_ostreamD2Ev",
        "_ZNSt11_Deque_baseIN28hipsparselt_internal_ostream6worker6task_tESaIS2_EE17_M_initialize_mapEm",
        "_ZNSt5dequeIN28hipsparselt_internal_ostream6worker6task_tESaIS2_EE16_M_push_back_auxIJS2_EEEvDpOT_",
        "_ZNSt5dequeIN28hipsparselt_internal_ostream6worker6task_tESaIS2_EE17_M_reallocate_mapEmb",
        "_ZNSt5dequeIN28hipsparselt_internal_ostream6worker6task_tESaIS2_EE19_M_destroy_data_auxESt15_Deque_iteratorIS2_RS2_PS2_ES8_",
        "_ZNSt8_Rb_treeIN28hipsparselt_internal_ostream9file_id_tESt4pairIKS1_St10shared_ptrINS0_6workerEEESt10_Select1stIS7_ENS0_12file_id_lessESaIS7_EE22_M_emplace_hint_uniqueIJRS1_DnEEESt17_Rb_tree_iteratorIS7_ESt23_Rb_tree_const_iteratorIS7_EDpOT_",
        "_ZNSt8_Rb_treeIN28hipsparselt_internal_ostream9file_id_tESt4pairIKS1_St10shared_ptrINS0_6workerEEESt10_Select1stIS7_ENS0_12file_id_lessESaIS7_EE29_M_get_insert_hint_unique_posESt23_Rb_tree_const_iteratorIS7_ERS3_",
        "_ZNSt8_Rb_treeIN28hipsparselt_internal_ostream9file_id_tESt4pairIKS1_St10shared_ptrINS0_6workerEEESt10_Select1stIS7_ENS0_12file_id_lessESaIS7_EE8_M_eraseEPSt13_Rb_tree_nodeIS7_E",
        "_ZTI28hipsparselt_internal_ostream",
        "_ZTISt23_Sp_counted_ptr_inplaceIN28hipsparselt_internal_ostream6workerESaIvELN9__gnu_cxx12_Lock_policyE2EE",
        "_ZTS28hipsparselt_internal_ostream",
        "_ZTSSt23_Sp_counted_ptr_inplaceIN28hipsparselt_internal_ostream6workerESaIvELN9__gnu_cxx12_Lock_policyE2EE",
        "_ZTV28hipsparselt_internal_ostream",
        "_ZTVSt23_Sp_counted_ptr_inplaceIN28hipsparselt_internal_ostream6workerESaIvELN9__gnu_cxx12_Lock_policyE2EE",
        "_ZZN28hipsparselt_internal_ostream10worker_mapEvE21file_id_to_worker_map",
        "_ZZN28hipsparselt_internal_ostream16worker_map_mutexEvE9map_mutex",
        "_ZZN28hipsparselt_internal_ostream4cerrEvE6t_cerr",
        "_ZZN28hipsparselt_internal_ostream4coutEvE6t_cout",
    ]
);

// hipsparselt_abort and the C++ exports are csrc/hipsparselt_ostream.cpp's.
