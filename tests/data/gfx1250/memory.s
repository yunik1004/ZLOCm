
/data/gfx1250/memory.co:	file format elf64-amdgpu

Disassembly of section .text:

0000000000007e00 <ds_rsub_rtn_u32>:
	s_clause 0x1                                               // 000000007E00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000007E04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000007E0C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000007E14: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000007E20: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000007E24: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000007E30: BFC00000
	ds_store_b32 v3, v1                                        // 000000007E34: D8340000 00000103
	s_wait_dscnt 0x0                                           // 000000007E3C: BFC60000
	s_barrier_signal -1                                        // 000000007E40: BE804EC1
	s_barrier_wait 0xffff                                      // 000000007E44: BF94FFFF
	s_clause 0x1                                               // 000000007E48: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000007E4C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000007E58: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000007E64: BFC00000
	ds_rsub_rtn_u32 v2, v3, v1                                 // 000000007E68: D8880000 02000103
	s_wait_dscnt 0x0                                           // 000000007E70: BFC60000
	s_barrier_signal -1                                        // 000000007E74: BE804EC1
	s_barrier_wait 0xffff                                      // 000000007E78: BF94FFFF
	ds_load_b32 v3, v3                                         // 000000007E7C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000007E84: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000007E88: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000007E94: BFB00000
	s_nop 0                                                    // 000000007E98: BF800000
	s_nop 0                                                    // 000000007E9C: BF800000
	s_nop 0                                                    // 000000007EA0: BF800000
	s_nop 0                                                    // 000000007EA4: BF800000
	s_nop 0                                                    // 000000007EA8: BF800000
	s_nop 0                                                    // 000000007EAC: BF800000
	s_nop 0                                                    // 000000007EB0: BF800000
	s_nop 0                                                    // 000000007EB4: BF800000
	s_nop 0                                                    // 000000007EB8: BF800000
	s_nop 0                                                    // 000000007EBC: BF800000
	s_nop 0                                                    // 000000007EC0: BF800000
	s_nop 0                                                    // 000000007EC4: BF800000
	s_nop 0                                                    // 000000007EC8: BF800000
	s_nop 0                                                    // 000000007ECC: BF800000
	s_nop 0                                                    // 000000007ED0: BF800000
	s_nop 0                                                    // 000000007ED4: BF800000
	s_nop 0                                                    // 000000007ED8: BF800000
	s_nop 0                                                    // 000000007EDC: BF800000
	s_nop 0                                                    // 000000007EE0: BF800000
	s_nop 0                                                    // 000000007EE4: BF800000
	s_nop 0                                                    // 000000007EE8: BF800000
	s_nop 0                                                    // 000000007EEC: BF800000
	s_nop 0                                                    // 000000007EF0: BF800000
	s_nop 0                                                    // 000000007EF4: BF800000
	s_nop 0                                                    // 000000007EF8: BF800000
	s_nop 0                                                    // 000000007EFC: BF800000

0000000000007f00 <ds_rsub_u32>:
	s_clause 0x1                                               // 000000007F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000007F04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000007F0C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000007F14: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000007F20: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000007F24: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000007F30: BFC00000
	ds_store_b32 v3, v1                                        // 000000007F34: D8340000 00000103
	s_wait_dscnt 0x0                                           // 000000007F3C: BFC60000
	s_barrier_signal -1                                        // 000000007F40: BE804EC1
	s_barrier_wait 0xffff                                      // 000000007F44: BF94FFFF
	s_clause 0x1                                               // 000000007F48: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000007F4C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000007F58: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000007F64: BFC00000
	ds_rsub_u32 v3, v1                                         // 000000007F68: D8080000 00000103
	s_wait_dscnt 0x0                                           // 000000007F70: BFC60000
	s_barrier_signal -1                                        // 000000007F74: BE804EC1
	s_barrier_wait 0xffff                                      // 000000007F78: BF94FFFF
	ds_load_b32 v3, v3                                         // 000000007F7C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000007F84: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000007F88: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000007F94: BFB00000
	s_nop 0                                                    // 000000007F98: BF800000
	s_nop 0                                                    // 000000007F9C: BF800000
	s_nop 0                                                    // 000000007FA0: BF800000
	s_nop 0                                                    // 000000007FA4: BF800000
	s_nop 0                                                    // 000000007FA8: BF800000
	s_nop 0                                                    // 000000007FAC: BF800000
	s_nop 0                                                    // 000000007FB0: BF800000
	s_nop 0                                                    // 000000007FB4: BF800000
	s_nop 0                                                    // 000000007FB8: BF800000
	s_nop 0                                                    // 000000007FBC: BF800000
	s_nop 0                                                    // 000000007FC0: BF800000
	s_nop 0                                                    // 000000007FC4: BF800000
	s_nop 0                                                    // 000000007FC8: BF800000
	s_nop 0                                                    // 000000007FCC: BF800000
	s_nop 0                                                    // 000000007FD0: BF800000
	s_nop 0                                                    // 000000007FD4: BF800000
	s_nop 0                                                    // 000000007FD8: BF800000
	s_nop 0                                                    // 000000007FDC: BF800000
	s_nop 0                                                    // 000000007FE0: BF800000
	s_nop 0                                                    // 000000007FE4: BF800000
	s_nop 0                                                    // 000000007FE8: BF800000
	s_nop 0                                                    // 000000007FEC: BF800000
	s_nop 0                                                    // 000000007FF0: BF800000
	s_nop 0                                                    // 000000007FF4: BF800000
	s_nop 0                                                    // 000000007FF8: BF800000
	s_nop 0                                                    // 000000007FFC: BF800000

0000000000008000 <ds_mskor_rtn_b32>:
	s_clause 0x1                                               // 000000008000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000800C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008014: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008020: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008024: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008030: BFC00000
	ds_store_b32 v3, v1                                        // 000000008034: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000803C: BFC60000
	s_barrier_signal -1                                        // 000000008040: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008044: BF94FFFF
	s_clause 0x1                                               // 000000008048: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000804C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008058: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008064: BFC00000
	ds_mskor_rtn_b32 v2, v3, v1, v4                            // 000000008068: D8B00000 02040103
	s_wait_dscnt 0x0                                           // 000000008070: BFC60000
	s_barrier_signal -1                                        // 000000008074: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008078: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000807C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008084: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008088: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008094: BFB00000
	s_nop 0                                                    // 000000008098: BF800000
	s_nop 0                                                    // 00000000809C: BF800000
	s_nop 0                                                    // 0000000080A0: BF800000
	s_nop 0                                                    // 0000000080A4: BF800000
	s_nop 0                                                    // 0000000080A8: BF800000
	s_nop 0                                                    // 0000000080AC: BF800000
	s_nop 0                                                    // 0000000080B0: BF800000
	s_nop 0                                                    // 0000000080B4: BF800000
	s_nop 0                                                    // 0000000080B8: BF800000
	s_nop 0                                                    // 0000000080BC: BF800000
	s_nop 0                                                    // 0000000080C0: BF800000
	s_nop 0                                                    // 0000000080C4: BF800000
	s_nop 0                                                    // 0000000080C8: BF800000
	s_nop 0                                                    // 0000000080CC: BF800000
	s_nop 0                                                    // 0000000080D0: BF800000
	s_nop 0                                                    // 0000000080D4: BF800000
	s_nop 0                                                    // 0000000080D8: BF800000
	s_nop 0                                                    // 0000000080DC: BF800000
	s_nop 0                                                    // 0000000080E0: BF800000
	s_nop 0                                                    // 0000000080E4: BF800000
	s_nop 0                                                    // 0000000080E8: BF800000
	s_nop 0                                                    // 0000000080EC: BF800000
	s_nop 0                                                    // 0000000080F0: BF800000
	s_nop 0                                                    // 0000000080F4: BF800000
	s_nop 0                                                    // 0000000080F8: BF800000
	s_nop 0                                                    // 0000000080FC: BF800000

0000000000008100 <ds_mskor_b32>:
	s_clause 0x1                                               // 000000008100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000810C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008114: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008120: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008124: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008130: BFC00000
	ds_store_b32 v3, v1                                        // 000000008134: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000813C: BFC60000
	s_barrier_signal -1                                        // 000000008140: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008144: BF94FFFF
	s_clause 0x1                                               // 000000008148: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000814C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008158: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008164: BFC00000
	ds_mskor_b32 v3, v1, v4                                    // 000000008168: D8300000 00040103
	s_wait_dscnt 0x0                                           // 000000008170: BFC60000
	s_barrier_signal -1                                        // 000000008174: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008178: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000817C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008184: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008188: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008194: BFB00000
	s_nop 0                                                    // 000000008198: BF800000
	s_nop 0                                                    // 00000000819C: BF800000
	s_nop 0                                                    // 0000000081A0: BF800000
	s_nop 0                                                    // 0000000081A4: BF800000
	s_nop 0                                                    // 0000000081A8: BF800000
	s_nop 0                                                    // 0000000081AC: BF800000
	s_nop 0                                                    // 0000000081B0: BF800000
	s_nop 0                                                    // 0000000081B4: BF800000
	s_nop 0                                                    // 0000000081B8: BF800000
	s_nop 0                                                    // 0000000081BC: BF800000
	s_nop 0                                                    // 0000000081C0: BF800000
	s_nop 0                                                    // 0000000081C4: BF800000
	s_nop 0                                                    // 0000000081C8: BF800000
	s_nop 0                                                    // 0000000081CC: BF800000
	s_nop 0                                                    // 0000000081D0: BF800000
	s_nop 0                                                    // 0000000081D4: BF800000
	s_nop 0                                                    // 0000000081D8: BF800000
	s_nop 0                                                    // 0000000081DC: BF800000
	s_nop 0                                                    // 0000000081E0: BF800000
	s_nop 0                                                    // 0000000081E4: BF800000
	s_nop 0                                                    // 0000000081E8: BF800000
	s_nop 0                                                    // 0000000081EC: BF800000
	s_nop 0                                                    // 0000000081F0: BF800000
	s_nop 0                                                    // 0000000081F4: BF800000
	s_nop 0                                                    // 0000000081F8: BF800000
	s_nop 0                                                    // 0000000081FC: BF800000

0000000000008200 <ds_min_rtn_f32>:
	s_clause 0x1                                               // 000000008200: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008204: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000820C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008214: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008220: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008224: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008230: BFC00000
	ds_store_b32 v3, v1                                        // 000000008234: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000823C: BFC60000
	s_barrier_signal -1                                        // 000000008240: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008244: BF94FFFF
	s_clause 0x1                                               // 000000008248: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000824C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008258: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008264: BFC00000
	ds_min_num_rtn_f32 v2, v3, v1                              // 000000008268: D8C80000 02000103
	s_wait_dscnt 0x0                                           // 000000008270: BFC60000
	s_barrier_signal -1                                        // 000000008274: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008278: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000827C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008284: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008288: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008294: BFB00000
	s_nop 0                                                    // 000000008298: BF800000
	s_nop 0                                                    // 00000000829C: BF800000
	s_nop 0                                                    // 0000000082A0: BF800000
	s_nop 0                                                    // 0000000082A4: BF800000
	s_nop 0                                                    // 0000000082A8: BF800000
	s_nop 0                                                    // 0000000082AC: BF800000
	s_nop 0                                                    // 0000000082B0: BF800000
	s_nop 0                                                    // 0000000082B4: BF800000
	s_nop 0                                                    // 0000000082B8: BF800000
	s_nop 0                                                    // 0000000082BC: BF800000
	s_nop 0                                                    // 0000000082C0: BF800000
	s_nop 0                                                    // 0000000082C4: BF800000
	s_nop 0                                                    // 0000000082C8: BF800000
	s_nop 0                                                    // 0000000082CC: BF800000
	s_nop 0                                                    // 0000000082D0: BF800000
	s_nop 0                                                    // 0000000082D4: BF800000
	s_nop 0                                                    // 0000000082D8: BF800000
	s_nop 0                                                    // 0000000082DC: BF800000
	s_nop 0                                                    // 0000000082E0: BF800000
	s_nop 0                                                    // 0000000082E4: BF800000
	s_nop 0                                                    // 0000000082E8: BF800000
	s_nop 0                                                    // 0000000082EC: BF800000
	s_nop 0                                                    // 0000000082F0: BF800000
	s_nop 0                                                    // 0000000082F4: BF800000
	s_nop 0                                                    // 0000000082F8: BF800000
	s_nop 0                                                    // 0000000082FC: BF800000

0000000000008300 <ds_max_rtn_f32>:
	s_clause 0x1                                               // 000000008300: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008304: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000830C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008314: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008320: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008324: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008330: BFC00000
	ds_store_b32 v3, v1                                        // 000000008334: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000833C: BFC60000
	s_barrier_signal -1                                        // 000000008340: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008344: BF94FFFF
	s_clause 0x1                                               // 000000008348: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000834C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008358: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008364: BFC00000
	ds_max_num_rtn_f32 v2, v3, v1                              // 000000008368: D8CC0000 02000103
	s_wait_dscnt 0x0                                           // 000000008370: BFC60000
	s_barrier_signal -1                                        // 000000008374: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008378: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000837C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008384: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008388: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008394: BFB00000
	s_nop 0                                                    // 000000008398: BF800000
	s_nop 0                                                    // 00000000839C: BF800000
	s_nop 0                                                    // 0000000083A0: BF800000
	s_nop 0                                                    // 0000000083A4: BF800000
	s_nop 0                                                    // 0000000083A8: BF800000
	s_nop 0                                                    // 0000000083AC: BF800000
	s_nop 0                                                    // 0000000083B0: BF800000
	s_nop 0                                                    // 0000000083B4: BF800000
	s_nop 0                                                    // 0000000083B8: BF800000
	s_nop 0                                                    // 0000000083BC: BF800000
	s_nop 0                                                    // 0000000083C0: BF800000
	s_nop 0                                                    // 0000000083C4: BF800000
	s_nop 0                                                    // 0000000083C8: BF800000
	s_nop 0                                                    // 0000000083CC: BF800000
	s_nop 0                                                    // 0000000083D0: BF800000
	s_nop 0                                                    // 0000000083D4: BF800000
	s_nop 0                                                    // 0000000083D8: BF800000
	s_nop 0                                                    // 0000000083DC: BF800000
	s_nop 0                                                    // 0000000083E0: BF800000
	s_nop 0                                                    // 0000000083E4: BF800000
	s_nop 0                                                    // 0000000083E8: BF800000
	s_nop 0                                                    // 0000000083EC: BF800000
	s_nop 0                                                    // 0000000083F0: BF800000
	s_nop 0                                                    // 0000000083F4: BF800000
	s_nop 0                                                    // 0000000083F8: BF800000
	s_nop 0                                                    // 0000000083FC: BF800000

0000000000008400 <ds_max_f32>:
	s_clause 0x1                                               // 000000008400: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008404: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000840C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008414: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008420: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008424: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008430: BFC00000
	ds_store_b32 v3, v1                                        // 000000008434: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000843C: BFC60000
	s_barrier_signal -1                                        // 000000008440: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008444: BF94FFFF
	s_clause 0x1                                               // 000000008448: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000844C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008458: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008464: BFC00000
	ds_max_num_f32 v3, v1                                      // 000000008468: D84C0000 00000103
	s_wait_dscnt 0x0                                           // 000000008470: BFC60000
	s_barrier_signal -1                                        // 000000008474: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008478: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000847C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008484: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008488: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008494: BFB00000
	s_nop 0                                                    // 000000008498: BF800000
	s_nop 0                                                    // 00000000849C: BF800000
	s_nop 0                                                    // 0000000084A0: BF800000
	s_nop 0                                                    // 0000000084A4: BF800000
	s_nop 0                                                    // 0000000084A8: BF800000
	s_nop 0                                                    // 0000000084AC: BF800000
	s_nop 0                                                    // 0000000084B0: BF800000
	s_nop 0                                                    // 0000000084B4: BF800000
	s_nop 0                                                    // 0000000084B8: BF800000
	s_nop 0                                                    // 0000000084BC: BF800000
	s_nop 0                                                    // 0000000084C0: BF800000
	s_nop 0                                                    // 0000000084C4: BF800000
	s_nop 0                                                    // 0000000084C8: BF800000
	s_nop 0                                                    // 0000000084CC: BF800000
	s_nop 0                                                    // 0000000084D0: BF800000
	s_nop 0                                                    // 0000000084D4: BF800000
	s_nop 0                                                    // 0000000084D8: BF800000
	s_nop 0                                                    // 0000000084DC: BF800000
	s_nop 0                                                    // 0000000084E0: BF800000
	s_nop 0                                                    // 0000000084E4: BF800000
	s_nop 0                                                    // 0000000084E8: BF800000
	s_nop 0                                                    // 0000000084EC: BF800000
	s_nop 0                                                    // 0000000084F0: BF800000
	s_nop 0                                                    // 0000000084F4: BF800000
	s_nop 0                                                    // 0000000084F8: BF800000
	s_nop 0                                                    // 0000000084FC: BF800000

0000000000008500 <ds_pk_add_rtn_f16>:
	s_clause 0x1                                               // 000000008500: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008504: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000850C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008514: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008520: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008524: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008530: BFC00000
	ds_store_b32 v3, v1                                        // 000000008534: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000853C: BFC60000
	s_barrier_signal -1                                        // 000000008540: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008544: BF94FFFF
	s_clause 0x1                                               // 000000008548: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000854C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008558: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008564: BFC00000
	ds_pk_add_rtn_f16 v2, v3, v1                               // 000000008568: DAA80000 02000103
	s_wait_dscnt 0x0                                           // 000000008570: BFC60000
	s_barrier_signal -1                                        // 000000008574: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008578: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000857C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008584: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008588: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008594: BFB00000
	s_nop 0                                                    // 000000008598: BF800000
	s_nop 0                                                    // 00000000859C: BF800000
	s_nop 0                                                    // 0000000085A0: BF800000
	s_nop 0                                                    // 0000000085A4: BF800000
	s_nop 0                                                    // 0000000085A8: BF800000
	s_nop 0                                                    // 0000000085AC: BF800000
	s_nop 0                                                    // 0000000085B0: BF800000
	s_nop 0                                                    // 0000000085B4: BF800000
	s_nop 0                                                    // 0000000085B8: BF800000
	s_nop 0                                                    // 0000000085BC: BF800000
	s_nop 0                                                    // 0000000085C0: BF800000
	s_nop 0                                                    // 0000000085C4: BF800000
	s_nop 0                                                    // 0000000085C8: BF800000
	s_nop 0                                                    // 0000000085CC: BF800000
	s_nop 0                                                    // 0000000085D0: BF800000
	s_nop 0                                                    // 0000000085D4: BF800000
	s_nop 0                                                    // 0000000085D8: BF800000
	s_nop 0                                                    // 0000000085DC: BF800000
	s_nop 0                                                    // 0000000085E0: BF800000
	s_nop 0                                                    // 0000000085E4: BF800000
	s_nop 0                                                    // 0000000085E8: BF800000
	s_nop 0                                                    // 0000000085EC: BF800000
	s_nop 0                                                    // 0000000085F0: BF800000
	s_nop 0                                                    // 0000000085F4: BF800000
	s_nop 0                                                    // 0000000085F8: BF800000
	s_nop 0                                                    // 0000000085FC: BF800000

0000000000008600 <ds_pk_add_bf16>:
	s_clause 0x1                                               // 000000008600: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008604: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000860C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008614: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008620: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008624: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008630: BFC00000
	ds_store_b32 v3, v1                                        // 000000008634: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000863C: BFC60000
	s_barrier_signal -1                                        // 000000008640: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008644: BF94FFFF
	s_clause 0x1                                               // 000000008648: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000864C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008658: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008664: BFC00000
	ds_pk_add_bf16 v3, v1                                      // 000000008668: DA6C0000 00000103
	s_wait_dscnt 0x0                                           // 000000008670: BFC60000
	s_barrier_signal -1                                        // 000000008674: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008678: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000867C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008684: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008688: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008694: BFB00000
	s_nop 0                                                    // 000000008698: BF800000
	s_nop 0                                                    // 00000000869C: BF800000
	s_nop 0                                                    // 0000000086A0: BF800000
	s_nop 0                                                    // 0000000086A4: BF800000
	s_nop 0                                                    // 0000000086A8: BF800000
	s_nop 0                                                    // 0000000086AC: BF800000
	s_nop 0                                                    // 0000000086B0: BF800000
	s_nop 0                                                    // 0000000086B4: BF800000
	s_nop 0                                                    // 0000000086B8: BF800000
	s_nop 0                                                    // 0000000086BC: BF800000
	s_nop 0                                                    // 0000000086C0: BF800000
	s_nop 0                                                    // 0000000086C4: BF800000
	s_nop 0                                                    // 0000000086C8: BF800000
	s_nop 0                                                    // 0000000086CC: BF800000
	s_nop 0                                                    // 0000000086D0: BF800000
	s_nop 0                                                    // 0000000086D4: BF800000
	s_nop 0                                                    // 0000000086D8: BF800000
	s_nop 0                                                    // 0000000086DC: BF800000
	s_nop 0                                                    // 0000000086E0: BF800000
	s_nop 0                                                    // 0000000086E4: BF800000
	s_nop 0                                                    // 0000000086E8: BF800000
	s_nop 0                                                    // 0000000086EC: BF800000
	s_nop 0                                                    // 0000000086F0: BF800000
	s_nop 0                                                    // 0000000086F4: BF800000
	s_nop 0                                                    // 0000000086F8: BF800000
	s_nop 0                                                    // 0000000086FC: BF800000

0000000000008700 <ds_pk_add_rtn_bf16>:
	s_clause 0x1                                               // 000000008700: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008704: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000870C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000008714: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000008720: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000008724: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000008730: BFC00000
	ds_store_b32 v3, v1                                        // 000000008734: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000873C: BFC60000
	s_barrier_signal -1                                        // 000000008740: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008744: BF94FFFF
	s_clause 0x1                                               // 000000008748: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000874C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000008758: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000008764: BFC00000
	ds_pk_add_rtn_bf16 v2, v3, v1                              // 000000008768: DAAC0000 02000103
	s_wait_dscnt 0x0                                           // 000000008770: BFC60000
	s_barrier_signal -1                                        // 000000008774: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008778: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000877C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000008784: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000008788: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000008794: BFB00000
	s_nop 0                                                    // 000000008798: BF800000
	s_nop 0                                                    // 00000000879C: BF800000
	s_nop 0                                                    // 0000000087A0: BF800000
	s_nop 0                                                    // 0000000087A4: BF800000
	s_nop 0                                                    // 0000000087A8: BF800000
	s_nop 0                                                    // 0000000087AC: BF800000
	s_nop 0                                                    // 0000000087B0: BF800000
	s_nop 0                                                    // 0000000087B4: BF800000
	s_nop 0                                                    // 0000000087B8: BF800000
	s_nop 0                                                    // 0000000087BC: BF800000
	s_nop 0                                                    // 0000000087C0: BF800000
	s_nop 0                                                    // 0000000087C4: BF800000
	s_nop 0                                                    // 0000000087C8: BF800000
	s_nop 0                                                    // 0000000087CC: BF800000
	s_nop 0                                                    // 0000000087D0: BF800000
	s_nop 0                                                    // 0000000087D4: BF800000
	s_nop 0                                                    // 0000000087D8: BF800000
	s_nop 0                                                    // 0000000087DC: BF800000
	s_nop 0                                                    // 0000000087E0: BF800000
	s_nop 0                                                    // 0000000087E4: BF800000
	s_nop 0                                                    // 0000000087E8: BF800000
	s_nop 0                                                    // 0000000087EC: BF800000
	s_nop 0                                                    // 0000000087F0: BF800000
	s_nop 0                                                    // 0000000087F4: BF800000
	s_nop 0                                                    // 0000000087F8: BF800000
	s_nop 0                                                    // 0000000087FC: BF800000

0000000000008800 <ds_rsub_rtn_u64>:
	s_clause 0x1                                               // 000000008800: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008804: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000880C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008814: 30020083
	s_wait_kmcnt 0x0                                           // 000000008818: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000881C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008828: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000882C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008834: BFC60000
	s_barrier_signal -1                                        // 000000008838: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000883C: BF94FFFF
	s_clause 0x1                                               // 000000008840: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008844: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008850: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000885C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008868: BFC00000
	ds_rsub_rtn_u64 v[2:3], v1, v[4:5]                         // 00000000886C: D9880000 02000401
	s_wait_dscnt 0x0                                           // 000000008874: BFC60000
	s_barrier_signal -1                                        // 000000008878: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000887C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008880: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008888: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000888C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008898: BFB00000
	s_nop 0                                                    // 00000000889C: BF800000
	s_nop 0                                                    // 0000000088A0: BF800000
	s_nop 0                                                    // 0000000088A4: BF800000
	s_nop 0                                                    // 0000000088A8: BF800000
	s_nop 0                                                    // 0000000088AC: BF800000
	s_nop 0                                                    // 0000000088B0: BF800000
	s_nop 0                                                    // 0000000088B4: BF800000
	s_nop 0                                                    // 0000000088B8: BF800000
	s_nop 0                                                    // 0000000088BC: BF800000
	s_nop 0                                                    // 0000000088C0: BF800000
	s_nop 0                                                    // 0000000088C4: BF800000
	s_nop 0                                                    // 0000000088C8: BF800000
	s_nop 0                                                    // 0000000088CC: BF800000
	s_nop 0                                                    // 0000000088D0: BF800000
	s_nop 0                                                    // 0000000088D4: BF800000
	s_nop 0                                                    // 0000000088D8: BF800000
	s_nop 0                                                    // 0000000088DC: BF800000
	s_nop 0                                                    // 0000000088E0: BF800000
	s_nop 0                                                    // 0000000088E4: BF800000
	s_nop 0                                                    // 0000000088E8: BF800000
	s_nop 0                                                    // 0000000088EC: BF800000
	s_nop 0                                                    // 0000000088F0: BF800000
	s_nop 0                                                    // 0000000088F4: BF800000
	s_nop 0                                                    // 0000000088F8: BF800000
	s_nop 0                                                    // 0000000088FC: BF800000

0000000000008900 <ds_inc_rtn_u64>:
	s_clause 0x1                                               // 000000008900: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008904: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000890C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008914: 30020083
	s_wait_kmcnt 0x0                                           // 000000008918: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 00000000891C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008928: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 00000000892C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008934: BFC60000
	s_barrier_signal -1                                        // 000000008938: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000893C: BF94FFFF
	s_clause 0x1                                               // 000000008940: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008944: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008950: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 00000000895C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008968: BFC00000
	ds_inc_rtn_u64 v[2:3], v1, v[4:5]                          // 00000000896C: D98C0000 02000401
	s_wait_dscnt 0x0                                           // 000000008974: BFC60000
	s_barrier_signal -1                                        // 000000008978: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000897C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008980: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008988: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 00000000898C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008998: BFB00000
	s_nop 0                                                    // 00000000899C: BF800000
	s_nop 0                                                    // 0000000089A0: BF800000
	s_nop 0                                                    // 0000000089A4: BF800000
	s_nop 0                                                    // 0000000089A8: BF800000
	s_nop 0                                                    // 0000000089AC: BF800000
	s_nop 0                                                    // 0000000089B0: BF800000
	s_nop 0                                                    // 0000000089B4: BF800000
	s_nop 0                                                    // 0000000089B8: BF800000
	s_nop 0                                                    // 0000000089BC: BF800000
	s_nop 0                                                    // 0000000089C0: BF800000
	s_nop 0                                                    // 0000000089C4: BF800000
	s_nop 0                                                    // 0000000089C8: BF800000
	s_nop 0                                                    // 0000000089CC: BF800000
	s_nop 0                                                    // 0000000089D0: BF800000
	s_nop 0                                                    // 0000000089D4: BF800000
	s_nop 0                                                    // 0000000089D8: BF800000
	s_nop 0                                                    // 0000000089DC: BF800000
	s_nop 0                                                    // 0000000089E0: BF800000
	s_nop 0                                                    // 0000000089E4: BF800000
	s_nop 0                                                    // 0000000089E8: BF800000
	s_nop 0                                                    // 0000000089EC: BF800000
	s_nop 0                                                    // 0000000089F0: BF800000
	s_nop 0                                                    // 0000000089F4: BF800000
	s_nop 0                                                    // 0000000089F8: BF800000
	s_nop 0                                                    // 0000000089FC: BF800000

0000000000008a00 <ds_dec_rtn_u64>:
	s_clause 0x1                                               // 000000008A00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008A04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008A0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008A14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008A18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008A1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008A28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008A2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008A34: BFC60000
	s_barrier_signal -1                                        // 000000008A38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008A3C: BF94FFFF
	s_clause 0x1                                               // 000000008A40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008A44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008A50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008A5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008A68: BFC00000
	ds_dec_rtn_u64 v[2:3], v1, v[4:5]                          // 000000008A6C: D9900000 02000401
	s_wait_dscnt 0x0                                           // 000000008A74: BFC60000
	s_barrier_signal -1                                        // 000000008A78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008A7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008A80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008A88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008A8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008A98: BFB00000
	s_nop 0                                                    // 000000008A9C: BF800000
	s_nop 0                                                    // 000000008AA0: BF800000
	s_nop 0                                                    // 000000008AA4: BF800000
	s_nop 0                                                    // 000000008AA8: BF800000
	s_nop 0                                                    // 000000008AAC: BF800000
	s_nop 0                                                    // 000000008AB0: BF800000
	s_nop 0                                                    // 000000008AB4: BF800000
	s_nop 0                                                    // 000000008AB8: BF800000
	s_nop 0                                                    // 000000008ABC: BF800000
	s_nop 0                                                    // 000000008AC0: BF800000
	s_nop 0                                                    // 000000008AC4: BF800000
	s_nop 0                                                    // 000000008AC8: BF800000
	s_nop 0                                                    // 000000008ACC: BF800000
	s_nop 0                                                    // 000000008AD0: BF800000
	s_nop 0                                                    // 000000008AD4: BF800000
	s_nop 0                                                    // 000000008AD8: BF800000
	s_nop 0                                                    // 000000008ADC: BF800000
	s_nop 0                                                    // 000000008AE0: BF800000
	s_nop 0                                                    // 000000008AE4: BF800000
	s_nop 0                                                    // 000000008AE8: BF800000
	s_nop 0                                                    // 000000008AEC: BF800000
	s_nop 0                                                    // 000000008AF0: BF800000
	s_nop 0                                                    // 000000008AF4: BF800000
	s_nop 0                                                    // 000000008AF8: BF800000
	s_nop 0                                                    // 000000008AFC: BF800000

0000000000008b00 <ds_dec_u64>:
	s_clause 0x1                                               // 000000008B00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008B04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008B0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008B14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008B18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008B1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008B28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008B2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008B34: BFC60000
	s_barrier_signal -1                                        // 000000008B38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008B3C: BF94FFFF
	s_clause 0x1                                               // 000000008B40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008B44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008B50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008B5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008B68: BFC00000
	ds_dec_u64 v1, v[4:5]                                      // 000000008B6C: D9100000 00000401
	s_wait_dscnt 0x0                                           // 000000008B74: BFC60000
	s_barrier_signal -1                                        // 000000008B78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008B7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008B80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008B88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008B8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008B98: BFB00000
	s_nop 0                                                    // 000000008B9C: BF800000
	s_nop 0                                                    // 000000008BA0: BF800000
	s_nop 0                                                    // 000000008BA4: BF800000
	s_nop 0                                                    // 000000008BA8: BF800000
	s_nop 0                                                    // 000000008BAC: BF800000
	s_nop 0                                                    // 000000008BB0: BF800000
	s_nop 0                                                    // 000000008BB4: BF800000
	s_nop 0                                                    // 000000008BB8: BF800000
	s_nop 0                                                    // 000000008BBC: BF800000
	s_nop 0                                                    // 000000008BC0: BF800000
	s_nop 0                                                    // 000000008BC4: BF800000
	s_nop 0                                                    // 000000008BC8: BF800000
	s_nop 0                                                    // 000000008BCC: BF800000
	s_nop 0                                                    // 000000008BD0: BF800000
	s_nop 0                                                    // 000000008BD4: BF800000
	s_nop 0                                                    // 000000008BD8: BF800000
	s_nop 0                                                    // 000000008BDC: BF800000
	s_nop 0                                                    // 000000008BE0: BF800000
	s_nop 0                                                    // 000000008BE4: BF800000
	s_nop 0                                                    // 000000008BE8: BF800000
	s_nop 0                                                    // 000000008BEC: BF800000
	s_nop 0                                                    // 000000008BF0: BF800000
	s_nop 0                                                    // 000000008BF4: BF800000
	s_nop 0                                                    // 000000008BF8: BF800000
	s_nop 0                                                    // 000000008BFC: BF800000

0000000000008c00 <ds_mskor_rtn_b64>:
	s_clause 0x1                                               // 000000008C00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008C04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008C0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008C14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008C18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008C1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008C28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008C2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008C34: BFC60000
	s_barrier_signal -1                                        // 000000008C38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008C3C: BF94FFFF
	s_clause 0x1                                               // 000000008C40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008C44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008C50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008C5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008C68: BFC00000
	ds_mskor_rtn_b64 v[2:3], v1, v[4:5], v[6:7]                // 000000008C6C: D9B00000 02060401
	s_wait_dscnt 0x0                                           // 000000008C74: BFC60000
	s_barrier_signal -1                                        // 000000008C78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008C7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008C80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008C88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008C8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008C98: BFB00000
	s_nop 0                                                    // 000000008C9C: BF800000
	s_nop 0                                                    // 000000008CA0: BF800000
	s_nop 0                                                    // 000000008CA4: BF800000
	s_nop 0                                                    // 000000008CA8: BF800000
	s_nop 0                                                    // 000000008CAC: BF800000
	s_nop 0                                                    // 000000008CB0: BF800000
	s_nop 0                                                    // 000000008CB4: BF800000
	s_nop 0                                                    // 000000008CB8: BF800000
	s_nop 0                                                    // 000000008CBC: BF800000
	s_nop 0                                                    // 000000008CC0: BF800000
	s_nop 0                                                    // 000000008CC4: BF800000
	s_nop 0                                                    // 000000008CC8: BF800000
	s_nop 0                                                    // 000000008CCC: BF800000
	s_nop 0                                                    // 000000008CD0: BF800000
	s_nop 0                                                    // 000000008CD4: BF800000
	s_nop 0                                                    // 000000008CD8: BF800000
	s_nop 0                                                    // 000000008CDC: BF800000
	s_nop 0                                                    // 000000008CE0: BF800000
	s_nop 0                                                    // 000000008CE4: BF800000
	s_nop 0                                                    // 000000008CE8: BF800000
	s_nop 0                                                    // 000000008CEC: BF800000
	s_nop 0                                                    // 000000008CF0: BF800000
	s_nop 0                                                    // 000000008CF4: BF800000
	s_nop 0                                                    // 000000008CF8: BF800000
	s_nop 0                                                    // 000000008CFC: BF800000

0000000000008d00 <ds_min_rtn_f64>:
	s_clause 0x1                                               // 000000008D00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008D04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008D0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008D14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008D18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008D1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008D28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008D2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008D34: BFC60000
	s_barrier_signal -1                                        // 000000008D38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008D3C: BF94FFFF
	s_clause 0x1                                               // 000000008D40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008D44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008D50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008D5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008D68: BFC00000
	ds_min_num_rtn_f64 v[2:3], v1, v[4:5]                      // 000000008D6C: D9C80000 02000401
	s_wait_dscnt 0x0                                           // 000000008D74: BFC60000
	s_barrier_signal -1                                        // 000000008D78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008D7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008D80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008D88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008D8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008D98: BFB00000
	s_nop 0                                                    // 000000008D9C: BF800000
	s_nop 0                                                    // 000000008DA0: BF800000
	s_nop 0                                                    // 000000008DA4: BF800000
	s_nop 0                                                    // 000000008DA8: BF800000
	s_nop 0                                                    // 000000008DAC: BF800000
	s_nop 0                                                    // 000000008DB0: BF800000
	s_nop 0                                                    // 000000008DB4: BF800000
	s_nop 0                                                    // 000000008DB8: BF800000
	s_nop 0                                                    // 000000008DBC: BF800000
	s_nop 0                                                    // 000000008DC0: BF800000
	s_nop 0                                                    // 000000008DC4: BF800000
	s_nop 0                                                    // 000000008DC8: BF800000
	s_nop 0                                                    // 000000008DCC: BF800000
	s_nop 0                                                    // 000000008DD0: BF800000
	s_nop 0                                                    // 000000008DD4: BF800000
	s_nop 0                                                    // 000000008DD8: BF800000
	s_nop 0                                                    // 000000008DDC: BF800000
	s_nop 0                                                    // 000000008DE0: BF800000
	s_nop 0                                                    // 000000008DE4: BF800000
	s_nop 0                                                    // 000000008DE8: BF800000
	s_nop 0                                                    // 000000008DEC: BF800000
	s_nop 0                                                    // 000000008DF0: BF800000
	s_nop 0                                                    // 000000008DF4: BF800000
	s_nop 0                                                    // 000000008DF8: BF800000
	s_nop 0                                                    // 000000008DFC: BF800000

0000000000008e00 <ds_max_f64>:
	s_clause 0x1                                               // 000000008E00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008E04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008E0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008E14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008E18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008E1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008E28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008E2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008E34: BFC60000
	s_barrier_signal -1                                        // 000000008E38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008E3C: BF94FFFF
	s_clause 0x1                                               // 000000008E40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008E44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008E50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008E5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008E68: BFC00000
	ds_max_num_f64 v1, v[4:5]                                  // 000000008E6C: D94C0000 00000401
	s_wait_dscnt 0x0                                           // 000000008E74: BFC60000
	s_barrier_signal -1                                        // 000000008E78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008E7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008E80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008E88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008E8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008E98: BFB00000
	s_nop 0                                                    // 000000008E9C: BF800000
	s_nop 0                                                    // 000000008EA0: BF800000
	s_nop 0                                                    // 000000008EA4: BF800000
	s_nop 0                                                    // 000000008EA8: BF800000
	s_nop 0                                                    // 000000008EAC: BF800000
	s_nop 0                                                    // 000000008EB0: BF800000
	s_nop 0                                                    // 000000008EB4: BF800000
	s_nop 0                                                    // 000000008EB8: BF800000
	s_nop 0                                                    // 000000008EBC: BF800000
	s_nop 0                                                    // 000000008EC0: BF800000
	s_nop 0                                                    // 000000008EC4: BF800000
	s_nop 0                                                    // 000000008EC8: BF800000
	s_nop 0                                                    // 000000008ECC: BF800000
	s_nop 0                                                    // 000000008ED0: BF800000
	s_nop 0                                                    // 000000008ED4: BF800000
	s_nop 0                                                    // 000000008ED8: BF800000
	s_nop 0                                                    // 000000008EDC: BF800000
	s_nop 0                                                    // 000000008EE0: BF800000
	s_nop 0                                                    // 000000008EE4: BF800000
	s_nop 0                                                    // 000000008EE8: BF800000
	s_nop 0                                                    // 000000008EEC: BF800000
	s_nop 0                                                    // 000000008EF0: BF800000
	s_nop 0                                                    // 000000008EF4: BF800000
	s_nop 0                                                    // 000000008EF8: BF800000
	s_nop 0                                                    // 000000008EFC: BF800000

0000000000008f00 <ds_condxchg32_rtn_b64>:
	s_clause 0x1                                               // 000000008F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000008F04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000008F0C: F4002080 F8000010
	v_lshlrev_b32_e32 v1, 3, v0                                // 000000008F14: 30020083
	s_wait_kmcnt 0x0                                           // 000000008F18: BFC70000
	global_load_b64 v[2:3], v0, s[6:7] scale_offset            // 000000008F1C: EE054006 00010002 00000000
	s_wait_loadcnt 0x0                                         // 000000008F28: BFC00000
	ds_store_b64 v1, v[2:3]                                    // 000000008F2C: D9340000 00000201
	s_wait_dscnt 0x0                                           // 000000008F34: BFC60000
	s_barrier_signal -1                                        // 000000008F38: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008F3C: BF94FFFF
	s_clause 0x1                                               // 000000008F40: BF850001
	global_load_b64 v[4:5], v0, s[2:3] scale_offset            // 000000008F44: EE054002 00010004 00000000
	global_load_b64 v[6:7], v0, s[2:3] offset:2048 scale_offset// 000000008F50: EE054002 00010006 00080000
	v_mov_b64_e32 v[2:3], lit64(0xdeadbeefdeadbeef)            // 000000008F5C: 7E043AFE DEADBEEF DEADBEEF
	s_wait_loadcnt 0x0                                         // 000000008F68: BFC00000
	ds_condxchg32_rtn_b64 v[2:3], v1, v[4:5]                   // 000000008F6C: D9F80000 02000401
	s_wait_dscnt 0x0                                           // 000000008F74: BFC60000
	s_barrier_signal -1                                        // 000000008F78: BE804EC1
	s_barrier_wait 0xffff                                      // 000000008F7C: BF94FFFF
	ds_load_b64 v[4:5], v1                                     // 000000008F80: D9D80000 04000001
	s_wait_dscnt 0x0                                           // 000000008F88: BFC60000
	global_store_b128 v0, v[2:5], s[4:5] scale_offset          // 000000008F8C: EE074004 01010000 00000000
	s_endpgm                                                   // 000000008F98: BFB00000
	s_nop 0                                                    // 000000008F9C: BF800000
	s_nop 0                                                    // 000000008FA0: BF800000
	s_nop 0                                                    // 000000008FA4: BF800000
	s_nop 0                                                    // 000000008FA8: BF800000
	s_nop 0                                                    // 000000008FAC: BF800000
	s_nop 0                                                    // 000000008FB0: BF800000
	s_nop 0                                                    // 000000008FB4: BF800000
	s_nop 0                                                    // 000000008FB8: BF800000
	s_nop 0                                                    // 000000008FBC: BF800000
	s_nop 0                                                    // 000000008FC0: BF800000
	s_nop 0                                                    // 000000008FC4: BF800000
	s_nop 0                                                    // 000000008FC8: BF800000
	s_nop 0                                                    // 000000008FCC: BF800000
	s_nop 0                                                    // 000000008FD0: BF800000
	s_nop 0                                                    // 000000008FD4: BF800000
	s_nop 0                                                    // 000000008FD8: BF800000
	s_nop 0                                                    // 000000008FDC: BF800000
	s_nop 0                                                    // 000000008FE0: BF800000
	s_nop 0                                                    // 000000008FE4: BF800000
	s_nop 0                                                    // 000000008FE8: BF800000
	s_nop 0                                                    // 000000008FEC: BF800000
	s_nop 0                                                    // 000000008FF0: BF800000
	s_nop 0                                                    // 000000008FF4: BF800000
	s_nop 0                                                    // 000000008FF8: BF800000
	s_nop 0                                                    // 000000008FFC: BF800000

0000000000009000 <ds_cond_sub_rtn_u32>:
	s_clause 0x1                                               // 000000009000: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009004: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000900C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009014: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009020: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009024: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009030: BFC00000
	ds_store_b32 v3, v1                                        // 000000009034: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000903C: BFC60000
	s_barrier_signal -1                                        // 000000009040: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009044: BF94FFFF
	s_clause 0x1                                               // 000000009048: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000904C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009058: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009064: BFC00000
	ds_cond_sub_rtn_u32 v2, v3, v1                             // 000000009068: DAA00000 02000103
	s_wait_dscnt 0x0                                           // 000000009070: BFC60000
	s_barrier_signal -1                                        // 000000009074: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009078: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000907C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009084: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009088: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009094: BFB00000
	s_nop 0                                                    // 000000009098: BF800000
	s_nop 0                                                    // 00000000909C: BF800000
	s_nop 0                                                    // 0000000090A0: BF800000
	s_nop 0                                                    // 0000000090A4: BF800000
	s_nop 0                                                    // 0000000090A8: BF800000
	s_nop 0                                                    // 0000000090AC: BF800000
	s_nop 0                                                    // 0000000090B0: BF800000
	s_nop 0                                                    // 0000000090B4: BF800000
	s_nop 0                                                    // 0000000090B8: BF800000
	s_nop 0                                                    // 0000000090BC: BF800000
	s_nop 0                                                    // 0000000090C0: BF800000
	s_nop 0                                                    // 0000000090C4: BF800000
	s_nop 0                                                    // 0000000090C8: BF800000
	s_nop 0                                                    // 0000000090CC: BF800000
	s_nop 0                                                    // 0000000090D0: BF800000
	s_nop 0                                                    // 0000000090D4: BF800000
	s_nop 0                                                    // 0000000090D8: BF800000
	s_nop 0                                                    // 0000000090DC: BF800000
	s_nop 0                                                    // 0000000090E0: BF800000
	s_nop 0                                                    // 0000000090E4: BF800000
	s_nop 0                                                    // 0000000090E8: BF800000
	s_nop 0                                                    // 0000000090EC: BF800000
	s_nop 0                                                    // 0000000090F0: BF800000
	s_nop 0                                                    // 0000000090F4: BF800000
	s_nop 0                                                    // 0000000090F8: BF800000
	s_nop 0                                                    // 0000000090FC: BF800000

0000000000009100 <ds_cond_sub_u32>:
	s_clause 0x1                                               // 000000009100: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009104: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000910C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009114: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009120: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009124: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009130: BFC00000
	ds_store_b32 v3, v1                                        // 000000009134: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000913C: BFC60000
	s_barrier_signal -1                                        // 000000009140: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009144: BF94FFFF
	s_clause 0x1                                               // 000000009148: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000914C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009158: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009164: BFC00000
	ds_cond_sub_u32 v3, v1                                     // 000000009168: DA600000 00000103
	s_wait_dscnt 0x0                                           // 000000009170: BFC60000
	s_barrier_signal -1                                        // 000000009174: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009178: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000917C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009184: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009188: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009194: BFB00000
	s_nop 0                                                    // 000000009198: BF800000
	s_nop 0                                                    // 00000000919C: BF800000
	s_nop 0                                                    // 0000000091A0: BF800000
	s_nop 0                                                    // 0000000091A4: BF800000
	s_nop 0                                                    // 0000000091A8: BF800000
	s_nop 0                                                    // 0000000091AC: BF800000
	s_nop 0                                                    // 0000000091B0: BF800000
	s_nop 0                                                    // 0000000091B4: BF800000
	s_nop 0                                                    // 0000000091B8: BF800000
	s_nop 0                                                    // 0000000091BC: BF800000
	s_nop 0                                                    // 0000000091C0: BF800000
	s_nop 0                                                    // 0000000091C4: BF800000
	s_nop 0                                                    // 0000000091C8: BF800000
	s_nop 0                                                    // 0000000091CC: BF800000
	s_nop 0                                                    // 0000000091D0: BF800000
	s_nop 0                                                    // 0000000091D4: BF800000
	s_nop 0                                                    // 0000000091D8: BF800000
	s_nop 0                                                    // 0000000091DC: BF800000
	s_nop 0                                                    // 0000000091E0: BF800000
	s_nop 0                                                    // 0000000091E4: BF800000
	s_nop 0                                                    // 0000000091E8: BF800000
	s_nop 0                                                    // 0000000091EC: BF800000
	s_nop 0                                                    // 0000000091F0: BF800000
	s_nop 0                                                    // 0000000091F4: BF800000
	s_nop 0                                                    // 0000000091F8: BF800000
	s_nop 0                                                    // 0000000091FC: BF800000

0000000000009200 <ds_sub_clamp_rtn_u32>:
	s_clause 0x1                                               // 000000009200: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009204: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000920C: F4002080 F8000010
	v_dual_mov_b32 v2, 0xdeadbeef :: v_dual_lshlrev_b32 v3, 2, v0// 000000009214: CA2200FF 02020082 DEADBEEF
	s_wait_kmcnt 0x0                                           // 000000009220: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009224: EE050006 00010001 00000000
	s_wait_loadcnt 0x0                                         // 000000009230: BFC00000
	ds_store_b32 v3, v1                                        // 000000009234: D8340000 00000103
	s_wait_dscnt 0x0                                           // 00000000923C: BFC60000
	s_barrier_signal -1                                        // 000000009240: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009244: BF94FFFF
	s_clause 0x1                                               // 000000009248: BF850001
	global_load_b32 v1, v0, s[2:3] scale_offset                // 00000000924C: EE050002 00010001 00000000
	global_load_b32 v4, v0, s[2:3] offset:1024 scale_offset    // 000000009258: EE050002 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009264: BFC00000
	ds_sub_clamp_rtn_u32 v2, v3, v1                            // 000000009268: DAA40000 02000103
	s_wait_dscnt 0x0                                           // 000000009270: BFC60000
	s_barrier_signal -1                                        // 000000009274: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009278: BF94FFFF
	ds_load_b32 v3, v3                                         // 00000000927C: D8D80000 03000003
	s_wait_dscnt 0x0                                           // 000000009284: BFC60000
	global_store_b64 v0, v[2:3], s[4:5] scale_offset           // 000000009288: EE06C004 01010000 00000000
	s_endpgm                                                   // 000000009294: BFB00000
	s_nop 0                                                    // 000000009298: BF800000
	s_nop 0                                                    // 00000000929C: BF800000
	s_nop 0                                                    // 0000000092A0: BF800000
	s_nop 0                                                    // 0000000092A4: BF800000
	s_nop 0                                                    // 0000000092A8: BF800000
	s_nop 0                                                    // 0000000092AC: BF800000
	s_nop 0                                                    // 0000000092B0: BF800000
	s_nop 0                                                    // 0000000092B4: BF800000
	s_nop 0                                                    // 0000000092B8: BF800000
	s_nop 0                                                    // 0000000092BC: BF800000
	s_nop 0                                                    // 0000000092C0: BF800000
	s_nop 0                                                    // 0000000092C4: BF800000
	s_nop 0                                                    // 0000000092C8: BF800000
	s_nop 0                                                    // 0000000092CC: BF800000
	s_nop 0                                                    // 0000000092D0: BF800000
	s_nop 0                                                    // 0000000092D4: BF800000
	s_nop 0                                                    // 0000000092D8: BF800000
	s_nop 0                                                    // 0000000092DC: BF800000
	s_nop 0                                                    // 0000000092E0: BF800000
	s_nop 0                                                    // 0000000092E4: BF800000
	s_nop 0                                                    // 0000000092E8: BF800000
	s_nop 0                                                    // 0000000092EC: BF800000
	s_nop 0                                                    // 0000000092F0: BF800000
	s_nop 0                                                    // 0000000092F4: BF800000
	s_nop 0                                                    // 0000000092F8: BF800000
	s_nop 0                                                    // 0000000092FC: BF800000

0000000000009300 <ds_exchange2>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009300: F4004100 F8000000
	v_dual_lshlrev_b32 v5, 2, v0 :: v_dual_lshlrev_b32 v1, 4, v0// 000000009308: CF451082 00000084 01000005
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 000000009314: 7C9800C0
	s_wait_kmcnt 0x0                                           // 000000009318: BFC70000
	s_clause 0x1                                               // 00000000931C: BF850001
	global_load_b32 v3, v0, s[6:7] scale_offset                // 000000009320: EE050006 00010003 00000000
	global_load_b32 v4, v0, s[6:7] offset:1024 scale_offset    // 00000000932C: EE050006 00010004 00040000
	v_lshl_add_u32 v2, v0, 2, v5                               // 000000009338: D6460002 04150500
	s_wait_loadcnt 0x0                                         // 000000009340: BFC00000
	ds_store_2addr_stride64_b32 v5, v3, v4 offset1:4           // 000000009344: D83C0400 00040305
	s_wait_dscnt 0x0                                           // 00000000934C: BFC60000
	s_barrier_signal -1                                        // 000000009350: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009354: BF94FFFF
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009358: BE82206A
	s_cbranch_execz 17                                         // 00000000935C: BFA50011 <ds_exchange2+0xa4>
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009360: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 000000009368: BFC70000
	s_clause 0x1                                               // 00000000936C: BF850001
	global_load_b32 v3, v0, s[0:1] scale_offset                // 000000009370: EE050000 00010003 00000000
	global_load_b32 v4, v0, s[0:1] offset:1024 scale_offset    // 00000000937C: EE050000 00010004 00040000
	s_wait_loadcnt 0x0                                         // 000000009388: BFC00000
	ds_storexchg_2addr_rtn_b32 v[4:5], v2, v3, v4 offset1:1    // 00000000938C: D8B80100 04040302
	s_wait_dscnt 0x0                                           // 000000009394: BFC60000
	global_store_b64 v1, v[4:5], s[4:5]                        // 000000009398: EE06C004 02000000 00000001
	s_wait_xcnt 0x0                                            // 0000000093A4: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000093A8: 8C7E027E
	s_wait_storecnt 0x0                                        // 0000000093AC: BFC10000
	s_barrier_signal -1                                        // 0000000093B0: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000093B4: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000093B8: BE80206A
	s_cbranch_execz 6                                          // 0000000093BC: BFA50006 <ds_exchange2+0xd8>
	ds_load_b64 v[2:3], v2                                     // 0000000093C0: D9D80000 02000002
	s_wait_dscnt 0x0                                           // 0000000093C8: BFC60000
	global_store_b64 v1, v[2:3], s[4:5] offset:8               // 0000000093CC: EE06C004 01000000 00000801
	s_endpgm                                                   // 0000000093D8: BFB00000
	s_nop 0                                                    // 0000000093DC: BF800000
	s_nop 0                                                    // 0000000093E0: BF800000
	s_nop 0                                                    // 0000000093E4: BF800000
	s_nop 0                                                    // 0000000093E8: BF800000
	s_nop 0                                                    // 0000000093EC: BF800000
	s_nop 0                                                    // 0000000093F0: BF800000
	s_nop 0                                                    // 0000000093F4: BF800000
	s_nop 0                                                    // 0000000093F8: BF800000
	s_nop 0                                                    // 0000000093FC: BF800000

0000000000009400 <ds_exchange2_st64>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009400: F4004100 F8000000
	v_dual_lshlrev_b32 v2, 3, v0 :: v_dual_lshlrev_b32 v1, 5, v0// 000000009408: CF451083 00000085 01000002
	v_cmp_gt_u32_e32 vcc_lo, 64, v0                            // 000000009414: 7C9800C0
	s_wait_kmcnt 0x0                                           // 000000009418: BFC70000
	global_load_b64 v[4:5], v0, s[6:7] scale_offset            // 00000000941C: EE054006 00010004 00000000
	s_wait_loadcnt 0x0                                         // 000000009428: BFC00000
	ds_store_b64 v2, v[4:5]                                    // 00000000942C: D9340000 00000402
	s_wait_dscnt 0x0                                           // 000000009434: BFC60000
	s_barrier_signal -1                                        // 000000009438: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000943C: BF94FFFF
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009440: BE82206A
	s_cbranch_execz 20                                         // 000000009444: BFA50014 <ds_exchange2_st64+0x98>
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009448: F4002000 F8000010
	v_lshlrev_b32_e32 v0, 1, v0                                // 000000009450: 30000081
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009454: BF870001
	v_lshlrev_b32_e32 v0, 2, v0                                // 000000009458: 30000082
	s_wait_kmcnt 0x0                                           // 00000000945C: BFC70000
	s_clause 0x1                                               // 000000009460: BF850001
	global_load_b64 v[4:5], v0, s[0:1]                         // 000000009464: EE054000 00000004 00000000
	global_load_b64 v[6:7], v0, s[0:1] offset:2048             // 000000009470: EE054000 00000006 00080000
	s_wait_loadcnt 0x0                                         // 00000000947C: BFC00000
	ds_storexchg_2addr_stride64_rtn_b64 v[4:7], v2, v[4:5], v[6:7] offset1:1// 000000009480: D9BC0100 04060402
	s_wait_dscnt 0x0                                           // 000000009488: BFC60000
	global_store_b128 v1, v[4:7], s[4:5]                       // 00000000948C: EE074004 02000000 00000001
	s_wait_xcnt 0x0                                            // 000000009498: BFC50000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000949C: 8C7E027E
	s_wait_storecnt 0x0                                        // 0000000094A0: BFC10000
	s_barrier_signal -1                                        // 0000000094A4: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000094A8: BF94FFFF
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000094AC: BE80206A
	s_cbranch_execz 6                                          // 0000000094B0: BFA50006 <ds_exchange2_st64+0xcc>
	ds_load_2addr_stride64_b64 v[2:5], v2 offset1:1            // 0000000094B4: D9E00100 02000002
	s_wait_dscnt 0x0                                           // 0000000094BC: BFC60000
	global_store_b128 v1, v[2:5], s[4:5] offset:16             // 0000000094C0: EE074004 01000000 00001001
	s_endpgm                                                   // 0000000094CC: BFB00000
	s_nop 0                                                    // 0000000094D0: BF800000
	s_nop 0                                                    // 0000000094D4: BF800000
	s_nop 0                                                    // 0000000094D8: BF800000
	s_nop 0                                                    // 0000000094DC: BF800000
	s_nop 0                                                    // 0000000094E0: BF800000
	s_nop 0                                                    // 0000000094E4: BF800000
	s_nop 0                                                    // 0000000094E8: BF800000
	s_nop 0                                                    // 0000000094EC: BF800000
	s_nop 0                                                    // 0000000094F0: BF800000
	s_nop 0                                                    // 0000000094F4: BF800000
	s_nop 0                                                    // 0000000094F8: BF800000
	s_nop 0                                                    // 0000000094FC: BF800000

0000000000009500 <ds_contention>:
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 000000009500: 7C940080
	s_and_saveexec_b32 s2, vcc_lo                              // 000000009504: BE82206A
	s_cbranch_execz 8                                          // 000000009508: BFA50008 <ds_contention+0x2c>
	v_mov_b64_e32 v[2:3], 0                                    // 00000000950C: 7E043A80
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v4, 0xff800000      // 000000009510: CA100080 010400FF FF800000
	ds_store_b64 v1, v[2:3]                                    // 00000000951C: D9340000 00000201
	ds_store_b32 v1, v4 offset:8                               // 000000009524: D8340008 00000401
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000952C: 8C7E027E
	s_clause 0x1                                               // 000000009530: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009534: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000953C: F4002080 F8000010
	s_wait_dscnt 0x0                                           // 000000009544: BFC60000
	s_barrier_signal -1                                        // 000000009548: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000954C: BF94FFFF
	v_dual_mov_b32 v3, 0 :: v_dual_mov_b32 v6, 8               // 000000009550: CA100080 03060088
	s_wait_kmcnt 0x0                                           // 000000009558: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 00000000955C: EE050006 00010001 00000000
	s_load_b32 s0, s[2:3], 0x0                                 // 000000009568: F4000001 F8000000
	s_wait_kmcnt 0x0                                           // 000000009570: BFC70000
	v_mov_b32_e32 v2, s0                                       // 000000009574: 7E040200
	s_wait_loadcnt 0x0                                         // 000000009578: BFC00000
	ds_inc_rtn_u64 v[4:5], v3, v[2:3]                          // 00000000957C: D98C0000 04000203
	ds_max_num_rtn_f32 v7, v6, v1                              // 000000009584: D8CC0000 07000106
	s_wait_dscnt 0x0                                           // 00000000958C: BFC60000
	s_clause 0x1                                               // 000000009590: BF850001
	global_store_b32 v0, v4, s[4:5] scale_offset               // 000000009594: EE068004 02010000 00000000
	global_store_b32 v0, v7, s[4:5] offset:1024 scale_offset   // 0000000095A0: EE068004 03810000 00040000
	s_wait_storecnt 0x0                                        // 0000000095AC: BFC10000
	s_barrier_signal -1                                        // 0000000095B0: BE804EC1
	s_barrier_wait 0xffff                                      // 0000000095B4: BF94FFFF
	s_wait_xcnt 0x0                                            // 0000000095B8: BFC50000
	s_and_saveexec_b32 s0, vcc_lo                              // 0000000095BC: BE80206A
	s_cbranch_execz 8                                          // 0000000095C0: BFA50008 <ds_contention+0xe4>
	ds_load_b64 v[0:1], v3                                     // 0000000095C4: D9D80000 00000003
	ds_load_b32 v2, v3 offset:8                                // 0000000095CC: D8D80008 02000003
	s_wait_dscnt 0x0                                           // 0000000095D4: BFC60000
	global_store_b96 v3, v[0:2], s[4:5] offset:2048            // 0000000095D8: EE070004 00000000 00080003
	s_endpgm                                                   // 0000000095E4: BFB00000
	s_nop 0                                                    // 0000000095E8: BF800000
	s_nop 0                                                    // 0000000095EC: BF800000
	s_nop 0                                                    // 0000000095F0: BF800000
	s_nop 0                                                    // 0000000095F4: BF800000
	s_nop 0                                                    // 0000000095F8: BF800000
	s_nop 0                                                    // 0000000095FC: BF800000

0000000000009600 <permutes>:
	s_load_b32 s4, s[0:1], 0x2c                                // 000000009600: F4000100 F800002C
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 000000009608: 9302FF72 0004000C
	s_and_b32 s5, ttmp6, 15                                    // 000000009610: 8B058F72
	s_add_co_i32 s6, s2, 1                                     // 000000009614: 81068102
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009618: B887199C
	s_mul_i32 s6, ttmp9, s6                                    // 00000000961C: 96060675
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009620: F4002080 F8000010
	s_add_co_i32 s5, s5, s6                                    // 000000009628: 81050605
	v_mov_b32_e32 v4, 0x5555                                   // 00000000962C: 7E0802FF 00005555
	s_wait_kmcnt 0x0                                           // 000000009634: BFC70000
	s_and_b32 s4, s4, 0xffff                                   // 000000009638: 8B04FF04 0000FFFF
	s_cmp_eq_u32 s7, 0                                         // 000000009640: BF068007
	s_cselect_b32 s5, ttmp9, s5                                // 000000009644: 98050575
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009648: BF870009
	v_mad_u32 v2, s5, s4, v0                                   // 00000000964C: D6350002 04000805
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009654: F4004100 F8000000
	global_load_b32 v6, v2, s[2:3] scale_offset                // 00000000965C: EE050002 00010006 00000002
	s_wait_loadcnt 0x0                                         // 000000009668: BFC00000
	v_ashrrev_i32_e32 v3, 31, v2                               // 00000000966C: 3406049F
	s_wait_kmcnt 0x0                                           // 000000009670: BFC70000
	global_load_b32 v1, v2, s[6:7] scale_offset                // 000000009674: EE050006 00010001 00000002
	s_wait_loadcnt 0x0                                         // 000000009680: BFC00000
	v_and_b32_e32 v5, 1, v1                                    // 000000009684: 360A0281
	v_mov_b32_e32 v1, 0x5555                                   // 000000009688: 7E0202FF 00005555
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009690: BF870002
	v_cmp_eq_u32_e32 vcc_lo, 1, v5                             // 000000009694: 7C940A81
	v_mov_b32_e32 v5, 0x5555                                   // 000000009698: 7E0A02FF 00005555
	s_and_saveexec_b32 s2, vcc_lo                              // 0000000096A0: BE82206A
	s_cbranch_execz 15                                         // 0000000096A4: BFA5000F <permutes+0xe4>
	v_mad_u32_u24 v1, v0, 20, 12                               // 0000000096A8: D60B0001 02312900
	v_mad_u32_u24 v0, v0, 28, 4                                // 0000000096B0: D60B0000 02113900
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 0000000096B8: BF870112
	v_and_b32_e32 v1, 0x7c, v1                                 // 0000000096BC: 360202FF 0000007C
	v_and_b32_e32 v0, 0x7c, v0                                 // 0000000096C4: 360000FF 0000007C
	ds_permute_b32 v1, v1, v6                                  // 0000000096CC: DAC80000 01000601
	ds_bpermute_b32 v4, v0, v6                                 // 0000000096D4: DACC0000 04000600
	ds_bpermute_fi_b32 v5, v0, v6                              // 0000000096DC: DB340000 05000600
	s_or_b32 exec_lo, exec_lo, s2                              // 0000000096E4: 8C7E027E
	s_load_b32 s0, s[0:1], 0x18                                // 0000000096E8: F4000000 F8000018
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[4:5]                   // 0000000096F0: D6520006 00110502
	s_wait_kmcnt 0x0                                           // 0000000096F8: BFC70000
	s_ashr_i32 s1, s0, 31                                      // 0000000096FC: 86019F00
	v_add3_u32 v0, s0, s0, v2                                  // 000000009700: D6550000 04080000
	s_delay_alu instid0(VALU_DEP_2)                            // 000000009708: BF870002
	v_lshl_add_u64 v[8:9], s[0:1], 2, v[6:7]                   // 00000000970C: D6520008 04190400
	s_wait_dscnt 0x2                                           // 000000009714: BFC60002
	global_store_b32 v[6:7], v1, off                           // 000000009718: EE06807C 00800000 00000006
	s_wait_dscnt 0x1                                           // 000000009724: BFC60001
	global_store_b32 v[8:9], v4, off                           // 000000009728: EE06807C 02000000 00000008
	s_wait_dscnt 0x0                                           // 000000009734: BFC60000
	global_store_b32 v0, v5, s[4:5] scale_offset               // 000000009738: EE068004 02810000 00000000
	s_endpgm                                                   // 000000009744: BFB00000
	s_nop 0                                                    // 000000009748: BF800000
	s_nop 0                                                    // 00000000974C: BF800000
	s_nop 0                                                    // 000000009750: BF800000
	s_nop 0                                                    // 000000009754: BF800000
	s_nop 0                                                    // 000000009758: BF800000
	s_nop 0                                                    // 00000000975C: BF800000
	s_nop 0                                                    // 000000009760: BF800000
	s_nop 0                                                    // 000000009764: BF800000
	s_nop 0                                                    // 000000009768: BF800000
	s_nop 0                                                    // 00000000976C: BF800000
	s_nop 0                                                    // 000000009770: BF800000
	s_nop 0                                                    // 000000009774: BF800000
	s_nop 0                                                    // 000000009778: BF800000
	s_nop 0                                                    // 00000000977C: BF800000
	s_nop 0                                                    // 000000009780: BF800000
	s_nop 0                                                    // 000000009784: BF800000
	s_nop 0                                                    // 000000009788: BF800000
	s_nop 0                                                    // 00000000978C: BF800000
	s_nop 0                                                    // 000000009790: BF800000
	s_nop 0                                                    // 000000009794: BF800000
	s_nop 0                                                    // 000000009798: BF800000
	s_nop 0                                                    // 00000000979C: BF800000
	s_nop 0                                                    // 0000000097A0: BF800000
	s_nop 0                                                    // 0000000097A4: BF800000
	s_nop 0                                                    // 0000000097A8: BF800000
	s_nop 0                                                    // 0000000097AC: BF800000
	s_nop 0                                                    // 0000000097B0: BF800000
	s_nop 0                                                    // 0000000097B4: BF800000
	s_nop 0                                                    // 0000000097B8: BF800000
	s_nop 0                                                    // 0000000097BC: BF800000
	s_nop 0                                                    // 0000000097C0: BF800000
	s_nop 0                                                    // 0000000097C4: BF800000
	s_nop 0                                                    // 0000000097C8: BF800000
	s_nop 0                                                    // 0000000097CC: BF800000
	s_nop 0                                                    // 0000000097D0: BF800000
	s_nop 0                                                    // 0000000097D4: BF800000
	s_nop 0                                                    // 0000000097D8: BF800000
	s_nop 0                                                    // 0000000097DC: BF800000
	s_nop 0                                                    // 0000000097E0: BF800000
	s_nop 0                                                    // 0000000097E4: BF800000
	s_nop 0                                                    // 0000000097E8: BF800000
	s_nop 0                                                    // 0000000097EC: BF800000
	s_nop 0                                                    // 0000000097F0: BF800000
	s_nop 0                                                    // 0000000097F4: BF800000
	s_nop 0                                                    // 0000000097F8: BF800000
	s_nop 0                                                    // 0000000097FC: BF800000

0000000000009800 <ds_tr6>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009800: F4004100 F8000000
	s_mov_b32 s2, exec_lo                                      // 000000009808: BE82007E
	v_cmpx_gt_u32_e32 0x300, v0                                // 00000000980C: 7D9800FF 00000300
	s_cbranch_execz 199                                        // 000000009814: BFA500C7 <ds_tr6+0x334>
	s_wait_xcnt 0x0                                            // 000000009818: BFC50000
	s_load_b32 s0, s[0:1], 0x2c                                // 00000000981C: F4000000 F800002C
	v_cmp_ne_u32_e32 vcc_lo, 0x2ff, v0                         // 000000009824: 7C9A00FF 000002FF
	v_mov_b32_e32 v1, v0                                       // 00000000982C: 7E020300
	s_wait_xcnt 0x0                                            // 000000009830: BFC50000
	s_mov_b32 s1, -1                                           // 000000009834: BE8100C1
	s_wait_kmcnt 0x0                                           // 000000009838: BFC70000
	s_and_b32 s3, s0, 0xffff                                   // 00000000983C: 8B03FF00 0000FFFF
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_1) | instid1(SALU_CYCLE_1)// 000000009844: BF8704A9
	s_cmp_eq_u32 s3, 1                                         // 000000009848: BF068103
	s_cselect_b32 s0, -1, 0                                    // 00000000984C: 980080C1
	s_and_b32 s8, vcc_lo, s0                                   // 000000009850: 8B08006A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009854: BF870009
	s_and_saveexec_b32 s0, s8                                  // 000000009858: BE802008
	s_cbranch_execz 154                                        // 00000000985C: BFA5009A <ds_tr6+0x2c8>
	v_sub_nc_u32_e32 v1, 0x2fe, v0                             // 000000009860: 4C0200FF 000002FE
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_2)// 000000009868: BF870121
	v_lshrrev_b32_e32 v2, 1, v1                                // 00000000986C: 32040281
	v_cmp_lt_u32_e32 vcc_lo, 13, v1                            // 000000009870: 7C92028D
	v_dual_mov_b32 v2, 0 :: v_dual_add_nc_u32 v1, 1, v2        // 000000009874: CA200080 02000481
	s_and_saveexec_b32 s1, vcc_lo                              // 00000000987C: BE81206A
	s_cbranch_execz 105                                        // 000000009880: BFA50069 <ds_tr6+0x228>
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009884: BF870001
	v_dual_lshlrev_b32 v5, 2, v0 :: v_dual_bitop2_b32 v4, -8, v1 bitop3:0x40// 000000009888: CF452082 000000C8 04400105
	v_mov_b32_e32 v3, 0                                        // 000000009894: 7E060280
	s_mov_b32 s8, 0                                            // 000000009898: BE880080
	s_mov_b32 s9, 0                                            // 00000000989C: BE890080
	s_delay_alu instid0(VALU_DEP_1) | instid1(SALU_CYCLE_1)    // 0000000098A0: BF870481
	v_dual_mov_b32 v7, v3 :: v_dual_add_nc_u32 v2, s9, v0      // 0000000098A4: CA200103 07020009
	v_dual_mov_b32 v17, v3 :: v_dual_mov_b32 v9, v3            // 0000000098AC: CF208103 00000103 09000011
	s_delay_alu instid0(VALU_DEP_2)                            // 0000000098B8: BF870002
	v_dual_mov_b32 v11, v3 :: v_dual_add_nc_u32 v6, 2, v2      // 0000000098BC: CA200103 0B060482
	v_dual_add_nc_u32 v8, 4, v2 :: v_dual_add_nc_u32 v10, 6, v2// 0000000098C4: CF410084 00020086 0A000208
	v_dual_mov_b32 v13, v3 :: v_dual_mov_b32 v15, v3           // 0000000098D0: CF208103 00000103 0F00000D
	v_dual_add_nc_u32 v12, 8, v2 :: v_dual_add_nc_u32 v14, 10, v2// 0000000098DC: CF410088 0002008A 0E00020C
	v_lshl_add_u64 v[18:19], v[2:3], 2, s[6:7]                 // 0000000098E8: D6520012 00190502
	v_dual_add_nc_u32 v16, 12, v2 :: v_dual_add_nc_u32 v2, 14, v2// 0000000098F0: CF41008C 0002008E 02000210
	v_lshl_add_u64 v[6:7], v[6:7], 2, s[6:7]                   // 0000000098FC: D6520006 00190506
	v_lshl_add_u64 v[8:9], v[8:9], 2, s[6:7]                   // 000000009904: D6520008 00190508
	v_lshl_add_u64 v[10:11], v[10:11], 2, s[6:7]               // 00000000990C: D652000A 0019050A
	v_lshl_add_u64 v[12:13], v[12:13], 2, s[6:7]               // 000000009914: D652000C 0019050C
	v_lshl_add_u64 v[14:15], v[14:15], 2, s[6:7]               // 00000000991C: D652000E 0019050E
	v_lshl_add_u64 v[16:17], v[16:17], 2, s[6:7]               // 000000009924: D6520010 00190510
	v_lshl_add_u64 v[20:21], v[2:3], 2, s[6:7]                 // 00000000992C: D6520014 00190502
	s_clause 0x7                                               // 000000009934: BF850007
	global_load_b64 v[22:23], v[18:19], off                    // 000000009938: EE05407C 00000016 00000012
	global_load_b64 v[24:25], v[6:7], off                      // 000000009944: EE05407C 00000018 00000006
	global_load_b64 v[26:27], v[8:9], off                      // 000000009950: EE05407C 0000001A 00000008
	global_load_b64 v[28:29], v[10:11], off                    // 00000000995C: EE05407C 0000001C 0000000A
	global_load_b64 v[30:31], v[12:13], off                    // 000000009968: EE05407C 0000001E 0000000C
	global_load_b64 v[32:33], v[14:15], off                    // 000000009974: EE05407C 00000020 0000000E
	global_load_b64 v[34:35], v[16:17], off                    // 000000009980: EE05407C 00000022 00000010
	global_load_b64 v[36:37], v[20:21], off                    // 00000000998C: EE05407C 00000024 00000014
	s_add_co_i32 s9, s9, 16                                    // 000000009998: 81099009
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000999C: BF870009
	v_dual_add_nc_u32 v4, -8, v4 :: v_dual_mov_b32 v2, s9      // 0000000099A0: CF4080C8 00040009 02000004
	s_wait_loadcnt 0x7                                         // 0000000099AC: BFC00007
	ds_store_2addr_b32 v5, v22, v23 offset1:1                  // 0000000099B0: D8380100 00171605
	s_wait_loadcnt 0x6                                         // 0000000099B8: BFC00006
	ds_store_2addr_b32 v5, v24, v25 offset0:2 offset1:3        // 0000000099BC: D8380302 00191805
	s_wait_loadcnt 0x5                                         // 0000000099C4: BFC00005
	ds_store_2addr_b32 v5, v26, v27 offset0:4 offset1:5        // 0000000099C8: D8380504 001B1A05
	s_wait_loadcnt 0x4                                         // 0000000099D0: BFC00004
	ds_store_2addr_b32 v5, v28, v29 offset0:6 offset1:7        // 0000000099D4: D8380706 001D1C05
	s_wait_loadcnt 0x3                                         // 0000000099DC: BFC00003
	ds_store_2addr_b32 v5, v30, v31 offset0:8 offset1:9        // 0000000099E0: D8380908 001F1E05
	s_wait_loadcnt 0x2                                         // 0000000099E8: BFC00002
	ds_store_2addr_b32 v5, v32, v33 offset0:10 offset1:11      // 0000000099EC: D8380B0A 00212005
	s_wait_loadcnt 0x1                                         // 0000000099F4: BFC00001
	ds_store_2addr_b32 v5, v34, v35 offset0:12 offset1:13      // 0000000099F8: D8380D0C 00232205
	s_wait_loadcnt 0x0                                         // 000000009A00: BFC00000
	ds_store_2addr_b32 v5, v36, v37 offset0:14 offset1:15      // 000000009A04: D8380F0E 00252405
	v_cmp_eq_u32_e32 vcc_lo, 0, v4                             // 000000009A0C: 7C940880
	v_add_nc_u32_e32 v5, 64, v5                                // 000000009A10: 4A0A0AC0
	s_or_b32 s8, vcc_lo, s8                                    // 000000009A14: 8C08086A
	s_wait_xcnt 0x0                                            // 000000009A18: BFC50000
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 000000009A1C: 917E087E
	s_cbranch_execnz 65439                                     // 000000009A20: BFA6FF9F <ds_tr6+0xa0>
	s_or_b32 exec_lo, exec_lo, s8                              // 000000009A24: 8C7E087E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009A28: BF870099
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009A2C: 8C7E017E
	v_and_b32_e32 v1, 7, v1                                    // 000000009A30: 36020287
	s_mov_b32 s8, 0                                            // 000000009A34: BE880080
	s_mov_b32 s1, exec_lo                                      // 000000009A38: BE81007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009A3C: BF870001
	v_cmpx_ne_u32_e32 0, v1                                    // 000000009A40: 7D9A0280
	s_cbranch_execz 23                                         // 000000009A44: BFA50017 <ds_tr6+0x2a4>
	v_dual_add_nc_u32 v2, v0, v2 :: v_dual_lshlrev_b32 v1, 2, v1// 000000009A48: CF411100 00020082 01000102
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009A54: BF870001
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v4, 2, v2       // 000000009A58: CA220080 03040482
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_3)// 000000009A60: BF870191
	v_lshl_add_u64 v[6:7], v[2:3], 2, s[6:7]                   // 000000009A64: D6520006 00190502
	v_dual_add_nc_u32 v1, -4, v1 :: v_dual_add_nc_u32 v2, 2, v2// 000000009A6C: CF4100C4 00010082 02000201
	global_load_b64 v[6:7], v[6:7], off                        // 000000009A78: EE05407C 00000006 00000006
	v_cmp_eq_u32_e32 vcc_lo, 0, v1                             // 000000009A84: 7C940280
	s_or_b32 s8, vcc_lo, s8                                    // 000000009A88: 8C08086A
	s_wait_loadcnt 0x0                                         // 000000009A8C: BFC00000
	ds_store_2addr_b32 v4, v6, v7 offset1:1                    // 000000009A90: D8380100 00070604
	v_add_nc_u32_e32 v4, 8, v4                                 // 000000009A98: 4A080888
	s_and_not1_b32 exec_lo, exec_lo, s8                        // 000000009A9C: 917E087E
	s_cbranch_execnz 65519                                     // 000000009AA0: BFA6FFEF <ds_tr6+0x260>
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009AA4: 8C7E017E
	v_sub_nc_u32_e32 v1, 0x300, v0                             // 000000009AA8: 4C0200FF 00000300
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009AB0: BF870091
	v_and_b32_e32 v2, 0x3fe, v1                                // 000000009AB4: 360402FF 000003FE
	v_cmp_ne_u32_e32 vcc_lo, v1, v2                            // 000000009ABC: 7C9A0501
	v_add_nc_u32_e32 v1, v0, v2                                // 000000009AC0: 4A020500
	s_or_not1_b32 s1, vcc_lo, exec_lo                          // 000000009AC4: 92017E6A
	s_or_b32 exec_lo, exec_lo, s0                              // 000000009AC8: 8C7E007E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009ACC: BF870009
	s_and_b32 exec_lo, exec_lo, s1                             // 000000009AD0: 8B7E017E
	s_cbranch_execz 23                                         // 000000009AD4: BFA50017 <ds_tr6+0x334>
	v_dual_mov_b32 v3, 0 :: v_dual_lshlrev_b32 v2, 2, v1       // 000000009AD8: CA220080 03020282
	s_mov_b32 s1, 0                                            // 000000009AE0: BE810080
	s_lshl_b32 s0, s3, 2                                       // 000000009AE4: 84008203
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009AE8: BF870001
	v_add_nc_u64_e32 v[4:5], s[6:7], v[2:3]                    // 000000009AEC: 50080406
	s_mov_b32 s6, s1                                           // 000000009AF0: BE860001
	global_load_b32 v3, v[4:5], off                            // 000000009AF4: EE05007C 00000003 00000004
	v_add_nc_u32_e32 v1, s3, v1                                // 000000009B00: 4A020203
	s_wait_xcnt 0x0                                            // 000000009B04: BFC50000
	v_add_nc_u64_e32 v[4:5], s[0:1], v[4:5]                    // 000000009B08: 50080800
	s_wait_loadcnt 0x0                                         // 000000009B0C: BFC00000
	ds_store_b32 v2, v3                                        // 000000009B10: D8340000 00000302
	v_add_nc_u32_e32 v2, s0, v2                                // 000000009B18: 4A040400
	v_cmp_lt_u32_e32 vcc_lo, 0x2ff, v1                         // 000000009B1C: 7C9202FF 000002FF
	s_or_b32 s6, vcc_lo, s6                                    // 000000009B24: 8C06066A
	s_delay_alu instid0(SALU_CYCLE_1)                          // 000000009B28: BF870009
	s_and_not1_b32 exec_lo, exec_lo, s6                        // 000000009B2C: 917E067E
	s_cbranch_execnz 65520                                     // 000000009B30: BFA6FFF0 <ds_tr6+0x2f4>
	s_or_b32 exec_lo, exec_lo, s2                              // 000000009B34: 8C7E027E
	v_mul_u32_u24_e32 v1, 5, v0                                // 000000009B38: 16020085
	v_mul_u32_u24_e32 v0, 3, v0                                // 000000009B3C: 16000083
	s_wait_dscnt 0x0                                           // 000000009B40: BFC60000
	s_barrier_signal -1                                        // 000000009B44: BE804EC1
	s_barrier_wait 0xffff                                      // 000000009B48: BF94FFFF
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 000000009B4C: BF870091
	v_dual_lshlrev_b32 v3, 2, v0 :: v_dual_bitop2_b32 v1, 31, v1 bitop3:0x40// 000000009B50: CF452082 0000009F 01400103
	v_mul_u32_u24_e32 v1, 12, v1                               // 000000009B5C: 1602028C
	ds_load_tr6_b96 v[0:2], v1                                 // 000000009B60: DBEC0000 00000001
	s_wait_dscnt 0x0                                           // 000000009B68: BFC60000
	s_wait_kmcnt 0x0                                           // 000000009B6C: BFC70000
	global_store_b96 v3, v[0:2], s[4:5]                        // 000000009B70: EE070004 00000000 00000003
	s_endpgm                                                   // 000000009B7C: BFB00000
	s_nop 0                                                    // 000000009B80: BF800000
	s_nop 0                                                    // 000000009B84: BF800000
	s_nop 0                                                    // 000000009B88: BF800000
	s_nop 0                                                    // 000000009B8C: BF800000
	s_nop 0                                                    // 000000009B90: BF800000
	s_nop 0                                                    // 000000009B94: BF800000
	s_nop 0                                                    // 000000009B98: BF800000
	s_nop 0                                                    // 000000009B9C: BF800000
	s_nop 0                                                    // 000000009BA0: BF800000
	s_nop 0                                                    // 000000009BA4: BF800000
	s_nop 0                                                    // 000000009BA8: BF800000
	s_nop 0                                                    // 000000009BAC: BF800000
	s_nop 0                                                    // 000000009BB0: BF800000
	s_nop 0                                                    // 000000009BB4: BF800000
	s_nop 0                                                    // 000000009BB8: BF800000
	s_nop 0                                                    // 000000009BBC: BF800000
	s_nop 0                                                    // 000000009BC0: BF800000
	s_nop 0                                                    // 000000009BC4: BF800000
	s_nop 0                                                    // 000000009BC8: BF800000
	s_nop 0                                                    // 000000009BCC: BF800000
	s_nop 0                                                    // 000000009BD0: BF800000
	s_nop 0                                                    // 000000009BD4: BF800000
	s_nop 0                                                    // 000000009BD8: BF800000
	s_nop 0                                                    // 000000009BDC: BF800000
	s_nop 0                                                    // 000000009BE0: BF800000
	s_nop 0                                                    // 000000009BE4: BF800000
	s_nop 0                                                    // 000000009BE8: BF800000
	s_nop 0                                                    // 000000009BEC: BF800000
	s_nop 0                                                    // 000000009BF0: BF800000
	s_nop 0                                                    // 000000009BF4: BF800000
	s_nop 0                                                    // 000000009BF8: BF800000
	s_nop 0                                                    // 000000009BFC: BF800000

0000000000009c00 <atomic_inc_dec_x2>:
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009C00: F4004100 F8000000
	v_dual_mov_b32 v7, 0 :: v_dual_lshlrev_b32 v6, 3, v0       // 000000009C08: CA220080 07060083
	s_wait_xcnt 0x0                                            // 000000009C10: BFC50000
	s_load_b64 s[0:1], s[0:1], 0x10                            // 000000009C14: F4002000 F8000010
	s_wait_kmcnt 0x0                                           // 000000009C1C: BFC70000
	global_load_b32 v1, v6, s[6:7]                             // 000000009C20: EE050006 00000001 00000006
	v_add_nc_u64_e32 v[4:5], s[4:5], v[6:7]                    // 000000009C2C: 50080C04
	s_wait_loadcnt 0x0                                         // 000000009C30: BFC00000
	s_clause 0x1                                               // 000000009C34: BF850001
	global_store_b32 v6, v1, s[4:5]                            // 000000009C38: EE068004 00800000 00000006
	global_load_b32 v1, v6, s[6:7] offset:4                    // 000000009C44: EE050006 00000001 00000406
	s_wait_loadcnt 0x0                                         // 000000009C50: BFC00000
	global_store_b32 v6, v1, s[4:5] offset:4                   // 000000009C54: EE068004 00800000 00000406
	global_load_b64 v[2:3], v0, s[0:1] scale_offset            // 000000009C60: EE054000 00010002 00000000
	s_wait_xcnt 0x0                                            // 000000009C6C: BFC50000
	s_mov_b32 s0, exec_lo                                      // 000000009C70: BE80007E
	v_cmpx_lt_u32_e32 63, v0                                   // 000000009C74: 7D9200BF
	s_xor_b32 s0, exec_lo, s0                                  // 000000009C78: 8D00007E
	s_cbranch_execnz 8                                         // 000000009C7C: BFA60008 <atomic_inc_dec_x2+0xa0>
	s_and_not1_saveexec_b32 s0, s0                             // 000000009C80: BE803000
	s_cbranch_execnz 33                                        // 000000009C84: BFA60021 <atomic_inc_dec_x2+0x10c>
	s_or_b32 exec_lo, exec_lo, s0                              // 000000009C88: 8C7E007E
	s_wait_loadcnt 0x0                                         // 000000009C8C: BFC00000
	global_store_b64 v[4:5], v[2:3], off offset:2048           // 000000009C90: EE06C07C 01000000 00080004
	s_endpgm                                                   // 000000009C9C: BFB00000
	s_mov_b32 s1, exec_lo                                      // 000000009CA0: BE81007E
	v_cmpx_lt_u32_e32 0x7f, v0                                 // 000000009CA4: 7D9200FF 0000007F
	s_xor_b32 s1, exec_lo, s1                                  // 000000009CAC: 8D01017E
	s_cbranch_execz 10                                         // 000000009CB0: BFA5000A <atomic_inc_dec_x2+0xdc>
	s_and_b32 s5, s5, 0x1ffffff                                // 000000009CB4: 8B05FF05 01FFFFFF
	s_mov_b32 s7, 0                                            // 000000009CBC: BE870080
	s_mov_b32 s6, 16                                           // 000000009CC0: BE860090
	s_wait_loadcnt 0x0                                         // 000000009CC4: BFC00000
	buffer_atomic_inc_u64 v[2:3], v6, s[4:7], null offen th:TH_ATOMIC_RETURN// 000000009CC8: C413007C 40900802 00000006
	s_wait_loadcnt 0x0                                         // 000000009CD4: BFC00000
	s_wait_storecnt 0x0                                        // 000000009CD8: BFC10000
	s_and_not1_saveexec_b32 s1, s1                             // 000000009CDC: BE813001
	s_cbranch_execz 7                                          // 000000009CE0: BFA50007 <atomic_inc_dec_x2+0x100>
	s_wait_loadcnt 0x0                                         // 000000009CE4: BFC00000
	flat_atomic_dec_u64 v[2:3], v[4:5], v[2:3] th:TH_ATOMIC_RETURN// 000000009CE8: EC13407C 01100002 00000004
	s_wait_loadcnt 0x0                                         // 000000009CF4: BFC00000
	s_wait_storecnt 0x0                                        // 000000009CF8: BFC10000
	s_wait_dscnt 0x0                                           // 000000009CFC: BFC60000
	s_or_b32 exec_lo, exec_lo, s1                              // 000000009D00: 8C7E017E
	s_and_not1_saveexec_b32 s0, s0                             // 000000009D04: BE803000
	s_cbranch_execz 65503                                      // 000000009D08: BFA5FFDF <atomic_inc_dec_x2+0x88>
	s_wait_loadcnt 0x0                                         // 000000009D0C: BFC00000
	global_atomic_inc_u64 v[2:3], v[4:5], v[2:3], off th:TH_ATOMIC_RETURN// 000000009D10: EE13007C 01100002 00000004
	s_wait_loadcnt 0x0                                         // 000000009D1C: BFC00000
	s_wait_storecnt 0x0                                        // 000000009D20: BFC10000
	s_or_b32 exec_lo, exec_lo, s0                              // 000000009D24: 8C7E007E
	global_store_b64 v[4:5], v[2:3], off offset:2048           // 000000009D28: EE06C07C 01000000 00080004
	s_endpgm                                                   // 000000009D34: BFB00000
	s_nop 0                                                    // 000000009D38: BF800000
	s_nop 0                                                    // 000000009D3C: BF800000
	s_nop 0                                                    // 000000009D40: BF800000
	s_nop 0                                                    // 000000009D44: BF800000
	s_nop 0                                                    // 000000009D48: BF800000
	s_nop 0                                                    // 000000009D4C: BF800000
	s_nop 0                                                    // 000000009D50: BF800000
	s_nop 0                                                    // 000000009D54: BF800000
	s_nop 0                                                    // 000000009D58: BF800000
	s_nop 0                                                    // 000000009D5C: BF800000
	s_nop 0                                                    // 000000009D60: BF800000
	s_nop 0                                                    // 000000009D64: BF800000
	s_nop 0                                                    // 000000009D68: BF800000
	s_nop 0                                                    // 000000009D6C: BF800000
	s_nop 0                                                    // 000000009D70: BF800000
	s_nop 0                                                    // 000000009D74: BF800000
	s_nop 0                                                    // 000000009D78: BF800000
	s_nop 0                                                    // 000000009D7C: BF800000
	s_nop 0                                                    // 000000009D80: BF800000
	s_nop 0                                                    // 000000009D84: BF800000
	s_nop 0                                                    // 000000009D88: BF800000
	s_nop 0                                                    // 000000009D8C: BF800000
	s_nop 0                                                    // 000000009D90: BF800000
	s_nop 0                                                    // 000000009D94: BF800000
	s_nop 0                                                    // 000000009D98: BF800000
	s_nop 0                                                    // 000000009D9C: BF800000
	s_nop 0                                                    // 000000009DA0: BF800000
	s_nop 0                                                    // 000000009DA4: BF800000
	s_nop 0                                                    // 000000009DA8: BF800000
	s_nop 0                                                    // 000000009DAC: BF800000
	s_nop 0                                                    // 000000009DB0: BF800000
	s_nop 0                                                    // 000000009DB4: BF800000
	s_nop 0                                                    // 000000009DB8: BF800000
	s_nop 0                                                    // 000000009DBC: BF800000
	s_nop 0                                                    // 000000009DC0: BF800000
	s_nop 0                                                    // 000000009DC4: BF800000
	s_nop 0                                                    // 000000009DC8: BF800000
	s_nop 0                                                    // 000000009DCC: BF800000
	s_nop 0                                                    // 000000009DD0: BF800000
	s_nop 0                                                    // 000000009DD4: BF800000
	s_nop 0                                                    // 000000009DD8: BF800000
	s_nop 0                                                    // 000000009DDC: BF800000
	s_nop 0                                                    // 000000009DE0: BF800000
	s_nop 0                                                    // 000000009DE4: BF800000
	s_nop 0                                                    // 000000009DE8: BF800000
	s_nop 0                                                    // 000000009DEC: BF800000
	s_nop 0                                                    // 000000009DF0: BF800000
	s_nop 0                                                    // 000000009DF4: BF800000
	s_nop 0                                                    // 000000009DF8: BF800000
	s_nop 0                                                    // 000000009DFC: BF800000

0000000000009e00 <atomic_inc_x2_contention>:
	s_clause 0x2                                               // 000000009E00: BF850002
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009E04: F4002080 F8000010
	s_load_b32 s6, s[0:1], 0x2c                                // 000000009E0C: F4000180 F800002C
	s_load_b64 s[4:5], s[0:1], 0x0                             // 000000009E14: F4002100 F8000000
	s_getreg_b32 s7, hwreg(HW_REG_IB_STS2, 6, 4)               // 000000009E1C: B887199C
	s_wait_kmcnt 0x0                                           // 000000009E20: BFC70000
	s_load_b64 s[0:1], s[2:3], 0x0                             // 000000009E24: F4002001 F8000000
	s_wait_xcnt 0x0                                            // 000000009E2C: BFC50000
	s_bfe_u32 s2, ttmp6, 0x4000c                               // 000000009E30: 9302FF72 0004000C
	s_and_b32 s3, s6, 0xffff                                   // 000000009E38: 8B03FF06 0000FFFF
	s_add_co_i32 s2, s2, 1                                     // 000000009E40: 81028102
	s_and_b32 s6, ttmp6, 15                                    // 000000009E44: 8B068F72
	s_mul_i32 s2, ttmp9, s2                                    // 000000009E48: 96020275
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(SKIP_2) | instid1(SALU_CYCLE_1)// 000000009E4C: BF8704B9
	s_add_co_i32 s6, s6, s2                                    // 000000009E50: 81060206
	s_cmp_eq_u32 s7, 0                                         // 000000009E54: BF068007
	s_cselect_b32 s2, ttmp9, s6                                // 000000009E58: 98020675
	v_mad_u32 v4, s2, s3, v0                                   // 000000009E5C: D6350004 04000602
	v_mov_b64_e32 v[0:1], s[4:5]                               // 000000009E64: 7E003A04
	s_wait_kmcnt 0x0                                           // 000000009E68: BFC70000
	v_mov_b64_e32 v[2:3], s[0:1]                               // 000000009E6C: 7E043A00
	global_atomic_inc_u64 v[0:1], v[0:1], v[2:3], off th:TH_ATOMIC_RETURN// 000000009E70: EE13007C 01100000 00000000
	s_wait_loadcnt 0x0                                         // 000000009E7C: BFC00000
	s_wait_storecnt 0x0                                        // 000000009E80: BFC10000
	global_store_b32 v4, v0, s[4:5] offset:8 scale_offset      // 000000009E84: EE068004 00010000 00000804
	s_endpgm                                                   // 000000009E90: BFB00000
	s_nop 0                                                    // 000000009E94: BF800000
	s_nop 0                                                    // 000000009E98: BF800000
	s_nop 0                                                    // 000000009E9C: BF800000
	s_nop 0                                                    // 000000009EA0: BF800000
	s_nop 0                                                    // 000000009EA4: BF800000
	s_nop 0                                                    // 000000009EA8: BF800000
	s_nop 0                                                    // 000000009EAC: BF800000
	s_nop 0                                                    // 000000009EB0: BF800000
	s_nop 0                                                    // 000000009EB4: BF800000
	s_nop 0                                                    // 000000009EB8: BF800000
	s_nop 0                                                    // 000000009EBC: BF800000
	s_nop 0                                                    // 000000009EC0: BF800000
	s_nop 0                                                    // 000000009EC4: BF800000
	s_nop 0                                                    // 000000009EC8: BF800000
	s_nop 0                                                    // 000000009ECC: BF800000
	s_nop 0                                                    // 000000009ED0: BF800000
	s_nop 0                                                    // 000000009ED4: BF800000
	s_nop 0                                                    // 000000009ED8: BF800000
	s_nop 0                                                    // 000000009EDC: BF800000
	s_nop 0                                                    // 000000009EE0: BF800000
	s_nop 0                                                    // 000000009EE4: BF800000
	s_nop 0                                                    // 000000009EE8: BF800000
	s_nop 0                                                    // 000000009EEC: BF800000
	s_nop 0                                                    // 000000009EF0: BF800000
	s_nop 0                                                    // 000000009EF4: BF800000
	s_nop 0                                                    // 000000009EF8: BF800000
	s_nop 0                                                    // 000000009EFC: BF800000

0000000000009f00 <atomics_gfx12>:
	s_clause 0x1                                               // 000000009F00: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 000000009F04: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 000000009F0C: F4002080 F8000010
	v_dual_mov_b32 v5, 0 :: v_dual_lshlrev_b32 v4, 2, v0       // 000000009F14: CA220080 05040082
	s_wait_xcnt 0x0                                            // 000000009F1C: BFC50000
	s_mov_b32 s0, exec_lo                                      // 000000009F20: BE80007E
	s_wait_kmcnt 0x0                                           // 000000009F24: BFC70000
	global_load_b32 v1, v0, s[6:7] scale_offset                // 000000009F28: EE050006 00010001 00000000
	v_add_nc_u64_e32 v[2:3], s[4:5], v[4:5]                    // 000000009F34: 50040804
	s_wait_xcnt 0x0                                            // 000000009F38: BFC50000
	s_mov_b32 s7, 0                                            // 000000009F3C: BE870080
	s_mov_b32 s6, 8                                            // 000000009F40: BE860088
	s_wait_loadcnt 0x0                                         // 000000009F44: BFC00000
	s_clause 0x1                                               // 000000009F48: BF850001
	global_store_b32 v0, v1, s[4:5] scale_offset               // 000000009F4C: EE068004 00810000 00000000
	global_load_b32 v1, v0, s[2:3] scale_offset                // 000000009F58: EE050002 00010001 00000000
	s_and_b32 s5, s5, 0x1ffffff                                // 000000009F64: 8B05FF05 01FFFFFF
	s_wait_xcnt 0x0                                            // 000000009F6C: BFC50000
	v_cmpx_lt_u32_e32 63, v0                                   // 000000009F70: 7D9200BF
	s_xor_b32 s0, exec_lo, s0                                  // 000000009F74: 8D00007E
	s_cbranch_execz 126                                        // 000000009F78: BFA5007E <atomics_gfx12+0x274>
	s_mov_b32 s1, exec_lo                                      // 000000009F7C: BE81007E
	v_cmpx_lt_u32_e32 0x7f, v0                                 // 000000009F80: 7D9200FF 0000007F
	s_xor_b32 s1, exec_lo, s1                                  // 000000009F88: 8D01017E
	s_cbranch_execz 58                                         // 000000009F8C: BFA5003A <atomics_gfx12+0x178>
	v_mov_b32_e32 v5, 0                                        // 000000009F90: 7E0A0280
	s_mov_b32 s2, exec_lo                                      // 000000009F94: BE82007E
	v_cmpx_gt_u32_e32 0xc0, v0                                 // 000000009F98: 7D9800FF 000000C0
	s_cbranch_execz 175                                        // 000000009FA0: BFA500AF <atomics_gfx12+0x360>
	v_and_b32_e32 v0, 3, v0                                    // 000000009FA4: 36000083
	s_mov_b32 s3, exec_lo                                      // 000000009FA8: BE83007E
	s_delay_alu instid0(VALU_DEP_1)                            // 000000009FAC: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 000000009FB0: 7D820081
	s_xor_b32 s3, exec_lo, s3                                  // 000000009FB4: 8D03037E
	s_cbranch_execz 21                                         // 000000009FB8: BFA50015 <atomics_gfx12+0x110>
	s_mov_b32 s8, exec_lo                                      // 000000009FBC: BE88007E
	v_cmpx_lt_i32_e32 2, v0                                    // 000000009FC0: 7D820082
	s_xor_b32 s8, exec_lo, s8                                  // 000000009FC4: 8D08087E
	s_cbranch_execz 7                                          // 000000009FC8: BFA50007 <atomics_gfx12+0xe8>
	s_wait_loadcnt 0x0                                         // 000000009FCC: BFC00000
	buffer_atomic_max_num_f32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 000000009FD0: C414807C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 000000009FDC: BFC00000
	s_wait_storecnt 0x0                                        // 000000009FE0: BFC10000
	v_mov_b32_e32 v5, v1                                       // 000000009FE4: 7E0A0301
	s_and_not1_saveexec_b32 s8, s8                             // 000000009FE8: BE883008
	s_cbranch_execz 7                                          // 000000009FEC: BFA50007 <atomics_gfx12+0x10c>
	s_wait_loadcnt 0x0                                         // 000000009FF0: BFC00000
	buffer_atomic_min_num_f32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 000000009FF4: C414407C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A000: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A004: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A008: 7E0A0301
	s_or_b32 exec_lo, exec_lo, s8                              // 00000000A00C: 8C7E087E
	s_and_not1_saveexec_b32 s3, s3                             // 00000000A010: BE833003
	s_cbranch_execz 21                                         // 00000000A014: BFA50015 <atomics_gfx12+0x16c>
	s_mov_b32 s8, exec_lo                                      // 00000000A018: BE88007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000A01C: 7D9A0081
	s_xor_b32 s8, exec_lo, s8                                  // 00000000A020: 8D08087E
	s_cbranch_execz 7                                          // 00000000A024: BFA50007 <atomics_gfx12+0x144>
	s_wait_loadcnt 0x0                                         // 00000000A028: BFC00000
	buffer_atomic_cond_sub_u32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A02C: C414007C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A038: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A03C: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A040: 7E0A0301
	s_and_not1_saveexec_b32 s8, s8                             // 00000000A044: BE883008
	s_cbranch_execz 7                                          // 00000000A048: BFA50007 <atomics_gfx12+0x168>
	s_wait_loadcnt 0x0                                         // 00000000A04C: BFC00000
	buffer_atomic_sub_clamp_u32 v1, v4, s[4:7], null offen th:TH_ATOMIC_RETURN// 00000000A050: C40DC07C 40900801 00000004
	s_wait_loadcnt 0x0                                         // 00000000A05C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A060: BFC10000
	v_mov_b32_e32 v5, v1                                       // 00000000A064: 7E0A0301
	s_or_b32 exec_lo, exec_lo, s8                              // 00000000A068: 8C7E087E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000A06C: BF870499
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000A070: 8C7E037E
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A074: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000A078: BE813001
	s_cbranch_execz 52                                         // 00000000A07C: BFA50034 <atomics_gfx12+0x250>
	v_and_b32_e32 v0, 3, v0                                    // 00000000A080: 36000083
	s_mov_b32 s2, exec_lo                                      // 00000000A084: BE82007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A088: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 00000000A08C: 7D820081
	s_xor_b32 s2, exec_lo, s2                                  // 00000000A090: 8D02027E
	s_cbranch_execz 21                                         // 00000000A094: BFA50015 <atomics_gfx12+0x1ec>
	s_mov_b32 s3, exec_lo                                      // 00000000A098: BE83007E
	v_cmpx_lt_i32_e32 2, v0                                    // 00000000A09C: 7D820082
	s_xor_b32 s3, exec_lo, s3                                  // 00000000A0A0: 8D03037E
	s_cbranch_execz 7                                          // 00000000A0A4: BFA50007 <atomics_gfx12+0x1c4>
	v_mov_b32_e32 v5, 0                                        // 00000000A0A8: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A0AC: BFC00000
	flat_atomic_max_num_f32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN // 00000000A0B0: EC14807C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A0BC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A0C0: BFC10000
	s_and_not1_saveexec_b32 s3, s3                             // 00000000A0C4: BE833003
	s_cbranch_execz 7                                          // 00000000A0C8: BFA50007 <atomics_gfx12+0x1e8>
	v_mov_b32_e32 v5, 0                                        // 00000000A0CC: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A0D0: BFC00000
	flat_atomic_min_num_f32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN // 00000000A0D4: EC14407C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A0E0: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A0E4: BFC10000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000A0E8: 8C7E037E
	s_and_not1_saveexec_b32 s2, s2                             // 00000000A0EC: BE823002
	s_cbranch_execz 21                                         // 00000000A0F0: BFA50015 <atomics_gfx12+0x248>
	s_mov_b32 s3, exec_lo                                      // 00000000A0F4: BE83007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000A0F8: 7D9A0081
	s_xor_b32 s3, exec_lo, s3                                  // 00000000A0FC: 8D03037E
	s_cbranch_execz 7                                          // 00000000A100: BFA50007 <atomics_gfx12+0x220>
	v_mov_b32_e32 v5, 0                                        // 00000000A104: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A108: BFC00000
	flat_atomic_cond_sub_u32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN// 00000000A10C: EC14007C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A118: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A11C: BFC10000
	s_and_not1_saveexec_b32 s3, s3                             // 00000000A120: BE833003
	s_cbranch_execz 7                                          // 00000000A124: BFA50007 <atomics_gfx12+0x244>
	v_mov_b32_e32 v5, 0                                        // 00000000A128: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A12C: BFC00000
	flat_atomic_sub_clamp_u32 v5, v[2:3], v1 th:TH_ATOMIC_RETURN// 00000000A130: EC0DC07C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A13C: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A140: BFC10000
	s_or_b32 exec_lo, exec_lo, s3                              // 00000000A144: 8C7E037E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A148: BF870009
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A14C: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1)                          // 00000000A150: BF870009
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A154: 8C7E017E
	s_and_not1_saveexec_b32 s0, s0                             // 00000000A158: BE803000
	s_cbranch_execnz 7                                         // 00000000A15C: BFA60007 <atomics_gfx12+0x27c>
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A160: 8C7E007E
	global_store_b32 v[2:3], v5, off offset:1024               // 00000000A164: EE06807C 02800000 00040002
	s_endpgm                                                   // 00000000A170: BFB00000
	s_and_not1_saveexec_b32 s0, s0                             // 00000000A174: BE803000
	s_cbranch_execz 65529                                      // 00000000A178: BFA5FFF9 <atomics_gfx12+0x260>
	v_and_b32_e32 v0, 3, v0                                    // 00000000A17C: 36000083
	s_mov_b32 s1, exec_lo                                      // 00000000A180: BE81007E
	s_delay_alu instid0(VALU_DEP_1)                            // 00000000A184: BF870001
	v_cmpx_lt_i32_e32 1, v0                                    // 00000000A188: 7D820081
	s_xor_b32 s1, exec_lo, s1                                  // 00000000A18C: 8D01017E
	s_cbranch_execz 21                                         // 00000000A190: BFA50015 <atomics_gfx12+0x2e8>
	s_mov_b32 s2, exec_lo                                      // 00000000A194: BE82007E
	v_cmpx_lt_i32_e32 2, v0                                    // 00000000A198: 7D820082
	s_xor_b32 s2, exec_lo, s2                                  // 00000000A19C: 8D02027E
	s_cbranch_execz 7                                          // 00000000A1A0: BFA50007 <atomics_gfx12+0x2c0>
	v_mov_b32_e32 v5, 0                                        // 00000000A1A4: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A1A8: BFC00000
	global_atomic_max_num_f32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000A1AC: EE14807C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A1B8: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A1BC: BFC10000
	s_and_not1_saveexec_b32 s2, s2                             // 00000000A1C0: BE823002
	s_cbranch_execz 7                                          // 00000000A1C4: BFA50007 <atomics_gfx12+0x2e4>
	v_mov_b32_e32 v5, 0                                        // 00000000A1C8: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A1CC: BFC00000
	global_atomic_min_num_f32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000A1D0: EE14407C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A1DC: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A1E0: BFC10000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A1E4: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000A1E8: BE813001
	s_cbranch_execz 21                                         // 00000000A1EC: BFA50015 <atomics_gfx12+0x344>
	s_mov_b32 s2, exec_lo                                      // 00000000A1F0: BE82007E
	v_cmpx_ne_u32_e32 1, v0                                    // 00000000A1F4: 7D9A0081
	s_xor_b32 s2, exec_lo, s2                                  // 00000000A1F8: 8D02027E
	s_cbranch_execz 7                                          // 00000000A1FC: BFA50007 <atomics_gfx12+0x31c>
	v_mov_b32_e32 v5, 0                                        // 00000000A200: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A204: BFC00000
	global_atomic_cond_sub_u32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000A208: EE14007C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A214: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A218: BFC10000
	s_and_not1_saveexec_b32 s2, s2                             // 00000000A21C: BE823002
	s_cbranch_execz 7                                          // 00000000A220: BFA50007 <atomics_gfx12+0x340>
	v_mov_b32_e32 v5, 0                                        // 00000000A224: 7E0A0280
	s_wait_loadcnt 0x0                                         // 00000000A228: BFC00000
	global_atomic_sub_clamp_u32 v5, v[2:3], v1, off th:TH_ATOMIC_RETURN// 00000000A22C: EE0DC07C 00900005 00000002
	s_wait_loadcnt 0x0                                         // 00000000A238: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A23C: BFC10000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A240: 8C7E027E
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000A244: BF870499
	s_or_b32 exec_lo, exec_lo, s1                              // 00000000A248: 8C7E017E
	s_or_b32 exec_lo, exec_lo, s0                              // 00000000A24C: 8C7E007E
	global_store_b32 v[2:3], v5, off offset:1024               // 00000000A250: EE06807C 02800000 00040002
	s_endpgm                                                   // 00000000A25C: BFB00000
	s_or_b32 exec_lo, exec_lo, s2                              // 00000000A260: 8C7E027E
	s_and_not1_saveexec_b32 s1, s1                             // 00000000A264: BE813001
	s_cbranch_execnz 65413                                     // 00000000A268: BFA6FF85 <atomics_gfx12+0x180>
	s_branch 65464                                             // 00000000A26C: BFA0FFB8 <atomics_gfx12+0x250>
	s_nop 0                                                    // 00000000A270: BF800000
	s_nop 0                                                    // 00000000A274: BF800000
	s_nop 0                                                    // 00000000A278: BF800000
	s_nop 0                                                    // 00000000A27C: BF800000
	s_nop 0                                                    // 00000000A280: BF800000
	s_nop 0                                                    // 00000000A284: BF800000
	s_nop 0                                                    // 00000000A288: BF800000
	s_nop 0                                                    // 00000000A28C: BF800000
	s_nop 0                                                    // 00000000A290: BF800000
	s_nop 0                                                    // 00000000A294: BF800000
	s_nop 0                                                    // 00000000A298: BF800000
	s_nop 0                                                    // 00000000A29C: BF800000
	s_nop 0                                                    // 00000000A2A0: BF800000
	s_nop 0                                                    // 00000000A2A4: BF800000
	s_nop 0                                                    // 00000000A2A8: BF800000
	s_nop 0                                                    // 00000000A2AC: BF800000
	s_nop 0                                                    // 00000000A2B0: BF800000
	s_nop 0                                                    // 00000000A2B4: BF800000
	s_nop 0                                                    // 00000000A2B8: BF800000
	s_nop 0                                                    // 00000000A2BC: BF800000
	s_nop 0                                                    // 00000000A2C0: BF800000
	s_nop 0                                                    // 00000000A2C4: BF800000
	s_nop 0                                                    // 00000000A2C8: BF800000
	s_nop 0                                                    // 00000000A2CC: BF800000
	s_nop 0                                                    // 00000000A2D0: BF800000
	s_nop 0                                                    // 00000000A2D4: BF800000
	s_nop 0                                                    // 00000000A2D8: BF800000
	s_nop 0                                                    // 00000000A2DC: BF800000
	s_nop 0                                                    // 00000000A2E0: BF800000
	s_nop 0                                                    // 00000000A2E4: BF800000
	s_nop 0                                                    // 00000000A2E8: BF800000
	s_nop 0                                                    // 00000000A2EC: BF800000
	s_nop 0                                                    // 00000000A2F0: BF800000
	s_nop 0                                                    // 00000000A2F4: BF800000
	s_nop 0                                                    // 00000000A2F8: BF800000
	s_nop 0                                                    // 00000000A2FC: BF800000

000000000000a300 <lds_barriers>:
	v_cmp_eq_u32_e32 vcc_lo, 0, v0                             // 00000000A300: 7C940080
	s_mov_b32 s3, 0                                            // 00000000A304: BE830080
	s_and_saveexec_b32 s4, vcc_lo                              // 00000000A308: BE84206A
	s_cbranch_execz 18                                         // 00000000A30C: BFA50012 <lds_barriers+0x58>
	s_load_b64 s[6:7], s[0:1], 0x10                            // 00000000A310: F4002180 F8000010
	v_mov_b32_e32 v1, 0                                        // 00000000A318: 7E020280
	s_wait_kmcnt 0x0                                           // 00000000A31C: BFC70000
	s_load_b32 s2, s[6:7], 0x0                                 // 00000000A320: F4000083 F8000000
	s_wait_kmcnt 0x0                                           // 00000000A328: BFC70000
	s_add_co_i32 s2, s2, -1                                    // 00000000A32C: 8102C102
	s_delay_alu instid0(SALU_CYCLE_1) | instskip(NEXT) | instid1(SALU_CYCLE_1)// 00000000A330: BF870499
	s_mul_u64 s[2:3], s[2:3], lit64(0x100000001)               // 00000000A334: AA82FE02 00000001 00000001
	v_dual_mov_b32 v2, s2 :: v_dual_mov_b32 v3, s3             // 00000000A340: CA100002 02020003
	v_dual_mov_b32 v4, s2 :: v_dual_mov_b32 v5, s3             // 00000000A348: CA100002 04040003
	ds_store_b128 v1, v[2:5]                                   // 00000000A350: DB7C0000 00000201
	s_or_b32 exec_lo, exec_lo, s4                              // 00000000A358: 8C7E047E
	s_load_b64 s[0:1], s[0:1], 0x0                             // 00000000A35C: F4002000 F8000000
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v4, 8               // 00000000A364: CA100080 01040088
	v_mov_b64_e32 v[2:3], 1                                    // 00000000A36C: 7E043A81
	s_wait_dscnt 0x0                                           // 00000000A370: BFC60000
	s_barrier_signal -1                                        // 00000000A374: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A378: BF94FFFF
	ds_atomic_barrier_arrive_rtn_b64 v[2:3], v1, v[2:3]        // 00000000A37C: D9D40000 02000201
	ds_atomic_async_barrier_arrive_b64 v4                      // 00000000A384: D9580000 00000004
	s_wait_dscnt 0x0                                           // 00000000A38C: BFC60000
	s_wait_kmcnt 0x0                                           // 00000000A390: BFC70000
	global_store_b64 v0, v[2:3], s[0:1] scale_offset           // 00000000A394: EE06C000 01010000 00000000
	s_wait_storecnt 0x0                                        // 00000000A3A0: BFC10000
	s_barrier_signal -1                                        // 00000000A3A4: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A3A8: BF94FFFF
	s_wait_xcnt 0x0                                            // 00000000A3AC: BFC50000
	s_and_saveexec_b32 s2, vcc_lo                              // 00000000A3B0: BE82206A
	s_cbranch_execz 6                                          // 00000000A3B4: BFA50006 <lds_barriers+0xd0>
	ds_load_b128 v[2:5], v1                                    // 00000000A3B8: DBFC0000 02000001
	s_wait_dscnt 0x0                                           // 00000000A3C0: BFC60000
	global_store_b128 v1, v[2:5], s[0:1] offset:2048           // 00000000A3C4: EE074000 01000000 00080001
	s_endpgm                                                   // 00000000A3D0: BFB00000
	s_nop 0                                                    // 00000000A3D4: BF800000
	s_nop 0                                                    // 00000000A3D8: BF800000
	s_nop 0                                                    // 00000000A3DC: BF800000
	s_nop 0                                                    // 00000000A3E0: BF800000
	s_nop 0                                                    // 00000000A3E4: BF800000
	s_nop 0                                                    // 00000000A3E8: BF800000
	s_nop 0                                                    // 00000000A3EC: BF800000
	s_nop 0                                                    // 00000000A3F0: BF800000
	s_nop 0                                                    // 00000000A3F4: BF800000
	s_nop 0                                                    // 00000000A3F8: BF800000
	s_nop 0                                                    // 00000000A3FC: BF800000

000000000000a400 <global_tr>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000A400: F4004000 F8000000
	v_mul_u32_u24_e32 v1, 5, v0                                // 00000000A408: 16020085
	s_delay_alu instid0(VALU_DEP_1) | instskip(NEXT) | instid1(VALU_DEP_1)// 00000000A40C: BF870091
	v_dual_mov_b32 v3, 0 :: v_dual_bitop2_b32 v1, 31, v1 bitop3:0x40// 00000000A410: CF212080 0000009F 01400103
	v_lshlrev_b32_e32 v2, 3, v1                                // 00000000A41C: 30040283
	s_wait_kmcnt 0x0                                           // 00000000A420: BFC70000
	s_delay_alu instid0(VALU_DEP_1) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A424: BF8700A1
	v_add_nc_u64_e32 v[10:11], s[2:3], v[2:3]                  // 00000000A428: 50140402
	v_mul_u32_u24_e32 v2, 12, v1                               // 00000000A42C: 1604028C
	v_add_nc_u64_e32 v[12:13], s[2:3], v[2:3]                  // 00000000A430: 50180402
	v_lshlrev_b32_e32 v2, 4, v1                                // 00000000A434: 30040284
	v_mul_u32_u24_e32 v1, 3, v0                                // 00000000A438: 16020083
	s_delay_alu instid0(VALU_DEP_2) | instskip(NEXT) | instid1(VALU_DEP_2)// 00000000A43C: BF870112
	v_add_nc_u64_e32 v[14:15], s[2:3], v[2:3]                  // 00000000A440: 501C0402
	v_lshlrev_b32_e32 v1, 2, v1                                // 00000000A444: 30020282
	global_load_tr4_b64 v[16:17], v[10:11], off                // 00000000A448: EE1CC07C 00000010 0000000A
	global_load_tr6_b96 v[6:8], v[12:13], off                  // 00000000A454: EE1D007C 00000006 0000000C
	global_load_tr8_b64 v[18:19], v[10:11], off                // 00000000A460: EE16007C 00000012 0000000A
	global_load_tr16_b128 v[2:5], v[14:15], off                // 00000000A46C: EE15C07C 00000002 0000000E
	s_wait_loadcnt 0x0                                         // 00000000A478: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A47C: BFC10000
	s_clause 0x3                                               // 00000000A480: BF850003
	global_store_b64 v0, v[16:17], s[0:1] scale_offset         // 00000000A484: EE06C000 08010000 00000000
	global_store_b96 v1, v[6:8], s[0:1] offset:256             // 00000000A490: EE070000 03000000 00010001
	global_store_b64 v0, v[18:19], s[0:1] offset:640 scale_offset// 00000000A49C: EE06C000 09010000 00028000
	global_store_b128 v0, v[2:5], s[0:1] offset:896 scale_offset// 00000000A4A8: EE074000 01010000 00038000
	s_endpgm                                                   // 00000000A4B4: BFB00000
	s_nop 0                                                    // 00000000A4B8: BF800000
	s_nop 0                                                    // 00000000A4BC: BF800000
	s_nop 0                                                    // 00000000A4C0: BF800000
	s_nop 0                                                    // 00000000A4C4: BF800000
	s_nop 0                                                    // 00000000A4C8: BF800000
	s_nop 0                                                    // 00000000A4CC: BF800000
	s_nop 0                                                    // 00000000A4D0: BF800000
	s_nop 0                                                    // 00000000A4D4: BF800000
	s_nop 0                                                    // 00000000A4D8: BF800000
	s_nop 0                                                    // 00000000A4DC: BF800000
	s_nop 0                                                    // 00000000A4E0: BF800000
	s_nop 0                                                    // 00000000A4E4: BF800000
	s_nop 0                                                    // 00000000A4E8: BF800000
	s_nop 0                                                    // 00000000A4EC: BF800000
	s_nop 0                                                    // 00000000A4F0: BF800000
	s_nop 0                                                    // 00000000A4F4: BF800000
	s_nop 0                                                    // 00000000A4F8: BF800000
	s_nop 0                                                    // 00000000A4FC: BF800000

000000000000a500 <gfx12_loads>:
	s_load_b128 s[0:3], s[0:1], 0x0                            // 00000000A500: F4004000 F8000000
	v_dual_mov_b32 v19, 0 :: v_dual_lshlrev_b32 v2, 4, v0      // 00000000A508: CA220080 13020084
	v_mul_u32_u24_e32 v1, 12, v0                               // 00000000A510: 1602008C
	s_delay_alu instid0(VALU_DEP_2) | instskip(SKIP_1) | instid1(VALU_DEP_1)// 00000000A514: BF8700A2
	v_dual_mov_b32 v3, v19 :: v_dual_lshlrev_b32 v18, 2, v0    // 00000000A518: CA220113 03120082
	s_wait_kmcnt 0x0                                           // 00000000A520: BFC70000
	v_add_nc_u64_e32 v[12:13], s[2:3], v[2:3]                  // 00000000A524: 50180402
	global_load_monitor_b32 v14, v[12:13], off                 // 00000000A528: EE1C007C 0000000E 0000000C
	flat_load_monitor_b64 v[16:17], v[12:13]                   // 00000000A534: EC1C407C 00000010 0000000C
	global_load_monitor_b128 v[2:5], v[12:13], off             // 00000000A540: EE1C807C 00000002 0000000C
	cluster_load_b32 v10, v[12:13], off                        // 00000000A54C: EE19C07C 0000000A 0000000C
	cluster_load_b64 v[22:23], v[12:13], off                   // 00000000A558: EE1A007C 00000016 0000000C
	cluster_load_b128 v[6:9], v[12:13], off                    // 00000000A564: EE1A407C 00000006 0000000C
	s_wait_loadcnt 0x0                                         // 00000000A570: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A574: BFC10000
	s_wait_dscnt 0x0                                           // 00000000A578: BFC60000
	v_dual_lshlrev_b32 v1, 2, v1 :: v_dual_mov_b32 v15, v16    // 00000000A57C: CF448082 00010110 0F000001
	v_dual_mov_b32 v16, v17 :: v_dual_mov_b32 v11, v22         // 00000000A588: CA100111 100A0116
	v_dual_mov_b32 v12, v23 :: v_dual_mov_b32 v7, v9           // 00000000A590: CA100117 0C060109
	s_clause 0x3                                               // 00000000A598: BF850003
	global_store_b96 v1, v[14:16], s[0:1]                      // 00000000A59C: EE070000 07000000 00000001
	global_store_b128 v1, v[2:5], s[0:1] offset:12             // 00000000A5A8: EE074000 01000000 00000C01
	global_store_b96 v1, v[10:12], s[0:1] offset:28            // 00000000A5B4: EE070000 05000000 00001C01
	global_store_b64 v1, v[6:7], s[0:1] offset:40              // 00000000A5C0: EE06C000 03000000 00002801
	v_add_nc_u64_e32 v[20:21], s[2:3], v[18:19]                // 00000000A5CC: 50282402
	cluster_load_async_to_lds_b32 v18, v[20:21], off           // 00000000A5D0: EE1AC07C 00000012 00000014
	s_wait_asynccnt 0x0                                        // 00000000A5DC: BFCA0000
	s_wait_storecnt 0x0                                        // 00000000A5E0: BFC10000
	s_barrier_signal -1                                        // 00000000A5E4: BE804EC1
	s_barrier_wait 0xffff                                      // 00000000A5E8: BF94FFFF
	s_wait_xcnt 0x0                                            // 00000000A5EC: BFC50000
	ds_load_b32 v1, v18                                        // 00000000A5F0: D8D80000 01000012
	s_wait_dscnt 0x0                                           // 00000000A5F8: BFC60000
	global_store_b32 v0, v1, s[0:1] offset:1536 scale_offset   // 00000000A5FC: EE068000 00810000 00060000
	s_wait_xcnt 0x0                                            // 00000000A608: BFC50000
	global_load_addtid_b32 v1, s[2:3] offset:8                 // 00000000A60C: EE0A0002 00000001 00000800
	global_store_addtid_b32 v0, s[0:1] offset:1792             // 00000000A618: EE0A4000 00000000 00070000
	s_wait_loadcnt 0x0                                         // 00000000A624: BFC00000
	s_wait_storecnt 0x0                                        // 00000000A628: BFC10000
	tensor_stop                                                // 00000000A62C: EE1BC07C 00000000 00000000
	global_store_b32 v0, v1, s[0:1] offset:1664 scale_offset   // 00000000A638: EE068000 00810000 00068000
	s_endpgm                                                   // 00000000A644: BFB00000
	s_nop 0                                                    // 00000000A648: BF800000
	s_nop 0                                                    // 00000000A64C: BF800000
	s_nop 0                                                    // 00000000A650: BF800000
	s_nop 0                                                    // 00000000A654: BF800000
	s_nop 0                                                    // 00000000A658: BF800000
	s_nop 0                                                    // 00000000A65C: BF800000
	s_nop 0                                                    // 00000000A660: BF800000
	s_nop 0                                                    // 00000000A664: BF800000
	s_nop 0                                                    // 00000000A668: BF800000
	s_nop 0                                                    // 00000000A66C: BF800000
	s_nop 0                                                    // 00000000A670: BF800000
	s_nop 0                                                    // 00000000A674: BF800000
	s_nop 0                                                    // 00000000A678: BF800000
	s_nop 0                                                    // 00000000A67C: BF800000
	s_nop 0                                                    // 00000000A680: BF800000
	s_nop 0                                                    // 00000000A684: BF800000
	s_nop 0                                                    // 00000000A688: BF800000
	s_nop 0                                                    // 00000000A68C: BF800000
	s_nop 0                                                    // 00000000A690: BF800000
	s_nop 0                                                    // 00000000A694: BF800000
	s_nop 0                                                    // 00000000A698: BF800000
	s_nop 0                                                    // 00000000A69C: BF800000
	s_nop 0                                                    // 00000000A6A0: BF800000
	s_nop 0                                                    // 00000000A6A4: BF800000
	s_nop 0                                                    // 00000000A6A8: BF800000
	s_nop 0                                                    // 00000000A6AC: BF800000
	s_nop 0                                                    // 00000000A6B0: BF800000
	s_nop 0                                                    // 00000000A6B4: BF800000
	s_nop 0                                                    // 00000000A6B8: BF800000
	s_nop 0                                                    // 00000000A6BC: BF800000
	s_nop 0                                                    // 00000000A6C0: BF800000
	s_nop 0                                                    // 00000000A6C4: BF800000
	s_nop 0                                                    // 00000000A6C8: BF800000
	s_nop 0                                                    // 00000000A6CC: BF800000
	s_nop 0                                                    // 00000000A6D0: BF800000
	s_nop 0                                                    // 00000000A6D4: BF800000
	s_nop 0                                                    // 00000000A6D8: BF800000
	s_nop 0                                                    // 00000000A6DC: BF800000
	s_nop 0                                                    // 00000000A6E0: BF800000
	s_nop 0                                                    // 00000000A6E4: BF800000
	s_nop 0                                                    // 00000000A6E8: BF800000
	s_nop 0                                                    // 00000000A6EC: BF800000
	s_nop 0                                                    // 00000000A6F0: BF800000
	s_nop 0                                                    // 00000000A6F4: BF800000
	s_nop 0                                                    // 00000000A6F8: BF800000
	s_nop 0                                                    // 00000000A6FC: BF800000

000000000000a700 <blocks>:
	v_dual_mov_b32 v1, 0 :: v_dual_mov_b32 v2, 1               // 00000000A700: CA100080 01020081
	v_dual_mov_b32 v3, 2 :: v_dual_mov_b32 v4, 3               // 00000000A708: CA100082 03040083
	v_mov_b32_e32 v5, 4                                        // 00000000A710: 7E0A0284
	s_clause 0x1                                               // 00000000A714: BF850001
	s_load_b128 s[4:7], s[0:1], 0x0                            // 00000000A718: F4004100 F8000000
	s_load_b64 s[2:3], s[0:1], 0x10                            // 00000000A720: F4002080 F8000010
	scratch_store_b32 off, v1, off scope:SCOPE_SYS             // 00000000A728: ED06807C 008C0000 00000000
	s_wait_storecnt 0x0                                        // 00000000A734: BFC10000
	scratch_store_b32 off, v2, off offset:4 scope:SCOPE_SYS    // 00000000A738: ED06807C 010C0000 00000400
	s_wait_storecnt 0x0                                        // 00000000A744: BFC10000
	scratch_store_b32 off, v3, off offset:8 scope:SCOPE_SYS    // 00000000A748: ED06807C 018C0000 00000800
	s_wait_storecnt 0x0                                        // 00000000A754: BFC10000
	scratch_store_b32 off, v4, off offset:12 scope:SCOPE_SYS   // 00000000A758: ED06807C 020C0000 00000C00
	s_wait_storecnt 0x0                                        // 00000000A764: BFC10000
	scratch_store_b32 off, v5, off offset:16 scope:SCOPE_SYS   // 00000000A768: ED06807C 028C0000 00001000
	s_wait_storecnt 0x0                                        // 00000000A774: BFC10000
	s_wait_xcnt 0x2                                            // 00000000A778: BFC50002
	v_dual_mov_b32 v2, 5 :: v_dual_mov_b32 v3, 6               // 00000000A77C: CA100085 02020086
	s_wait_xcnt 0x0                                            // 00000000A784: BFC50000
	v_dual_mov_b32 v4, 7 :: v_dual_mov_b32 v5, 8               // 00000000A788: CA100087 04040088
	v_mov_b32_e32 v6, 9                                        // 00000000A790: 7E0C0289
	scratch_store_b32 off, v2, off offset:20 scope:SCOPE_SYS   // 00000000A794: ED06807C 010C0000 00001400
	s_wait_storecnt 0x0                                        // 00000000A7A0: BFC10000
	scratch_store_b32 off, v3, off offset:24 scope:SCOPE_SYS   // 00000000A7A4: ED06807C 018C0000 00001800
	s_wait_storecnt 0x0                                        // 00000000A7B0: BFC10000
	scratch_store_b32 off, v4, off offset:28 scope:SCOPE_SYS   // 00000000A7B4: ED06807C 020C0000 00001C00
	s_wait_storecnt 0x0                                        // 00000000A7C0: BFC10000
	scratch_store_b32 off, v5, off offset:32 scope:SCOPE_SYS   // 00000000A7C4: ED06807C 028C0000 00002000
	s_wait_storecnt 0x0                                        // 00000000A7D0: BFC10000
	scratch_store_b32 off, v6, off offset:36 scope:SCOPE_SYS   // 00000000A7D4: ED06807C 030C0000 00002400
	s_wait_storecnt 0x0                                        // 00000000A7E0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000A7E4: BFC50003
	v_dual_mov_b32 v2, 10 :: v_dual_mov_b32 v3, 11             // 00000000A7E8: CA10008A 0202008B
	s_wait_xcnt 0x1                                            // 00000000A7F0: BFC50001
	v_dual_mov_b32 v4, 12 :: v_dual_mov_b32 v5, 13             // 00000000A7F4: CA10008C 0404008D
	s_wait_xcnt 0x0                                            // 00000000A7FC: BFC50000
	v_mov_b32_e32 v6, 14                                       // 00000000A800: 7E0C028E
	scratch_store_b32 off, v2, off offset:40 scope:SCOPE_SYS   // 00000000A804: ED06807C 010C0000 00002800
	s_wait_storecnt 0x0                                        // 00000000A810: BFC10000
	scratch_store_b32 off, v3, off offset:44 scope:SCOPE_SYS   // 00000000A814: ED06807C 018C0000 00002C00
	s_wait_storecnt 0x0                                        // 00000000A820: BFC10000
	scratch_store_b32 off, v4, off offset:48 scope:SCOPE_SYS   // 00000000A824: ED06807C 020C0000 00003000
	s_wait_storecnt 0x0                                        // 00000000A830: BFC10000
	scratch_store_b32 off, v5, off offset:52 scope:SCOPE_SYS   // 00000000A834: ED06807C 028C0000 00003400
	s_wait_storecnt 0x0                                        // 00000000A840: BFC10000
	scratch_store_b32 off, v6, off offset:56 scope:SCOPE_SYS   // 00000000A844: ED06807C 030C0000 00003800
	s_wait_storecnt 0x0                                        // 00000000A850: BFC10000
	s_wait_xcnt 0x3                                            // 00000000A854: BFC50003
	v_dual_mov_b32 v2, 15 :: v_dual_mov_b32 v3, 16             // 00000000A858: CA10008F 02020090
	s_wait_xcnt 0x1                                            // 00000000A860: BFC50001
	v_dual_mov_b32 v4, 17 :: v_dual_mov_b32 v5, 18             // 00000000A864: CA100091 04040092
	s_wait_xcnt 0x0                                            // 00000000A86C: BFC50000
	v_mov_b32_e32 v6, 19                                       // 00000000A870: 7E0C0293
	scratch_store_b32 off, v2, off offset:60 scope:SCOPE_SYS   // 00000000A874: ED06807C 010C0000 00003C00
	s_wait_storecnt 0x0                                        // 00000000A880: BFC10000
	scratch_store_b32 off, v3, off offset:64 scope:SCOPE_SYS   // 00000000A884: ED06807C 018C0000 00004000
	s_wait_storecnt 0x0                                        // 00000000A890: BFC10000
	scratch_store_b32 off, v4, off offset:68 scope:SCOPE_SYS   // 00000000A894: ED06807C 020C0000 00004400
	s_wait_storecnt 0x0                                        // 00000000A8A0: BFC10000
	scratch_store_b32 off, v5, off offset:72 scope:SCOPE_SYS   // 00000000A8A4: ED06807C 028C0000 00004800
	s_wait_storecnt 0x0                                        // 00000000A8B0: BFC10000
	scratch_store_b32 off, v6, off offset:76 scope:SCOPE_SYS   // 00000000A8B4: ED06807C 030C0000 00004C00
	s_wait_storecnt 0x0                                        // 00000000A8C0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000A8C4: BFC50003
	v_dual_mov_b32 v2, 20 :: v_dual_mov_b32 v3, 21             // 00000000A8C8: CA100094 02020095
	s_wait_xcnt 0x1                                            // 00000000A8D0: BFC50001
	v_dual_mov_b32 v4, 22 :: v_dual_mov_b32 v5, 23             // 00000000A8D4: CA100096 04040097
	s_wait_xcnt 0x0                                            // 00000000A8DC: BFC50000
	v_mov_b32_e32 v6, 24                                       // 00000000A8E0: 7E0C0298
	scratch_store_b32 off, v2, off offset:80 scope:SCOPE_SYS   // 00000000A8E4: ED06807C 010C0000 00005000
	s_wait_storecnt 0x0                                        // 00000000A8F0: BFC10000
	scratch_store_b32 off, v3, off offset:84 scope:SCOPE_SYS   // 00000000A8F4: ED06807C 018C0000 00005400
	s_wait_storecnt 0x0                                        // 00000000A900: BFC10000
	scratch_store_b32 off, v4, off offset:88 scope:SCOPE_SYS   // 00000000A904: ED06807C 020C0000 00005800
	s_wait_storecnt 0x0                                        // 00000000A910: BFC10000
	scratch_store_b32 off, v5, off offset:92 scope:SCOPE_SYS   // 00000000A914: ED06807C 028C0000 00005C00
	s_wait_storecnt 0x0                                        // 00000000A920: BFC10000
	scratch_store_b32 off, v6, off offset:96 scope:SCOPE_SYS   // 00000000A924: ED06807C 030C0000 00006000
	s_wait_storecnt 0x0                                        // 00000000A930: BFC10000
	s_wait_xcnt 0x3                                            // 00000000A934: BFC50003
	v_dual_mov_b32 v2, 25 :: v_dual_mov_b32 v3, 26             // 00000000A938: CA100099 0202009A
	s_wait_xcnt 0x1                                            // 00000000A940: BFC50001
	v_dual_mov_b32 v4, 27 :: v_dual_mov_b32 v5, 28             // 00000000A944: CA10009B 0404009C
	s_wait_xcnt 0x0                                            // 00000000A94C: BFC50000
	v_mov_b32_e32 v6, 29                                       // 00000000A950: 7E0C029D
	scratch_store_b32 off, v2, off offset:100 scope:SCOPE_SYS  // 00000000A954: ED06807C 010C0000 00006400
	s_wait_storecnt 0x0                                        // 00000000A960: BFC10000
	scratch_store_b32 off, v3, off offset:104 scope:SCOPE_SYS  // 00000000A964: ED06807C 018C0000 00006800
	s_wait_storecnt 0x0                                        // 00000000A970: BFC10000
	scratch_store_b32 off, v4, off offset:108 scope:SCOPE_SYS  // 00000000A974: ED06807C 020C0000 00006C00
	s_wait_storecnt 0x0                                        // 00000000A980: BFC10000
	scratch_store_b32 off, v5, off offset:112 scope:SCOPE_SYS  // 00000000A984: ED06807C 028C0000 00007000
	s_wait_storecnt 0x0                                        // 00000000A990: BFC10000
	scratch_store_b32 off, v6, off offset:116 scope:SCOPE_SYS  // 00000000A994: ED06807C 030C0000 00007400
	s_wait_storecnt 0x0                                        // 00000000A9A0: BFC10000
	s_wait_xcnt 0x3                                            // 00000000A9A4: BFC50003
	v_dual_mov_b32 v2, 30 :: v_dual_mov_b32 v3, 31             // 00000000A9A8: CA10009E 0202009F
	s_wait_xcnt 0x1                                            // 00000000A9B0: BFC50001
	v_dual_mov_b32 v4, 32 :: v_dual_mov_b32 v5, 33             // 00000000A9B4: CA1000A0 040400A1
	s_wait_xcnt 0x0                                            // 00000000A9BC: BFC50000
	v_mov_b32_e32 v6, 34                                       // 00000000A9C0: 7E0C02A2
	scratch_store_b32 off, v2, off offset:120 scope:SCOPE_SYS  // 00000000A9C4: ED06807C 010C0000 00007800
	s_wait_storecnt 0x0                                        // 00000000A9D0: BFC10000
	scratch_store_b32 off, v3, off offset:124 scope:SCOPE_SYS  // 00000000A9D4: ED06807C 018C0000 00007C00
	s_wait_storecnt 0x0                                        // 00000000A9E0: BFC10000
	scratch_store_b32 off, v4, off offset:128 scope:SCOPE_SYS  // 00000000A9E4: ED06807C 020C0000 00008000
	s_wait_storecnt 0x0                                        // 00000000A9F0: BFC10000
	scratch_store_b32 off, v5, off offset:132 scope:SCOPE_SYS  // 00000000A9F4: ED06807C 028C0000 00008400
	s_wait_storecnt 0x0                                        // 00000000AA00: BFC10000
	scratch_store_b32 off, v6, off offset:136 scope:SCOPE_SYS  // 00000000AA04: ED06807C 030C0000 00008800
	s_wait_storecnt 0x0                                        // 00000000AA10: BFC10000
	s_wait_xcnt 0x3                                            // 00000000AA14: BFC50003
	v_dual_mov_b32 v2, 35 :: v_dual_mov_b32 v3, 36             // 00000000AA18: CA1000A3 020200A4
	s_wait_xcnt 0x2                                            // 00000000AA20: BFC50002
	v_dual_mov_b32 v4, 37 :: v_dual_lshlrev_b32 v0, 7, v0      // 00000000AA24: CF2110A5 00000087 00000004
	s_wait_xcnt 0x0                                            // 00000000AA30: BFC50000
	v_dual_mov_b32 v5, 38 :: v_dual_mov_b32 v6, 39             // 00000000AA34: CA1000A6 050600A7
	scratch_store_b32 off, v2, off offset:140 scope:SCOPE_SYS  // 00000000AA3C: ED06807C 010C0000 00008C00
	s_wait_storecnt 0x0                                        // 00000000AA48: BFC10000
	scratch_store_b32 off, v3, off offset:144 scope:SCOPE_SYS  // 00000000AA4C: ED06807C 018C0000 00009000
	s_wait_storecnt 0x0                                        // 00000000AA58: BFC10000
	scratch_store_b32 off, v4, off offset:148 scope:SCOPE_SYS  // 00000000AA5C: ED06807C 020C0000 00009400
	s_wait_storecnt 0x0                                        // 00000000AA68: BFC10000
	scratch_store_b32 off, v5, off offset:152 scope:SCOPE_SYS  // 00000000AA6C: ED06807C 028C0000 00009800
	s_wait_storecnt 0x0                                        // 00000000AA78: BFC10000
	scratch_store_b32 off, v6, off offset:156 scope:SCOPE_SYS  // 00000000AA7C: ED06807C 030C0000 00009C00
	s_wait_storecnt 0x0                                        // 00000000AA88: BFC10000
	s_wait_kmcnt 0x0                                           // 00000000AA8C: BFC70000
	s_load_b64 s[0:1], s[2:3], 0x0                             // 00000000AA90: F4002001 F8000000
	v_add_nc_u64_e32 v[2:3], s[6:7], v[0:1]                    // 00000000AA98: 50040006
	v_add_nc_u64_e32 v[4:5], s[4:5], v[0:1]                    // 00000000AA9C: 50080004
	s_wait_kmcnt 0x0                                           // 00000000AAA0: BFC70000
	v_mov_b32_e32 v40, 0x3e8                                   // 00000000AAA4: 7E5002FF 000003E8
	v_mov_b32_e32 v41, 0x3e9                                   // 00000000AAAC: 7E5202FF 000003E9
	v_mov_b32_e32 v42, 0x3ea                                   // 00000000AAB4: 7E5402FF 000003EA
	v_mov_b32_e32 v43, 0x3eb                                   // 00000000AABC: 7E5602FF 000003EB
	v_mov_b32_e32 v44, 0x3ec                                   // 00000000AAC4: 7E5802FF 000003EC
	v_mov_b32_e32 v45, 0x3ed                                   // 00000000AACC: 7E5A02FF 000003ED
	v_mov_b32_e32 v46, 0x3ee                                   // 00000000AAD4: 7E5C02FF 000003EE
	v_mov_b32_e32 v47, 0x3ef                                   // 00000000AADC: 7E5E02FF 000003EF
	v_mov_b32_e32 v48, 0x3f0                                   // 00000000AAE4: 7E6002FF 000003F0
	v_mov_b32_e32 v49, 0x3f1                                   // 00000000AAEC: 7E6202FF 000003F1
	v_mov_b32_e32 v50, 0x3f2                                   // 00000000AAF4: 7E6402FF 000003F2
	v_mov_b32_e32 v51, 0x3f3                                   // 00000000AAFC: 7E6602FF 000003F3
	v_mov_b32_e32 v52, 0x3f4                                   // 00000000AB04: 7E6802FF 000003F4
	v_mov_b32_e32 v53, 0x3f5                                   // 00000000AB0C: 7E6A02FF 000003F5
	v_mov_b32_e32 v54, 0x3f6                                   // 00000000AB14: 7E6C02FF 000003F6
	v_mov_b32_e32 v55, 0x3f7                                   // 00000000AB1C: 7E6E02FF 000003F7
	v_mov_b32_e32 v56, 0x3f8                                   // 00000000AB24: 7E7002FF 000003F8
	v_mov_b32_e32 v57, 0x3f9                                   // 00000000AB2C: 7E7202FF 000003F9
	v_mov_b32_e32 v58, 0x3fa                                   // 00000000AB34: 7E7402FF 000003FA
	v_mov_b32_e32 v59, 0x3fb                                   // 00000000AB3C: 7E7602FF 000003FB
	v_mov_b32_e32 v60, 0x3fc                                   // 00000000AB44: 7E7802FF 000003FC
	v_mov_b32_e32 v61, 0x3fd                                   // 00000000AB4C: 7E7A02FF 000003FD
	v_mov_b32_e32 v62, 0x3fe                                   // 00000000AB54: 7E7C02FF 000003FE
	v_mov_b32_e32 v63, 0x3ff                                   // 00000000AB5C: 7E7E02FF 000003FF
	v_mov_b32_e32 v64, 0x400                                   // 00000000AB64: 7E8002FF 00000400
	v_mov_b32_e32 v65, 0x401                                   // 00000000AB6C: 7E8202FF 00000401
	v_mov_b32_e32 v66, 0x402                                   // 00000000AB74: 7E8402FF 00000402
	v_mov_b32_e32 v67, 0x403                                   // 00000000AB7C: 7E8602FF 00000403
	v_mov_b32_e32 v68, 0x404                                   // 00000000AB84: 7E8802FF 00000404
	v_mov_b32_e32 v69, 0x405                                   // 00000000AB8C: 7E8A02FF 00000405
	v_mov_b32_e32 v70, 0x406                                   // 00000000AB94: 7E8C02FF 00000406
	v_mov_b32_e32 v71, 0x407                                   // 00000000AB9C: 7E8E02FF 00000407
	s_mov_b32 m0, s0                                           // 00000000ABA4: BEFD0000
	global_load_block v[40:71], v[2:3], off                    // 00000000ABA8: EE14C07C 00000028 00000002
	s_wait_loadcnt 0x0                                         // 00000000ABB4: BFC00000
	s_mov_b32 m0, s1                                           // 00000000ABB8: BEFD0001
	scratch_store_block v1, v[40:71], off                      // 00000000ABBC: ED15007C 14020000 00000001
	s_wait_storecnt 0x0                                        // 00000000ABC8: BFC10000
	v_mov_b32_e32 v40, 0x7d0                                   // 00000000ABCC: 7E5002FF 000007D0
	v_mov_b32_e32 v41, 0x7d1                                   // 00000000ABD4: 7E5202FF 000007D1
	v_mov_b32_e32 v42, 0x7d2                                   // 00000000ABDC: 7E5402FF 000007D2
	v_mov_b32_e32 v43, 0x7d3                                   // 00000000ABE4: 7E5602FF 000007D3
	v_mov_b32_e32 v44, 0x7d4                                   // 00000000ABEC: 7E5802FF 000007D4
	v_mov_b32_e32 v45, 0x7d5                                   // 00000000ABF4: 7E5A02FF 000007D5
	v_mov_b32_e32 v46, 0x7d6                                   // 00000000ABFC: 7E5C02FF 000007D6
	v_mov_b32_e32 v47, 0x7d7                                   // 00000000AC04: 7E5E02FF 000007D7
	v_mov_b32_e32 v48, 0x7d8                                   // 00000000AC0C: 7E6002FF 000007D8
	v_mov_b32_e32 v49, 0x7d9                                   // 00000000AC14: 7E6202FF 000007D9
	v_mov_b32_e32 v50, 0x7da                                   // 00000000AC1C: 7E6402FF 000007DA
	v_mov_b32_e32 v51, 0x7db                                   // 00000000AC24: 7E6602FF 000007DB
	v_mov_b32_e32 v52, 0x7dc                                   // 00000000AC2C: 7E6802FF 000007DC
	v_mov_b32_e32 v53, 0x7dd                                   // 00000000AC34: 7E6A02FF 000007DD
	v_mov_b32_e32 v54, 0x7de                                   // 00000000AC3C: 7E6C02FF 000007DE
	v_mov_b32_e32 v55, 0x7df                                   // 00000000AC44: 7E6E02FF 000007DF
	v_mov_b32_e32 v56, 0x7e0                                   // 00000000AC4C: 7E7002FF 000007E0
	v_mov_b32_e32 v57, 0x7e1                                   // 00000000AC54: 7E7202FF 000007E1
	v_mov_b32_e32 v58, 0x7e2                                   // 00000000AC5C: 7E7402FF 000007E2
	v_mov_b32_e32 v59, 0x7e3                                   // 00000000AC64: 7E7602FF 000007E3
	v_mov_b32_e32 v60, 0x7e4                                   // 00000000AC6C: 7E7802FF 000007E4
	v_mov_b32_e32 v61, 0x7e5                                   // 00000000AC74: 7E7A02FF 000007E5
	v_mov_b32_e32 v62, 0x7e6                                   // 00000000AC7C: 7E7C02FF 000007E6
	v_mov_b32_e32 v63, 0x7e7                                   // 00000000AC84: 7E7E02FF 000007E7
	v_mov_b32_e32 v64, 0x7e8                                   // 00000000AC8C: 7E8002FF 000007E8
	v_mov_b32_e32 v65, 0x7e9                                   // 00000000AC94: 7E8202FF 000007E9
	v_mov_b32_e32 v66, 0x7ea                                   // 00000000AC9C: 7E8402FF 000007EA
	v_mov_b32_e32 v67, 0x7eb                                   // 00000000ACA4: 7E8602FF 000007EB
	v_mov_b32_e32 v68, 0x7ec                                   // 00000000ACAC: 7E8802FF 000007EC
	v_mov_b32_e32 v69, 0x7ed                                   // 00000000ACB4: 7E8A02FF 000007ED
	v_mov_b32_e32 v70, 0x7ee                                   // 00000000ACBC: 7E8C02FF 000007EE
	v_mov_b32_e32 v71, 0x7ef                                   // 00000000ACC4: 7E8E02FF 000007EF
	scratch_load_block v[40:71], v1, off                       // 00000000ACCC: ED14C07C 00020028 00000001
	s_wait_loadcnt 0x0                                         // 00000000ACD8: BFC00000
	s_mov_b32 m0, -1                                           // 00000000ACDC: BEFD00C1
	global_store_block v[4:5], v[40:71], off                   // 00000000ACE0: EE15007C 14000000 00000004
	s_wait_storecnt 0x0                                        // 00000000ACEC: BFC10000
	s_endpgm                                                   // 00000000ACF0: BFB00000
	s_code_end                                                 // 00000000ACF4: BF9F0000
	s_code_end                                                 // 00000000ACF8: BF9F0000
	s_code_end                                                 // 00000000ACFC: BF9F0000
	s_code_end                                                 // 00000000AD00: BF9F0000
	s_code_end                                                 // 00000000AD04: BF9F0000
	s_code_end                                                 // 00000000AD08: BF9F0000
	s_code_end                                                 // 00000000AD0C: BF9F0000
	s_code_end                                                 // 00000000AD10: BF9F0000
	s_code_end                                                 // 00000000AD14: BF9F0000
	s_code_end                                                 // 00000000AD18: BF9F0000
	s_code_end                                                 // 00000000AD1C: BF9F0000
	s_code_end                                                 // 00000000AD20: BF9F0000
	s_code_end                                                 // 00000000AD24: BF9F0000
	s_code_end                                                 // 00000000AD28: BF9F0000
	s_code_end                                                 // 00000000AD2C: BF9F0000
	s_code_end                                                 // 00000000AD30: BF9F0000
	s_code_end                                                 // 00000000AD34: BF9F0000
	s_code_end                                                 // 00000000AD38: BF9F0000
	s_code_end                                                 // 00000000AD3C: BF9F0000
	s_code_end                                                 // 00000000AD40: BF9F0000
	s_code_end                                                 // 00000000AD44: BF9F0000
	s_code_end                                                 // 00000000AD48: BF9F0000
	s_code_end                                                 // 00000000AD4C: BF9F0000
	s_code_end                                                 // 00000000AD50: BF9F0000
	s_code_end                                                 // 00000000AD54: BF9F0000
	s_code_end                                                 // 00000000AD58: BF9F0000
	s_code_end                                                 // 00000000AD5C: BF9F0000
	s_code_end                                                 // 00000000AD60: BF9F0000
	s_code_end                                                 // 00000000AD64: BF9F0000
	s_code_end                                                 // 00000000AD68: BF9F0000
	s_code_end                                                 // 00000000AD6C: BF9F0000
	s_code_end                                                 // 00000000AD70: BF9F0000
	s_code_end                                                 // 00000000AD74: BF9F0000
	s_code_end                                                 // 00000000AD78: BF9F0000
	s_code_end                                                 // 00000000AD7C: BF9F0000
	s_code_end                                                 // 00000000AD80: BF9F0000
	s_code_end                                                 // 00000000AD84: BF9F0000
	s_code_end                                                 // 00000000AD88: BF9F0000
	s_code_end                                                 // 00000000AD8C: BF9F0000
	s_code_end                                                 // 00000000AD90: BF9F0000
	s_code_end                                                 // 00000000AD94: BF9F0000
	s_code_end                                                 // 00000000AD98: BF9F0000
	s_code_end                                                 // 00000000AD9C: BF9F0000
	s_code_end                                                 // 00000000ADA0: BF9F0000
	s_code_end                                                 // 00000000ADA4: BF9F0000
	s_code_end                                                 // 00000000ADA8: BF9F0000
	s_code_end                                                 // 00000000ADAC: BF9F0000
	s_code_end                                                 // 00000000ADB0: BF9F0000
	s_code_end                                                 // 00000000ADB4: BF9F0000
	s_code_end                                                 // 00000000ADB8: BF9F0000
	s_code_end                                                 // 00000000ADBC: BF9F0000
	s_code_end                                                 // 00000000ADC0: BF9F0000
	s_code_end                                                 // 00000000ADC4: BF9F0000
	s_code_end                                                 // 00000000ADC8: BF9F0000
	s_code_end                                                 // 00000000ADCC: BF9F0000
	s_code_end                                                 // 00000000ADD0: BF9F0000
	s_code_end                                                 // 00000000ADD4: BF9F0000
	s_code_end                                                 // 00000000ADD8: BF9F0000
	s_code_end                                                 // 00000000ADDC: BF9F0000
	s_code_end                                                 // 00000000ADE0: BF9F0000
	s_code_end                                                 // 00000000ADE4: BF9F0000
	s_code_end                                                 // 00000000ADE8: BF9F0000
	s_code_end                                                 // 00000000ADEC: BF9F0000
	s_code_end                                                 // 00000000ADF0: BF9F0000
	s_code_end                                                 // 00000000ADF4: BF9F0000
	s_code_end                                                 // 00000000ADF8: BF9F0000
	s_code_end                                                 // 00000000ADFC: BF9F0000
	s_code_end                                                 // 00000000AE00: BF9F0000
	s_code_end                                                 // 00000000AE04: BF9F0000
	s_code_end                                                 // 00000000AE08: BF9F0000
	s_code_end                                                 // 00000000AE0C: BF9F0000
	s_code_end                                                 // 00000000AE10: BF9F0000
	s_code_end                                                 // 00000000AE14: BF9F0000
	s_code_end                                                 // 00000000AE18: BF9F0000
	s_code_end                                                 // 00000000AE1C: BF9F0000
	s_code_end                                                 // 00000000AE20: BF9F0000
	s_code_end                                                 // 00000000AE24: BF9F0000
	s_code_end                                                 // 00000000AE28: BF9F0000
	s_code_end                                                 // 00000000AE2C: BF9F0000
	s_code_end                                                 // 00000000AE30: BF9F0000
	s_code_end                                                 // 00000000AE34: BF9F0000
	s_code_end                                                 // 00000000AE38: BF9F0000
	s_code_end                                                 // 00000000AE3C: BF9F0000
	s_code_end                                                 // 00000000AE40: BF9F0000
	s_code_end                                                 // 00000000AE44: BF9F0000
	s_code_end                                                 // 00000000AE48: BF9F0000
	s_code_end                                                 // 00000000AE4C: BF9F0000
	s_code_end                                                 // 00000000AE50: BF9F0000
	s_code_end                                                 // 00000000AE54: BF9F0000
	s_code_end                                                 // 00000000AE58: BF9F0000
	s_code_end                                                 // 00000000AE5C: BF9F0000
	s_code_end                                                 // 00000000AE60: BF9F0000
	s_code_end                                                 // 00000000AE64: BF9F0000
	s_code_end                                                 // 00000000AE68: BF9F0000
	s_code_end                                                 // 00000000AE6C: BF9F0000
	s_code_end                                                 // 00000000AE70: BF9F0000
	s_code_end                                                 // 00000000AE74: BF9F0000
	s_code_end                                                 // 00000000AE78: BF9F0000
	s_code_end                                                 // 00000000AE7C: BF9F0000
